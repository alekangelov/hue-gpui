use std::collections::HashMap;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, Global, KeyBinding, Task,
    TitlebarOptions, Window, WindowBounds, WindowControlArea, WindowHandle, WindowKind,
    WindowOptions, actions, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgb,
    rgba, size,
};

use crate::config::AppConfig;
use crate::hue::client::{HueClient, run_on_tokio};
use crate::hue::color::{Rgb8, hsv_to_rgb, rgb_to_hsv, rgb_to_xy};
use crate::hue::mock::{apply_demo_scene, build_demo_state};
use crate::hue::types::*;
use crate::platform_tray::TrayAnchor;
use crate::ui::popover::PopoverView;
use crate::ui::text_input::{TextInput, TextInputSubmit};
use crate::ui::theme::Theme;

actions!(hue_gpui, [RefreshState, CloseInspector, QuitApp]);

/// Thin wrapper view for the Full Studio window so closing it keeps the shared `HueApp` entity
/// (and its live SSE bridge stream) running quietly in the top menu bar.
pub struct StudioWindow {
    app: Entity<HueApp>,
}

impl StudioWindow {
    pub fn new(app: Entity<HueApp>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Self { app }
    }
}

impl Focusable for StudioWindow {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.app.read(cx).focus_handle(cx)
    }
}

impl Render for StudioWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.app.clone()
    }
}

/// Global window coordinator managing the docked menu-bar Popover and optional Full Studio window.
pub struct AppShell {
    pub app: Entity<HueApp>,
    pub popover_window: Option<WindowHandle<PopoverView>>,
    pub studio_window: Option<WindowHandle<StudioWindow>>,
    pub last_popover_dismiss: Option<Instant>,
}

impl Global for AppShell {}

impl AppShell {
    pub fn init(app: Entity<HueApp>, cx: &mut App) {
        cx.set_global(Self {
            app,
            popover_window: None,
            studio_window: None,
            last_popover_dismiss: None,
        });
    }

    pub fn note_popover_dismissed(cx: &mut App) {
        if cx.has_global::<Self>() {
            let shell = cx.global_mut::<Self>();
            shell.popover_window = None;
            shell.last_popover_dismiss = Some(Instant::now());
        }
    }

    /// Toggle the docked quick-edit popover anchored directly under the macOS menu bar icon.
    pub fn toggle_popover(anchor: TrayAnchor, cx: &mut App) {
        if !cx.has_global::<Self>() {
            return;
        }
        let (existing, recently_dismissed, app) = {
            let shell = cx.global_mut::<Self>();
            (
                shell.popover_window.take(),
                shell
                    .last_popover_dismiss
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(260)),
                shell.app.clone(),
            )
        };

        // If already open, close it cleanly.
        if let Some(handle) = existing {
            let closed = handle
                .update(cx, |_, window, _| {
                    window.remove_window();
                })
                .is_ok();
            if closed {
                if cx.has_global::<Self>() {
                    cx.global_mut::<Self>().last_popover_dismiss = Some(Instant::now());
                }
                return;
            }
        }

        // Avoid instantly reopening when clicking the menu bar icon itself just deactivated the popover.
        if recently_dismissed {
            return;
        }

        Self::open_popover(anchor, app, cx);
    }

    pub fn open_popover(anchor: TrayAnchor, app: Entity<HueApp>, cx: &mut App) {
        let pop_w = 392.0_f32;
        let pop_h = 560.0_f32;

        // Match the GPUI display corresponding to the screen containing the status bar icon.
        let display_id = cx
            .displays()
            .into_iter()
            .min_by_key(|d| {
                ((f32::from(d.bounds().origin.x) - anchor.screen_origin_x).abs() * 10.0) as i32
            })
            .map(|d| d.id());

        let x = (anchor.icon_center_x - pop_w * 0.5)
            .clamp(8.0, (anchor.screen_width - pop_w - 8.0).max(8.0));
        let y = if anchor.dock_above {
            (anchor.anchor_y - pop_h - 8.0).max(8.0)
        } else {
            anchor.anchor_y + 6.0
        };

        let bounds = Bounds::new(point(px(x), px(y)), size(px(pop_w), px(pop_h)));

        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: true,
                show: true,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: if cfg!(target_os = "windows") {
                    gpui::WindowBackgroundAppearance::Opaque
                } else {
                    gpui::WindowBackgroundAppearance::Transparent
                },
                display_id,
                ..Default::default()
            },
            |window, cx| {
                #[cfg(target_os = "windows")]
                crate::platform_tray::configure_popover_window(window);
                let view = cx.new(|cx| PopoverView::new(app.clone(), window, cx));
                let fh = view.read(cx).focus_handle(cx);
                window.focus(&fh);
                view
            },
        );

        if let Ok(handle) = handle {
            if cx.has_global::<Self>() {
                cx.global_mut::<Self>().popover_window = Some(handle);
            }
            cx.activate(true);
        }
    }

    /// Open or focus the full 3-pane Hue Studio desktop window.
    pub fn open_studio(cx: &mut App, select_light: Option<String>, open_connect: bool) {
        let (existing, app) = {
            let Some(shell) = cx.try_global::<Self>() else {
                return;
            };
            (shell.studio_window, shell.app.clone())
        };

        app.update(cx, |app, cx| {
            if open_connect {
                app.nav = NavSection::Connect;
                cx.notify();
            } else if let Some(lid) = select_light {
                if app.nav == NavSection::Connect {
                    app.nav = app
                        .state
                        .rooms
                        .first()
                        .map(|r| NavSection::Room(r.id.clone()))
                        .unwrap_or(NavSection::AllLights);
                }
                app.select_light(lid, cx);
            }
        });

        if let Some(handle) = existing {
            let still_alive = handle
                .update(cx, |view, window, cx| {
                    #[cfg(target_os = "windows")]
                    crate::platform_tray::show_window(window);
                    let fh = view.focus_handle(cx);
                    window.focus(&fh);
                    window.activate_window();
                })
                .is_ok();
            if still_alive {
                cx.activate(true);
                return;
            }
        }

        #[cfg(target_os = "macos")]
        let titlebar = Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.0), px(16.0))),
        });
        #[cfg(not(target_os = "macos"))]
        let titlebar = Some(TitlebarOptions {
            title: Some("Hue Studio".into()),
            appears_transparent: true,
            traffic_light_position: None,
        });

        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.0), px(580.0))),
                titlebar,
                focus: true,
                ..Default::default()
            },
            |window, cx| {
                #[cfg(target_os = "windows")]
                {
                    crate::platform_tray::apply_window_icon(window);
                    window.on_window_should_close(cx, |window, _cx| {
                        crate::platform_tray::hide_window(window);
                        false
                    });
                }
                let view = cx.new(|cx| StudioWindow::new(app.clone(), cx));
                let fh = view.read(cx).focus_handle(cx);
                window.focus(&fh);
                view
            },
        );

        if let Ok(handle) = handle {
            if cx.has_global::<Self>() {
                cx.global_mut::<Self>().studio_window = Some(handle);
            }
            cx.activate(true);
        }
    }
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-r", RefreshState, None),
        KeyBinding::new("ctrl-r", RefreshState, None),
        KeyBinding::new("escape", CloseInspector, None),
        KeyBinding::new("cmd-q", QuitApp, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavSection {
    AllLights,
    Room(String),
    Zone(String),
    Connect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Color,
    Whites,
    Effects,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionMode {
    Setup,
    Demo,
    Live { bridge_ip: String, sse_live: bool },
}

#[derive(Debug, Clone)]
pub(crate) struct StatusBanner {
    pub(crate) message: String,
    pub(crate) is_error: bool,
}

pub struct HueApp {
    pub(crate) config: AppConfig,
    pub(crate) mode: ConnectionMode,
    pub(crate) client: Option<HueClient>,
    pub(crate) state: HueState,
    pub(crate) nav: NavSection,
    pub(crate) selected_light_id: Option<String>,
    pub(crate) inspector_tab: InspectorTab,
    /// Stable UI-side `(light_id, hue_deg, saturation)` so dragging Saturation to 0% never resets Hue to 0°.
    pub(crate) inspector_hsv: Option<(String, f32, f32)>,
    pub(crate) transition_ms: u32,

    /// Last known meaningful brightness per light so turning off/on never reverts to Hue's 1% floor.
    saved_brightness: HashMap<String, f32>,
    /// Per-light timestamp of the most recent local command to suppress stale mid-transition SSE echoes.
    last_local_mutation: HashMap<String, Instant>,

    // Setup / Connect controls
    pub(crate) ip_input: Entity<TextInput>,
    pub(crate) key_input: Entity<TextInput>,
    pub(crate) discovered_bridges: Vec<DiscoveredBridge>,
    pub(crate) busy_label: Option<String>,
    pub(crate) banner: Option<StatusBanner>,

    // Live SSE + throttling
    sse_join_handle: Option<tokio::task::JoinHandle<()>>,
    _sse_ui_task: Option<Task<()>>,
    last_drag_send: Instant,

    focus_handle: FocusHandle,
}

impl Focusable for HueApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl HueApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let config = AppConfig::load();
        let transition_ms = config.transition_ms.unwrap_or(200);

        let ip_input = cx.new(|cx| {
            TextInput::new(
                "bridge-ip-input",
                config.bridge_ip.clone(),
                "192.168.1.50",
                false,
                cx,
            )
        });
        let key_input = cx.new(|cx| {
            TextInput::new(
                "app-key-input",
                config.app_key.clone(),
                "Leave blank to pair with Link button, or paste key",
                true,
                cx,
            )
        });

        cx.subscribe(&ip_input, |this, _, _: &TextInputSubmit, cx| {
            this.connect_or_pair_from_inputs(cx);
        })
        .detach();
        cx.subscribe(&key_input, |this, _, _: &TextInputSubmit, cx| {
            this.connect_or_pair_from_inputs(cx);
        })
        .detach();

        let has_creds = config.has_credentials();
        let initial_state = if has_creds {
            HueState::default()
        } else {
            build_demo_state()
        };

        let mut app = Self {
            config,
            mode: if has_creds {
                ConnectionMode::Setup
            } else {
                ConnectionMode::Demo
            },
            client: None,
            state: initial_state,
            nav: if has_creds {
                NavSection::AllLights
            } else {
                NavSection::Room("room-living".to_string())
            },
            selected_light_id: None,
            inspector_tab: InspectorTab::Color,
            inspector_hsv: None,
            transition_ms,
            saved_brightness: HashMap::new(),
            last_local_mutation: HashMap::new(),
            ip_input,
            key_input,
            discovered_bridges: Vec::new(),
            busy_label: None,
            banner: if has_creds {
                None
            } else {
                Some(StatusBanner {
                    message: "Running in Demo Mode — open Bridge Settings in the sidebar to connect your Hue Bridge."
                        .to_string(),
                    is_error: false,
                })
            },
            sse_join_handle: None,
            _sse_ui_task: None,
            last_drag_send: Instant::now() - Duration::from_secs(1),
            focus_handle: cx.focus_handle(),
        };

        app.seed_saved_brightness();

        if has_creds {
            let ip = app.config.bridge_ip.clone();
            let key = app.config.app_key.clone();
            app.connect_live(ip, key, cx);
        }

        app
    }

    fn seed_saved_brightness(&mut self) {
        for light in &self.state.lights {
            if light.supports_dimming() {
                let bri = light.brightness();
                if bri > 2.0 {
                    self.saved_brightness.insert(light.id.clone(), bri);
                }
            }
        }
    }

    pub(crate) fn select_light(&mut self, light_id: String, cx: &mut Context<Self>) {
        if self.selected_light_id.as_deref() == Some(light_id.as_str()) {
            return;
        }
        if let Some(light) = self.state.light_by_id(&light_id) {
            let (h, s, _) = rgb_to_hsv(light.preview_rgb());
            self.inspector_hsv = Some((light_id.clone(), h, s));
            self.inspector_tab = if light.active_effect() != "no_effect" {
                InspectorTab::Effects
            } else if light.color_temperature.is_some_and(|ct| ct.mirek_valid) {
                InspectorTab::Whites
            } else if light.supports_color() {
                InspectorTab::Color
            } else if light.supports_color_temp() {
                InspectorTab::Whites
            } else {
                InspectorTab::Effects
            };
        }
        self.selected_light_id = Some(light_id);
        cx.notify();
    }

    pub(crate) fn set_banner(
        &mut self,
        msg: impl Into<String>,
        is_error: bool,
        cx: &mut Context<Self>,
    ) {
        self.banner = Some(StatusBanner {
            message: msg.into(),
            is_error,
        });
        cx.notify();
    }

    fn stop_sse(&mut self) {
        if let Some(handle) = self.sse_join_handle.take() {
            handle.abort();
        }
        self._sse_ui_task = None;
    }

    pub(crate) fn enter_demo_mode(&mut self, cx: &mut Context<Self>) {
        self.stop_sse();
        self.client = None;
        self.mode = ConnectionMode::Demo;
        self.state = build_demo_state();
        self.saved_brightness.clear();
        self.last_local_mutation.clear();
        self.seed_saved_brightness();
        self.nav = NavSection::Room("room-living".to_string());
        self.select_light("light-living-arc".to_string(), cx);
        self.busy_label = None;
        self.set_banner(
            "Demo Mode active — all sliders, colors, effects, and scenes work live locally.",
            false,
            cx,
        );
    }

    pub(crate) fn connect_or_pair_from_inputs(&mut self, cx: &mut Context<Self>) {
        let ip = self.ip_input.read(cx).value().trim().to_string();
        let key = self.key_input.read(cx).value().trim().to_string();

        if ip.is_empty() {
            self.set_banner(
                "Enter your Hue Bridge IP address or click Auto-Discover.",
                true,
                cx,
            );
            return;
        }

        if key.is_empty() {
            self.pair_bridge(ip, cx);
        } else {
            self.connect_live(ip, key, cx);
        }
    }

    pub(crate) fn discover_bridges(&mut self, cx: &mut Context<Self>) {
        self.busy_label = Some("Scanning local network for Hue Bridges...".to_string());
        self.banner = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = run_on_tokio(HueClient::discover_bridges()).await;
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match result {
                    Ok(bridges) if bridges.is_empty() => {
                        this.discovered_bridges.clear();
                        this.set_banner(
                            "No Hue Bridges found on your local network — enter your Bridge IP manually.",
                            false,
                            cx,
                        );
                    }
                    Ok(bridges) => {
                        let first_ip = bridges[0].internal_ip_address.clone();
                        this.ip_input.update(cx, |input, cx| {
                            input.set_value(first_ip.clone(), cx);
                        });
                        let count = bridges.len();
                        this.discovered_bridges = bridges;
                        this.set_banner(
                            format!("Found {count} Hue Bridge(s). Selected {first_ip}."),
                            false,
                            cx,
                        );
                    }
                    Err(err) => {
                        this.set_banner(format!("Discovery failed: {err}"), true, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn pair_bridge(&mut self, bridge_ip: String, cx: &mut Context<Self>) {
        let bridge_ip = bridge_ip.trim().to_string();
        if bridge_ip.is_empty() {
            self.set_banner("Enter a Hue Bridge IP address first.", true, cx);
            return;
        }

        self.busy_label = Some(format!("Pairing with {bridge_ip}..."));
        self.banner = None;
        cx.notify();

        let ip_for_task = bridge_ip.clone();
        cx.spawn(async move |this, cx| {
            let result =
                run_on_tokio(async move { HueClient::pair_with_bridge(&ip_for_task).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match result {
                    Ok(app_key) => {
                        this.key_input.update(cx, |input, cx| {
                            input.set_value(app_key.clone(), cx);
                        });
                        this.set_banner("Paired with Hue Bridge! Loading lights...", false, cx);
                        this.connect_live(bridge_ip, app_key, cx);
                    }
                    Err(err) => {
                        this.set_banner(err.to_string(), true, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn connect_live(
        &mut self,
        bridge_ip: String,
        app_key: String,
        cx: &mut Context<Self>,
    ) {
        let client = match HueClient::new(bridge_ip.clone(), app_key.clone()) {
            Ok(c) => c,
            Err(err) => {
                self.set_banner(format!("Failed to create Hue client: {err}"), true, cx);
                return;
            }
        };

        self.stop_sse();
        self.busy_label = Some(format!("Connecting to {bridge_ip}..."));
        self.banner = None;
        cx.notify();

        let client_clone = client.clone();
        cx.spawn(async move |this, cx| {
            let result = run_on_tokio(async move { client_clone.fetch_state().await }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match result {
                    Ok(state) => {
                        this.config.bridge_ip = bridge_ip.clone();
                        this.config.app_key = app_key.clone();
                        this.config.transition_ms = Some(this.transition_ms);
                        let _ = this.config.save();

                        let first_room = state.rooms.first().map(|r| r.id.clone());
                        this.state = state;
                        this.saved_brightness.clear();
                        this.last_local_mutation.clear();
                        this.seed_saved_brightness();

                        this.client = Some(client.clone());
                        this.mode = ConnectionMode::Live {
                            bridge_ip: bridge_ip.clone(),
                            sse_live: false,
                        };
                        this.nav = first_room
                            .map(NavSection::Room)
                            .unwrap_or(NavSection::AllLights);
                        this.selected_light_id = None;
                        this.inspector_hsv = None;
                        this.banner = None;
                        this.start_sse(client, cx);
                        cx.notify();
                    }
                    Err(err) => {
                        this.set_banner(
                            format!("Could not connect to {bridge_ip}: {err}"),
                            true,
                            cx,
                        );
                    }
                }
            });
        })
        .detach();
    }

    fn start_sse(&mut self, client: HueClient, cx: &mut Context<Self>) {
        self.stop_sse();
        let (tx, rx) = async_channel::unbounded();
        self.sse_join_handle = Some(client.spawn_event_stream(tx));

        let ui_task = cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                let updated = this.update(cx, |this, cx| {
                    this.apply_live_event(event, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        });
        self._sse_ui_task = Some(ui_task);
    }

    fn apply_live_event(&mut self, event: LiveEvent, cx: &mut Context<Self>) {
        match event {
            LiveEvent::Connected => {
                if let ConnectionMode::Live { sse_live, .. } = &mut self.mode {
                    *sse_live = true;
                }
            }
            LiveEvent::Disconnected => {
                if let ConnectionMode::Live { sse_live, .. } = &mut self.mode {
                    *sse_live = false;
                }
            }
            LiveEvent::TopologyChanged => {
                self.refresh_state_silent(cx);
                return;
            }
            LiveEvent::LightUpdated {
                id,
                on,
                brightness,
                xy,
                mirek,
                mirek_valid,
                effect,
            } => {
                let recently_mutated = self
                    .last_local_mutation
                    .get(&id)
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(750));

                let mut updated_preview = None;
                if let Some(light) = self.state.light_by_id_mut(&id) {
                    if let Some(on_val) = on {
                        if !recently_mutated {
                            light.on.on = on_val;
                        }
                    }

                    if let Some(bri) = brightness {
                        let effective_on = on.unwrap_or(light.on.on);
                        // Protect against Hue CLIP v2 fade-out SSE frames that transiently report ~1% brightness
                        // while turning off or immediately after a local toggle/drag.
                        let is_fade_floor_echo = !effective_on && bri <= 2.0 && light.brightness() > 2.0;
                        if !is_fade_floor_echo && !recently_mutated {
                            if let Some(d) = light.dimming.as_mut() {
                                d.brightness = bri;
                            } else {
                                light.dimming = Some(DimmingState {
                                    brightness: bri,
                                    min_dim_level: None,
                                });
                            }
                            if effective_on && bri > 2.0 {
                                self.saved_brightness.insert(id.clone(), bri);
                            }
                        }
                    }

                    if let Some(xy_val) = xy
                        && !recently_mutated
                    {
                        light.color = Some(ColorState { xy: xy_val });
                        updated_preview = Some(light.preview_rgb());
                    }

                    if let Some(ct) = light.color_temperature.as_mut()
                        && !recently_mutated
                    {
                        if let Some(m) = mirek {
                            ct.mirek = Some(m);
                        }
                        if let Some(valid) = mirek_valid {
                            ct.mirek_valid = valid;
                        }
                        if mirek.is_some() || mirek_valid.is_some() {
                            updated_preview = Some(light.preview_rgb());
                        }
                    }

                    if let Some(eff) = effect
                        && let Some(effects) = light.effects.as_mut()
                    {
                        effects.status = Some(eff);
                    }
                }

                // Keep inspector HSV synced with external physical dimmer / phone color updates
                if let Some(rgb) = updated_preview
                    && self.selected_light_id.as_deref() == Some(id.as_str())
                {
                    let (h, s, _) = rgb_to_hsv(rgb);
                    self.inspector_hsv = Some((id, h, s));
                }
            }
            LiveEvent::GroupedLightUpdated { id, on, brightness } => {
                if let Some(gl) = self.state.grouped_lights.iter_mut().find(|g| g.id == id) {
                    if let Some(on_val) = on {
                        gl.on = Some(OnState { on: on_val });
                    }
                    if let Some(bri) = brightness {
                        let effective_on = on.unwrap_or_else(|| gl.on.is_some_and(|o| o.on));
                        if effective_on || bri > 2.0 {
                            gl.dimming = Some(DimmingState {
                                brightness: bri,
                                min_dim_level: None,
                            });
                        }
                    }
                }
            }
            LiveEvent::SceneUpdated { id, active } => {
                if let Some(scene) = self.state.scenes.iter_mut().find(|s| s.id == id) {
                    scene.status = Some(SceneStatus { active });
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn refresh_state(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            self.set_banner("Demo Mode state is already synced locally.", false, cx);
            return;
        };

        self.busy_label = Some("Refreshing bridge...".to_string());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = run_on_tokio(async move { client.fetch_state().await }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy_label = None;
                match result {
                    Ok(state) => {
                        this.state = state;
                        this.seed_saved_brightness();
                        this.banner = None;
                        cx.notify();
                    }
                    Err(err) => {
                        this.set_banner(format!("Refresh failed: {err}"), true, cx);
                    }
                }
            });
        })
        .detach();
    }

    fn refresh_state_silent(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            if let Ok(state) = run_on_tokio(async move { client.fetch_state().await }).await {
                let _ = this.update(cx, |this, cx| {
                    this.state = state;
                    this.seed_saved_brightness();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn dynamics_payload(&self) -> Option<DynamicsPayload> {
        if self.transition_ms == 0 {
            None
        } else {
            Some(DynamicsPayload {
                duration: self.transition_ms,
            })
        }
    }

    fn send_light_update(
        &mut self,
        light_id: String,
        update: LightUpdate,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        self.last_local_mutation
            .insert(light_id.clone(), Instant::now());

        let Some(client) = self.client.clone() else {
            return;
        };
        if !commit && self.last_drag_send.elapsed() < Duration::from_millis(85) {
            return;
        }
        self.last_drag_send = Instant::now();

        cx.spawn(async move |this, cx| {
            let result =
                run_on_tokio(async move { client.update_light(&light_id, &update).await }).await;
            if let Err(err) = result {
                let _ = this.update(cx, |this, cx| {
                    this.set_banner(format!("Light update failed: {err}"), true, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn toggle_light(&mut self, light_id: String, cx: &mut Context<Self>) {
        let (next_on, supports_dimming, restore_brightness) =
            match self.state.light_by_id_mut(&light_id) {
                Some(light) => {
                    let supports_dim = light.supports_dimming();
                    let cur_bri = light.brightness();
                    if light.on.on {
                        // Turning OFF: remember meaningful brightness before shutting off
                        if supports_dim && cur_bri > 2.0 {
                            self.saved_brightness.insert(light_id.clone(), cur_bri);
                        }
                        light.on.on = false;
                        (false, supports_dim, None)
                    } else {
                        // Turning ON: restore remembered brightness if bulb had been dropped to <= 2%
                        light.on.on = true;
                        let target_bri = if supports_dim {
                            let remembered = self.saved_brightness.get(&light_id).copied();
                            let chosen = if cur_bri <= 2.0 {
                                remembered.filter(|&b| b > 2.0).unwrap_or(cur_bri)
                            } else {
                                cur_bri
                            };
                            if let Some(d) = light.dimming.as_mut() {
                                d.brightness = chosen;
                            }
                            if chosen > 2.0 { Some(chosen) } else { None }
                        } else {
                            None
                        };
                        (true, supports_dim, target_bri)
                    }
                }
                None => return,
            };

        self.sync_grouped_lights_local();
        cx.notify();

        // CRITICAL Hue CLIP v2 fix:
        // Never send `dynamics` when turning OFF — Hue fades down to min_dim_level (~1%)
        // and overwrites the bulb's stored brightness so the next `on: true` wakes at 1%!
        // When turning ON a dimmable light, explicitly pass the target brightness so it
        // always wakes cleanly at the expected level.
        let update = if next_on {
            LightUpdate {
                on: Some(OnState { on: true }),
                dimming: if supports_dimming {
                    restore_brightness.map(|b| DimmingPayload { brightness: b })
                } else {
                    None
                },
                dynamics: if restore_brightness.is_some() {
                    self.dynamics_payload()
                } else {
                    None
                },
                ..Default::default()
            }
        } else {
            LightUpdate {
                on: Some(OnState { on: false }),
                ..Default::default()
            }
        };
        self.send_light_update(light_id, update, true, cx);
    }

    pub(crate) fn set_light_brightness(
        &mut self,
        light_id: String,
        brightness: f32,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let clamped = brightness.clamp(1.0, 100.0);
        if let Some(light) = self.state.light_by_id_mut(&light_id) {
            light.on.on = true;
            if let Some(d) = light.dimming.as_mut() {
                d.brightness = clamped;
            } else {
                light.dimming = Some(DimmingState {
                    brightness: clamped,
                    min_dim_level: None,
                });
            }
        }
        self.saved_brightness.insert(light_id.clone(), clamped);
        self.sync_grouped_lights_local();
        cx.notify();

        let update = LightUpdate {
            on: Some(OnState { on: true }),
            dimming: Some(DimmingPayload {
                brightness: clamped,
            }),
            dynamics: if commit {
                self.dynamics_payload()
            } else {
                Some(DynamicsPayload { duration: 100 })
            },
            ..Default::default()
        };
        self.send_light_update(light_id, update, commit, cx);
    }

    pub(crate) fn set_light_hsv(
        &mut self,
        light_id: String,
        hue_deg: f32,
        sat: f32,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let h = hue_deg.rem_euclid(360.0);
        let s = sat.clamp(0.0, 1.0);
        self.inspector_hsv = Some((light_id.clone(), h, s));
        let rgb = hsv_to_rgb(h, s, 1.0);
        self.apply_light_rgb(light_id, rgb, commit, cx);
    }

    pub(crate) fn set_light_rgb(
        &mut self,
        light_id: String,
        color: Rgb8,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let (h, s, _) = rgb_to_hsv(color);
        self.inspector_hsv = Some((light_id.clone(), h, s));
        self.apply_light_rgb(light_id, color, commit, cx);
    }

    fn apply_light_rgb(
        &mut self,
        light_id: String,
        color: Rgb8,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let xy = rgb_to_xy(color);
        if let Some(light) = self.state.light_by_id_mut(&light_id) {
            light.on.on = true;
            light.color = Some(ColorState { xy });
            if let Some(ct) = light.color_temperature.as_mut() {
                ct.mirek_valid = false;
            }
            if let Some(eff) = light.effects.as_mut() {
                eff.status = Some("no_effect".to_string());
            }
        }
        cx.notify();

        let update = LightUpdate {
            on: Some(OnState { on: true }),
            color: Some(ColorState { xy }),
            dynamics: if commit {
                self.dynamics_payload()
            } else {
                Some(DynamicsPayload { duration: 100 })
            },
            ..Default::default()
        };
        self.send_light_update(light_id, update, commit, cx);
    }

    pub(crate) fn set_light_mirek(
        &mut self,
        light_id: String,
        mirek: u16,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let (min_m, max_m) = self
            .state
            .light_by_id(&light_id)
            .map(|l| l.mirek_range())
            .unwrap_or((153, 500));
        let clamped = mirek.clamp(min_m, max_m);

        if let Some(light) = self.state.light_by_id_mut(&light_id) {
            light.on.on = true;
            if let Some(ct) = light.color_temperature.as_mut() {
                ct.mirek = Some(clamped);
                ct.mirek_valid = true;
            }
            if let Some(eff) = light.effects.as_mut() {
                eff.status = Some("no_effect".to_string());
            }
        }
        cx.notify();

        let update = LightUpdate {
            on: Some(OnState { on: true }),
            color_temperature: Some(MirekPayload { mirek: clamped }),
            dynamics: if commit {
                self.dynamics_payload()
            } else {
                Some(DynamicsPayload { duration: 100 })
            },
            ..Default::default()
        };
        self.send_light_update(light_id, update, commit, cx);
    }

    pub(crate) fn set_light_effect(
        &mut self,
        light_id: String,
        effect: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(light) = self.state.light_by_id_mut(&light_id) {
            light.on.on = true;
            if let Some(eff) = light.effects.as_mut() {
                eff.status = Some(effect.clone());
            }
        }
        cx.notify();

        let update = LightUpdate {
            on: Some(OnState { on: true }),
            effects: Some(EffectPayload { effect }),
            ..Default::default()
        };
        self.send_light_update(light_id, update, true, cx);
    }

    pub(crate) fn toggle_group(
        &mut self,
        group_id: String,
        target_on: bool,
        cx: &mut Context<Self>,
    ) {
        let group = self
            .state
            .room_by_id(&group_id)
            .or_else(|| self.state.zone_by_id(&group_id))
            .cloned();
        let Some(group) = group else {
            return;
        };

        let now = Instant::now();
        let light_ids: Vec<String> = self
            .state
            .lights_for_group(&group)
            .into_iter()
            .map(|l| l.id.clone())
            .collect();

        // Track any lights stuck at <= 2% that have a saved brightness > 2% so we can restore them cleanly.
        let mut lights_to_restore: Vec<(String, f32)> = Vec::new();

        for id in light_ids {
            self.last_local_mutation.insert(id.clone(), now);
            if let Some(l) = self.state.light_by_id_mut(&id) {
                if !target_on && l.supports_dimming() && l.brightness() > 2.0 {
                    self.saved_brightness.insert(id.clone(), l.brightness());
                } else if target_on
                    && l.supports_dimming()
                    && l.brightness() <= 2.0
                    && let Some(&saved) = self.saved_brightness.get(&id)
                    && saved > 2.0
                {
                    if let Some(d) = l.dimming.as_mut() {
                        d.brightness = saved;
                    }
                    lights_to_restore.push((id.clone(), saved));
                }
                l.on.on = target_on;
            }
        }

        let gl_id = group.grouped_light_id().map(String::from);
        if let Some(ref gid) = gl_id
            && let Some(gl) = self.state.grouped_lights.iter_mut().find(|g| g.id == *gid)
        {
            gl.on = Some(OnState { on: target_on });
        }
        cx.notify();

        if let (Some(client), Some(gid)) = (self.client.clone(), gl_id) {
            // Omit `dynamics` on grouped_light power toggles so Hue preserves every bulb's
            // individual brightness instead of fading to and remembering 1%.
            let update = GroupedLightUpdate {
                on: Some(OnState { on: target_on }),
                dimming: None,
                dynamics: None,
            };
            cx.spawn(async move |this, cx| {
                let res = run_on_tokio(async move {
                    client.update_grouped_light(&gid, &update).await?;
                    if target_on && !lights_to_restore.is_empty() {
                        let futs = lights_to_restore.into_iter().map(|(lid, bri)| {
                            let c = client.clone();
                            async move {
                                let u = LightUpdate {
                                    on: Some(OnState { on: true }),
                                    dimming: Some(DimmingPayload { brightness: bri }),
                                    ..Default::default()
                                };
                                let _ = c.update_light(&lid, &u).await;
                            }
                        });
                        join_all(futs).await;
                    }
                    Ok(())
                })
                .await;
                if let Err(err) = res {
                    let _ = this.update(cx, |this, cx| {
                        this.set_banner(format!("Group toggle failed: {err}"), true, cx);
                    });
                }
            })
            .detach();
        }
    }

    pub(crate) fn set_group_brightness(
        &mut self,
        group_id: String,
        brightness: f32,
        commit: bool,
        cx: &mut Context<Self>,
    ) {
        let clamped = brightness.clamp(1.0, 100.0);
        let group = self
            .state
            .room_by_id(&group_id)
            .or_else(|| self.state.zone_by_id(&group_id))
            .cloned();
        let Some(group) = group else {
            return;
        };

        let now = Instant::now();
        let light_ids: Vec<String> = self
            .state
            .lights_for_group(&group)
            .into_iter()
            .map(|l| l.id.clone())
            .collect();
        for id in light_ids {
            self.last_local_mutation.insert(id.clone(), now);
            self.saved_brightness.insert(id.clone(), clamped);
            if let Some(l) = self.state.light_by_id_mut(&id) {
                l.on.on = true;
                if let Some(d) = l.dimming.as_mut() {
                    d.brightness = clamped;
                }
            }
        }

        let gl_id = group.grouped_light_id().map(String::from);
        if let Some(ref gid) = gl_id
            && let Some(gl) = self.state.grouped_lights.iter_mut().find(|g| g.id == *gid)
        {
            gl.on = Some(OnState { on: true });
            gl.dimming = Some(DimmingState {
                brightness: clamped,
                min_dim_level: None,
            });
        }
        cx.notify();

        if let (Some(client), Some(gid)) = (self.client.clone(), gl_id) {
            if !commit && self.last_drag_send.elapsed() < Duration::from_millis(85) {
                return;
            }
            self.last_drag_send = Instant::now();
            let update = GroupedLightUpdate {
                on: Some(OnState { on: true }),
                dimming: Some(DimmingPayload {
                    brightness: clamped,
                }),
                dynamics: if commit {
                    self.dynamics_payload()
                } else {
                    Some(DynamicsPayload { duration: 100 })
                },
            };
            cx.spawn(async move |this, cx| {
                let res =
                    run_on_tokio(async move { client.update_grouped_light(&gid, &update).await })
                        .await;
                if let Err(err) = res {
                    let _ = this.update(cx, |this, cx| {
                        this.set_banner(format!("Group dimming failed: {err}"), true, cx);
                    });
                }
            })
            .detach();
        }
    }

    pub(crate) fn set_all_lights_power(&mut self, target_on: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        for light in &mut self.state.lights {
            self.last_local_mutation.insert(light.id.clone(), now);
            if !target_on && light.supports_dimming() && light.brightness() > 2.0 {
                self.saved_brightness
                    .insert(light.id.clone(), light.brightness());
            }
            light.on.on = target_on;
        }
        self.sync_grouped_lights_local();
        cx.notify();

        let Some(client) = self.client.clone() else {
            return;
        };

        // Prefer atomic `bridge_home` grouped_light (covers every light, even unassigned ones);
        // fall back to concurrent room grouped_light updates if unavailable.
        let home_gl = self.state.bridge_home_grouped_light_id.clone();
        let room_gls: Vec<String> = self
            .state
            .rooms
            .iter()
            .filter_map(|r| r.grouped_light_id().map(String::from))
            .collect();

        cx.spawn(async move |this, cx| {
            let res = run_on_tokio(async move {
                let update = GroupedLightUpdate {
                    on: Some(OnState { on: target_on }),
                    dimming: None,
                    dynamics: None,
                };
                if let Some(gid) = home_gl {
                    client.update_grouped_light(&gid, &update).await?;
                } else {
                    let results = join_all(room_gls.into_iter().map(|gid| {
                        let c = client.clone();
                        let u = update.clone();
                        async move { c.update_grouped_light(&gid, &u).await }
                    }))
                    .await;
                    for r in results {
                        r?;
                    }
                }
                Ok(())
            })
            .await;
            if let Err(err) = res {
                let _ = this.update(cx, |this, cx| {
                    this.set_banner(format!("All-lights command failed: {err}"), true, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn recall_scene(
        &mut self,
        scene_id: String,
        dynamic: bool,
        cx: &mut Context<Self>,
    ) {
        if self.client.is_none() {
            apply_demo_scene(&mut self.state, &scene_id, dynamic);
            self.seed_saved_brightness();
            cx.notify();
            return;
        }

        if let Some(group_id) = self
            .state
            .scenes
            .iter()
            .find(|s| s.id == scene_id)
            .map(|s| s.group.rid.clone())
        {
            for s in &mut self.state.scenes {
                if s.group.rid == group_id {
                    s.status = Some(SceneStatus {
                        active: Some(if s.id == scene_id {
                            if dynamic {
                                "dynamic_palette".to_string()
                            } else {
                                "static".to_string()
                            }
                        } else {
                            "inactive".to_string()
                        }),
                    });
                }
            }
        }
        cx.notify();

        let Some(client) = self.client.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let res =
                run_on_tokio(async move { client.recall_scene(&scene_id, dynamic).await }).await;
            if let Err(err) = res {
                let _ = this.update(cx, |this, cx| {
                    this.set_banner(format!("Scene recall failed: {err}"), true, cx);
                });
            }
        })
        .detach();
    }

    fn sync_grouped_lights_local(&mut self) {
        let groups: Vec<(String, bool, f32)> = self
            .state
            .rooms
            .iter()
            .chain(self.state.zones.iter())
            .filter_map(|g| {
                let gl_id = g.grouped_light_id()?.to_string();
                let lights = self.state.lights_for_group(g);
                let any_on = lights.iter().any(|l| l.on.on);
                let avg_bri = {
                    let on_lights: Vec<f32> = lights
                        .iter()
                        .filter(|l| l.on.on)
                        .map(|l| l.brightness())
                        .collect();
                    if on_lights.is_empty() {
                        0.0
                    } else {
                        on_lights.iter().sum::<f32>() / on_lights.len() as f32
                    }
                };
                Some((gl_id, any_on, avg_bri))
            })
            .collect();

        for (gl_id, any_on, avg_bri) in groups {
            if let Some(gl) = self.state.grouped_lights.iter_mut().find(|g| g.id == gl_id) {
                gl.on = Some(OnState { on: any_on });
                if any_on {
                    gl.dimming = Some(DimmingState {
                        brightness: avg_bri,
                        min_dim_level: None,
                    });
                }
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn render_custom_titlebar(&self, window: &Window) -> impl IntoElement {
        let is_maximized = window.is_maximized();
        let (dot_color, status_text) = match &self.mode {
            ConnectionMode::Live {
                bridge_ip,
                sse_live,
            } => (
                if *sse_live {
                    Theme::success()
                } else {
                    Theme::warning()
                },
                if *sse_live {
                    format!("Live · {bridge_ip}")
                } else {
                    format!("Syncing · {bridge_ip}")
                },
            ),
            ConnectionMode::Demo => (Theme::accent_violet(), "Demo Home".to_string()),
            ConnectionMode::Setup => (Theme::text_muted(), "Not Connected".to_string()),
        };

        div()
            .id("custom-titlebar")
            .w_full()
            .h(px(36.0))
            .flex_shrink_0()
            .bg(Theme::bg_sidebar())
            .border_b_1()
            .border_color(Theme::border_subtle())
            .flex()
            .items_center()
            .justify_between()
            // Draggable left + center region (single-click drag + double-click maximize)
            .child(
                div()
                    .id("titlebar-drag-area")
                    .flex_1()
                    .h_full()
                    .px(px(14.0))
                    .when(!cfg!(target_os = "windows"), |el| {
                        el.window_control_area(WindowControlArea::Drag)
                    })
                    .on_mouse_down(gpui::MouseButton::Left, |event, window, _cx| {
                        #[cfg(target_os = "windows")]
                        {
                            if event.click_count >= 2 {
                                crate::platform_tray::toggle_maximize_window(window);
                            } else {
                                crate::platform_tray::start_window_drag(window);
                            }
                        }
                        #[cfg(not(target_os = "windows"))]
                        {
                            let _ = (event, window);
                        }
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(14.0))
                            .h(px(14.0))
                            .rounded_full()
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(rgb(0xFBBF24), 0.0),
                                linear_color_stop(rgb(0xEC4899), 1.0),
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(Theme::text_primary())
                            .child("Hue Studio"),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(rgba(0xFFFFFF08))
                            .border_1()
                            .border_color(Theme::border_subtle())
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(dot_color),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .child(status_text),
                            ),
                    ),
            )
            // Custom Windows window control buttons (Min / Max / Close)
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("titlebar-min")
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(Theme::text_secondary())
                            .hover(|s| s.bg(rgba(0xFFFFFF14)).text_color(Theme::text_primary()))
                            .on_click(|_, window, _| {
                                window.minimize_window();
                            })
                            .child("─"),
                    )
                    .child(
                        div()
                            .id("titlebar-max")
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(Theme::text_secondary())
                            .hover(|s| s.bg(rgba(0xFFFFFF14)).text_color(Theme::text_primary()))
                            .on_click(|_, window, _| {
                                #[cfg(target_os = "windows")]
                                crate::platform_tray::toggle_maximize_window(window);
                                #[cfg(not(target_os = "windows"))]
                                window.zoom_window();
                            })
                            .child(if is_maximized { "❐" } else { "□" }),
                    )
                    .child(
                        div()
                            .id("titlebar-close")
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(Theme::text_secondary())
                            .hover(|s| s.bg(rgba(0xE81123FF)).text_color(rgb(0xFFFFFF)))
                            .on_click(|_, window, _| {
                                #[cfg(target_os = "windows")]
                                crate::platform_tray::hide_window(window);
                                #[cfg(not(target_os = "windows"))]
                                window.remove_window();
                            })
                            .child("✕"),
                    ),
            )
    }
}

impl Render for HueApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_light = self
            .selected_light_id
            .as_deref()
            .and_then(|id| self.state.light_by_id(id))
            .cloned();

        let banner = self.banner.clone();

        let root = div()
            .id("hue-app-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(Theme::bg_app())
            .text_color(Theme::text_primary())
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &RefreshState, _, cx| {
                this.refresh_state(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseInspector, _, cx| {
                this.selected_light_id = None;
                cx.notify();
            }))
            .on_action(|_: &QuitApp, _, cx| {
                cx.quit();
            });

        #[cfg(not(target_os = "macos"))]
        let root = root.child(self.render_custom_titlebar(window));

        #[cfg(target_os = "macos")]
        let _ = window;

        root
            // Main 3-pane workspace
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .flex()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            // Sleek non-intrusive status toast banner inside stage column
                            .when_some(banner, |el, b| {
                                el.child(
                                    div()
                                        .mx(px(28.0))
                                        .mt(px(14.0))
                                        .px(px(14.0))
                                        .py(px(9.0))
                                        .rounded(px(10.0))
                                        .bg(if b.is_error {
                                            rgba(0xF871711E)
                                        } else {
                                            rgba(0xF59E0B1A)
                                        })
                                        .border_1()
                                        .border_color(if b.is_error {
                                            rgba(0xF8717155)
                                        } else {
                                            rgba(0xF59E0B44)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_xs()
                                                .text_color(Theme::text_primary())
                                                .child(b.message),
                                        )
                                        .child(
                                            div()
                                                .id("dismiss-banner")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(6.0))
                                                .hover(|s| s.bg(rgba(0xFFFFFF14)))
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(Theme::text_secondary())
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.banner = None;
                                                    cx.notify();
                                                }))
                                                .child("✕"),
                                        ),
                                )
                            })
                            .child(if self.nav == NavSection::Connect {
                                self.render_connect_view(cx).into_any_element()
                            } else {
                                self.render_stage(cx).into_any_element()
                            }),
                    )
                    .when(self.nav != NavSection::Connect, |el| {
                        el.when_some(selected_light, |el, light| {
                            el.child(self.render_inspector(light, cx))
                        })
                    }),
            )
    }
}
