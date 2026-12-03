use gpui::{
    App, BoxShadow, Context, Entity, FocusHandle, Focusable, MouseButton, SharedString, Window,
    div, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba,
};

use crate::hue::color::{Rgb8, TEMP_PRESETS, hsv_to_rgb, mirek_to_kelvin, mirek_to_rgb, rgb_to_hsv};
use crate::hue::types::{Light, Scene};
use crate::ui::app::{
    AppShell, CloseInspector, ConnectionMode, HueApp, QuitApp, RefreshState,
};
use crate::ui::components::{render_light_orb, render_mini_toggle, render_power_switch};
use crate::ui::slider::{SliderTrack, render_slider};
use crate::ui::theme::Theme;

/// Curated 8-color quick palette for instant 1-tap mood switching in the menu bar popover.
const QUICK_SWATCHES: &[u32] = &[
    0xFF5A36, // Ember
    0xFF9F1C, // Sunset
    0xFFE066, // Warm Gold
    0x34D399, // Mint
    0x22D3EE, // Cyan
    0x3B82F6, // Azure
    0xA855F7, // Violet
    0xEC4899, // Magenta
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum PopoverFilter {
    All,
    Room(String),
    Zone(String),
}

/// Sleek docked macOS menu-bar popover for fast room, scene, brightness, and inline light editing.
pub struct PopoverView {
    app: Entity<HueApp>,
    filter: PopoverFilter,
    expanded_light_id: Option<String>,
    focus_handle: FocusHandle,
}

impl Focusable for PopoverView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PopoverView {
    pub fn new(app: Entity<HueApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Re-render whenever bridge state or SSE updates arrive.
        cx.observe(&app, |_, _, cx| cx.notify()).detach();

        // Auto-dismiss the docked popover whenever the user clicks outside of it.
        cx.observe_window_activation(window, |_this, window, cx| {
            if !window.is_window_active() {
                AppShell::note_popover_dismissed(cx);
                window.remove_window();
            }
        })
        .detach();

        let initial_filter = app
            .read(cx)
            .state
            .rooms
            .first()
            .map(|r| PopoverFilter::Room(r.id.clone()))
            .unwrap_or(PopoverFilter::All);

        Self {
            app,
            filter: initial_filter,
            expanded_light_id: None,
            focus_handle: cx.focus_handle(),
        }
    }

    fn resolve_filter(&self, app_ref: &HueApp) -> PopoverFilter {
        match &self.filter {
            PopoverFilter::Room(id) if app_ref.state.room_by_id(id).is_some() => {
                self.filter.clone()
            }
            PopoverFilter::Zone(id) if app_ref.state.zone_by_id(id).is_some() => {
                self.filter.clone()
            }
            PopoverFilter::All => PopoverFilter::All,
            _ => app_ref
                .state
                .rooms
                .first()
                .map(|r| PopoverFilter::Room(r.id.clone()))
                .unwrap_or(PopoverFilter::All),
        }
    }

    fn render_quick_light_row(
        &self,
        light: Light,
        is_expanded: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let is_on = light.on.on;
        let bri = light.brightness();
        let preview = light.preview_rgb();
        let supports_dimming = light.supports_dimming();
        let supports_color = light.supports_color();
        let supports_ct = light.supports_color_temp();
        let can_quick_edit = supports_color || supports_ct;

        let (hue, sat, _) = rgb_to_hsv(preview);
        let (min_mirek, max_mirek) = light.mirek_range();

        let subtitle = if let Some(ct) = light.color_temperature
            && ct.mirek_valid
            && let Some(m) = ct.mirek
        {
            format!("{}K", mirek_to_kelvin(m))
        } else if supports_color {
            preview.hex_string()
        } else if supports_dimming {
            "Dimmable".to_string()
        } else {
            "Switch".to_string()
        };

        let app_toggle = self.app.clone();
        let app_bri = self.app.clone();
        let app_hue = self.app.clone();
        let app_swatch = self.app.clone();
        let app_temp = self.app.clone();

        let id_expand = light.id.clone();
        let id_toggle = light.id.clone();
        let id_bri = light.id.clone();
        let id_hue = light.id.clone();
        let id_swatch = light.id.clone();
        let id_temp = light.id.clone();
        let id_studio = light.id.clone();

        div()
            .id(SharedString::from(format!("pop-light-{}", light.id)))
            .w_full()
            .p(px(12.0))
            .rounded(px(14.0))
            .bg(Theme::card_background(preview, is_on, bri / 100.0))
            .border_1()
            .border_color(if is_expanded {
                Theme::rgb8_to_hsla(preview, 0.72)
            } else if is_on {
                Theme::rgb8_to_hsla(preview, 0.22)
            } else {
                Theme::border_subtle()
            })
            .flex()
            .flex_col()
            .gap(px(10.0))
            // Header row: orb + name/subtitle + expand badge + power switch
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id(SharedString::from(format!("pop-expand-{}", light.id)))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.expanded_light_id.as_deref() == Some(id_expand.as_str()) {
                                    this.expanded_light_id = None;
                                } else {
                                    this.expanded_light_id = Some(id_expand.clone());
                                }
                                cx.notify();
                            }))
                            .child(render_light_orb(preview, is_on, 26.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if is_on {
                                                Theme::text_primary()
                                            } else {
                                                Theme::text_secondary()
                                            })
                                            .truncate()
                                            .child(light.metadata.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(Theme::text_muted())
                                            .truncate()
                                            .child(if can_quick_edit {
                                                format!(
                                                    "{subtitle} · {}",
                                                    if is_expanded { "Hide edit" } else { "Quick edit" }
                                                )
                                            } else {
                                                subtitle
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        render_power_switch(
                            SharedString::from(format!("pop-toggle-{}", light.id)),
                            is_on,
                            preview,
                        )
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            let lid = id_toggle.clone();
                            app_toggle.update(cx, |app, cx| {
                                app.toggle_light(lid, cx);
                            });
                        })
                        .on_mouse_up(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        }),
                    ),
            )
            // Tactile brightness pill bar
            .when(supports_dimming, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.0))
                        .child(div().flex_1().child(render_slider(
                            SharedString::from(format!("pop-bri-{}", light.id)),
                            bri / 100.0,
                            SliderTrack::BrightnessPill {
                                accent: preview,
                                enabled: is_on,
                                height: 22.0,
                            },
                            move |ratio, commit, _window, cx| {
                                let next = (ratio * 100.0).max(1.0);
                                let lid = id_bri.clone();
                                app_bri.update(cx, |app, cx| {
                                    app.set_light_brightness(lid, next, commit, cx);
                                });
                            },
                        )))
                        .child(
                            div()
                                .w(px(34.0))
                                .text_right()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if is_on {
                                    Theme::text_primary()
                                } else {
                                    Theme::text_muted()
                                })
                                .child(if is_on {
                                    format!("{}%", bri.round() as u32)
                                } else {
                                    "Off".to_string()
                                }),
                        ),
                )
            })
            // Inline Quick-Edit drawer (color orbs + white Kelvin orbs + Hue spectrum + Full Studio jump)
            .when(is_expanded, |el| {
                el.child(
                    div()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(Theme::border_subtle())
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        // Color swatches + Hue slider
                        .when(supports_color, |el| {
                            let app_sw = app_swatch.clone();
                            let lid_sw = id_swatch.clone();
                            let app_h = app_hue.clone();
                            let lid_h = id_hue.clone();
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .children(QUICK_SWATCHES.iter().enumerate().map(
                                        |(i, &hex)| {
                                            let c = Rgb8::from_hex(hex);
                                            let app_c = app_sw.clone();
                                            let lid_c = lid_sw.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "pop-sw-{}-{i}",
                                                    light.id
                                                )))
                                                .w(px(28.0))
                                                .h(px(28.0))
                                                .rounded_full()
                                                .bg(rgb(hex))
                                                .border_1()
                                                .border_color(rgba(0xFFFFFF33))
                                                .hover(|s| s.border_color(rgb(0xFFFFFF)))
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    let lid = lid_c.clone();
                                                    app_c.update(cx, |app, cx| {
                                                        app.set_light_rgb(lid, c, true, cx);
                                                    });
                                                })
                                        },
                                    )),
                            )
                            .child(render_slider(
                                SharedString::from(format!("pop-hue-{}", light.id)),
                                hue / 360.0,
                                SliderTrack::HueSpectrum,
                                move |ratio, commit, _window, cx| {
                                    let next_hue = ratio * 360.0;
                                    let next_sat = if sat < 0.15 { 0.9 } else { sat };
                                    let lid = lid_h.clone();
                                    let rgb_val = hsv_to_rgb(next_hue, next_sat, 1.0);
                                    app_h.update(cx, |app, cx| {
                                        app.set_light_rgb(lid, rgb_val, commit, cx);
                                    });
                                },
                            ))
                        })
                        // White temperature presets
                        .when(supports_ct, |el| {
                            let app_t = app_temp.clone();
                            let lid_t = id_temp.clone();
                            el.child(div().flex().gap(px(5.0)).children(TEMP_PRESETS.iter().map(
                                |preset| {
                                    let m = preset.mirek.clamp(min_mirek, max_mirek);
                                    let sw = mirek_to_rgb(m);
                                    let app_c = app_t.clone();
                                    let lid_c = lid_t.clone();
                                    div()
                                        .id(SharedString::from(format!(
                                            "pop-ct-{}-{}",
                                            light.id, preset.name
                                        )))
                                        .flex_1()
                                        .py(px(5.0))
                                        .rounded(px(8.0))
                                        .bg(rgba(0xFFFFFF0A))
                                        .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                        .border_1()
                                        .border_color(Theme::border_subtle())
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(4.0))
                                        .on_click(move |_, _, cx| {
                                            let lid = lid_c.clone();
                                            app_c.update(cx, |app, cx| {
                                                app.set_light_mirek(lid, m, true, cx);
                                            });
                                        })
                                        .child(
                                            div()
                                                .w(px(8.0))
                                                .h(px(8.0))
                                                .rounded_full()
                                                .bg(rgb(sw.to_hex())),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(Theme::text_secondary())
                                                .child(preset.name),
                                        )
                                },
                            )))
                        })
                        // Jump to Full Studio inspector for effects & fine-tuning
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pop-more-{}", light.id)))
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(6.0))
                                        .hover(|s| s.bg(rgba(0xFFFFFF12)))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(Theme::accent_hover())
                                        .on_click(move |_, window, cx| {
                                            let lid = id_studio.clone();
                                            AppShell::note_popover_dismissed(cx);
                                            window.remove_window();
                                            AppShell::open_studio(cx, Some(lid), false);
                                        })
                                        .child("Effects & fine-tune in Studio ↗"),
                                ),
                        ),
                )
            })
    }

    fn render_scene_chip(&self, scene: Scene) -> impl IntoElement {
        let is_active = scene.is_active();
        let swatches = scene.swatch_colors();
        let c1 = swatches
            .first()
            .copied()
            .unwrap_or(Rgb8::from_hex(0xF59E0B));
        let c2 = swatches.get(1).copied().unwrap_or(Theme::darken(c1, 0.25));
        let app_scene = self.app.clone();
        let scene_id = scene.id.clone();

        div()
            .id(SharedString::from(format!("pop-scene-{}", scene.id)))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(10.0))
            .cursor_pointer()
            .bg(Theme::scene_background(c1, c2, is_active))
            .border_1()
            .border_color(if is_active {
                Theme::rgb8_to_hsla(c1, 0.85)
            } else {
                Theme::border_subtle()
            })
            .hover(|s| s.border_color(Theme::rgb8_to_hsla(c1, 0.7)))
            .flex()
            .items_center()
            .gap(px(6.0))
            .on_click(move |_, _, cx| {
                let sid = scene_id.clone();
                app_scene.update(cx, |app, cx| {
                    app.recall_scene(sid, false, cx);
                });
            })
            .child(
                div()
                    .w(px(8.0))
                    .h(px(8.0))
                    .rounded_full()
                    .bg(rgb(c1.to_hex())),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(Theme::text_primary())
                    .whitespace_nowrap()
                    .child(scene.metadata.name),
            )
    }
}

impl Render for PopoverView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_ref = self.app.read(cx);
        let filter = self.resolve_filter(app_ref);
        let total_all = app_ref.state.lights.len();
        let on_all = app_ref.state.lights.iter().filter(|l| l.on.on).count();

        let (status_dot, status_label) = match &app_ref.mode {
            ConnectionMode::Live {
                bridge_ip,
                sse_live,
            } => (
                if *sse_live {
                    Theme::success()
                } else {
                    Theme::warning()
                },
                format!(
                    "{} · {bridge_ip}",
                    if *sse_live { "Live" } else { "Syncing" }
                ),
            ),
            ConnectionMode::Demo => (Theme::accent_violet(), "Demo Home".to_string()),
            ConnectionMode::Setup => (Theme::text_muted(), "Not Connected".to_string()),
        };

        let room_pills: Vec<(PopoverFilter, String, bool, Rgb8)> = app_ref
            .state
            .rooms
            .iter()
            .map(|r| {
                let ls = app_ref.state.lights_for_group(r);
                let first_on = ls.iter().find(|l| l.on.on).map(|l| l.preview_rgb());
                (
                    PopoverFilter::Room(r.id.clone()),
                    r.metadata.name.clone(),
                    first_on.is_some(),
                    first_on.unwrap_or(Rgb8::from_hex(0x63636E)),
                )
            })
            .chain(app_ref.state.zones.iter().map(|z| {
                let ls = app_ref.state.lights_for_group(z);
                let first_on = ls.iter().find(|l| l.on.on).map(|l| l.preview_rgb());
                (
                    PopoverFilter::Zone(z.id.clone()),
                    z.metadata.name.clone(),
                    first_on.is_some(),
                    first_on.unwrap_or(Rgb8::from_hex(0x63636E)),
                )
            }))
            .collect();

        let (active_group_id, group_name, lights, scenes): (
            Option<String>,
            String,
            Vec<Light>,
            Vec<Scene>,
        ) = match &filter {
            PopoverFilter::All => (
                None,
                "All Lights".to_string(),
                app_ref.state.lights.clone(),
                Vec::new(),
            ),
            PopoverFilter::Room(id) => {
                if let Some(r) = app_ref.state.room_by_id(id) {
                    (
                        Some(r.id.clone()),
                        r.metadata.name.clone(),
                        app_ref
                            .state
                            .lights_for_group(r)
                            .into_iter()
                            .cloned()
                            .collect(),
                        app_ref
                            .state
                            .scenes_for_group(&r.id)
                            .into_iter()
                            .cloned()
                            .collect(),
                    )
                } else {
                    (None, "Room".to_string(), Vec::new(), Vec::new())
                }
            }
            PopoverFilter::Zone(id) => {
                if let Some(z) = app_ref.state.zone_by_id(id) {
                    (
                        Some(z.id.clone()),
                        z.metadata.name.clone(),
                        app_ref
                            .state
                            .lights_for_group(z)
                            .into_iter()
                            .cloned()
                            .collect(),
                        app_ref
                            .state
                            .scenes_for_group(&z.id)
                            .into_iter()
                            .cloned()
                            .collect(),
                    )
                } else {
                    (None, "Zone".to_string(), Vec::new(), Vec::new())
                }
            }
        };

        let on_in_view = lights.iter().filter(|l| l.on.on).count();
        let any_in_view = on_in_view > 0;
        let avg_bri = if on_in_view > 0 {
            lights
                .iter()
                .filter(|l| l.on.on)
                .map(|l| l.brightness())
                .sum::<f32>()
                / on_in_view as f32
        } else {
            let dim: Vec<f32> = lights
                .iter()
                .filter(|l| l.supports_dimming())
                .map(|l| l.brightness())
                .collect();
            if dim.is_empty() {
                0.0
            } else {
                dim.iter().sum::<f32>() / dim.len() as f32
            }
        };
        let hero_accent = lights
            .iter()
            .find(|l| l.on.on)
            .map(|l| l.preview_rgb())
            .unwrap_or(Rgb8::from_hex(0xF59E0B));

        let app_all_on = self.app.clone();
        let app_all_off = self.app.clone();
        let app_refresh = self.app.clone();
        let app_grp_toggle = self.app.clone();
        let app_grp_bri = self.app.clone();
        let app_for_refresh_action = self.app.clone();
        let expanded_id = self.expanded_light_id.clone();

        // Outer wrapper: rounded transparent corners on macOS, crisp borderless opaque surface on Windows.
        div()
            .id("hue-popover-root")
            .track_focus(&self.focus_handle)
            .size_full()
            .rounded(px(if cfg!(target_os = "windows") {
                0.0
            } else {
                16.0
            }))
            .bg(if cfg!(target_os = "windows") {
                rgba(0x0C0C0FFF)
            } else {
                rgba(0x0C0C0FF5)
            })
            .border_1()
            .border_color(Theme::border_medium())
            .overflow_hidden()
            .text_color(Theme::text_primary())
            .flex()
            .flex_col()
            .on_action(move |_: &RefreshState, _, cx| {
                app_for_refresh_action.update(cx, |app, cx| app.refresh_state(cx));
            })
            .on_action(|_: &CloseInspector, window, cx| {
                AppShell::note_popover_dismissed(cx);
                window.remove_window();
            })
            .on_action(|_: &QuitApp, _, cx| {
                cx.quit();
            })
            // Header bar
            .child(
                div()
                    .px(px(14.0))
                    .py(px(12.0))
                    .border_b_1()
                    .border_color(Theme::border_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded_full()
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(rgb(0xFBBF24), 0.0),
                                        linear_color_stop(rgb(0xEC4899), 1.0),
                                    ))
                                    .shadow(vec![BoxShadow {
                                        color: rgba(0xF59E0B55).into(),
                                        offset: point(px(0.0), px(0.0)),
                                        blur_radius: px(10.0),
                                        spread_radius: px(0.0),
                                    }]),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_primary())
                                    .child("Hue"),
                            )
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(0xFFFFFF0D))
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .child(format!("{on_all}/{total_all}")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("pop-all-on")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xFFFFFF0D))
                                    .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::text_primary())
                                    .on_click(move |_, _, cx| {
                                        app_all_on.update(cx, |app, cx| {
                                            app.set_all_lights_power(true, cx);
                                        });
                                    })
                                    .child("All On"),
                            )
                            .child(
                                div()
                                    .id("pop-all-off")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xF8717118))
                                    .hover(|s| s.bg(rgba(0xF871712C)))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::danger())
                                    .on_click(move |_, _, cx| {
                                        app_all_off.update(cx, |app, cx| {
                                            app.set_all_lights_power(false, cx);
                                        });
                                    })
                                    .child("All Off"),
                            ),
                    ),
            )
            // Room & Zone filter pill strip
            .child(
                div()
                    .px(px(12.0))
                    .py(px(9.0))
                    .border_b_1()
                    .border_color(Theme::border_subtle())
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child({
                        let is_cur = filter == PopoverFilter::All;
                        div()
                            .id("pop-pill-all")
                            .px(px(9.0))
                            .py(px(4.0))
                            .rounded(px(999.0))
                            .cursor_pointer()
                            .bg(if is_cur {
                                rgba(0xFFFFFF1A)
                            } else {
                                rgba(0xFFFFFF08)
                            })
                            .hover(|s| s.bg(rgba(0xFFFFFF14)))
                            .border_1()
                            .border_color(if is_cur {
                                Theme::border_strong()
                            } else {
                                Theme::border_subtle()
                            })
                            .text_xs()
                            .font_weight(if is_cur {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(if is_cur {
                                Theme::text_primary()
                            } else {
                                Theme::text_secondary()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.filter = PopoverFilter::All;
                                cx.notify();
                            }))
                            .child("All")
                    })
                    .children(room_pills.into_iter().enumerate().map(
                        |(idx, (target, name, any_on, dot_rgb))| {
                            let is_cur = filter == target;
                            div()
                                .id(SharedString::from(format!("pop-pill-{idx}")))
                                .px(px(9.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .cursor_pointer()
                                .bg(if is_cur {
                                    rgba(0xFFFFFF1A)
                                } else {
                                    rgba(0xFFFFFF08)
                                })
                                .hover(|s| s.bg(rgba(0xFFFFFF14)))
                                .border_1()
                                .border_color(if is_cur {
                                    Theme::border_strong()
                                } else {
                                    Theme::border_subtle()
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.filter = target.clone();
                                    cx.notify();
                                }))
                                .when(any_on, |el| {
                                    el.child(
                                        div()
                                            .w(px(6.0))
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(rgb(dot_rgb.to_hex())),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if is_cur {
                                            gpui::FontWeight::SEMIBOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .text_color(if is_cur {
                                            Theme::text_primary()
                                        } else {
                                            Theme::text_secondary()
                                        })
                                        .child(name),
                                )
                        },
                    )),
            )
            // Scrollable body: Room Master Bar + Scenes + Quick-Edit Lights
            .child(
                div()
                    .id("popover-body-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    // Room master control strip
                    .when_some(active_group_id, |el, gid| {
                        let gid_toggle = gid.clone();
                        let gid_slider = gid.clone();
                        el.child(
                            div()
                                .p(px(12.0))
                                .rounded(px(13.0))
                                .bg(Theme::hero_background(
                                    hero_accent,
                                    Theme::darken(hero_accent, 0.35),
                                    any_in_view,
                                ))
                                .border_1()
                                .border_color(if any_in_view {
                                    Theme::rgb8_to_hsla(hero_accent, 0.28)
                                } else {
                                    Theme::border_subtle()
                                })
                                .flex()
                                .flex_col()
                                .gap(px(9.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(Theme::text_primary())
                                                .child(format!("{group_name} Master")),
                                        )
                                        .child(
                                            render_mini_toggle(
                                                SharedString::from(format!("pop-gtog-{gid}")),
                                                any_in_view,
                                                hero_accent,
                                            )
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                move |_, _, cx| {
                                                    cx.stop_propagation();
                                                    let g = gid_toggle.clone();
                                                    app_grp_toggle.update(cx, |app, cx| {
                                                        app.toggle_group(g, !any_in_view, cx);
                                                    });
                                                },
                                            ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(9.0))
                                        .child(div().flex_1().child(render_slider(
                                            SharedString::from(format!("pop-gbri-{gid}")),
                                            avg_bri / 100.0,
                                            SliderTrack::BrightnessPill {
                                                accent: hero_accent,
                                                enabled: any_in_view,
                                                height: 24.0,
                                            },
                                            move |ratio, commit, _window, cx| {
                                                let bri = (ratio * 100.0).max(1.0);
                                                let g = gid_slider.clone();
                                                app_grp_bri.update(cx, |app, cx| {
                                                    app.set_group_brightness(g, bri, commit, cx);
                                                });
                                            },
                                        )))
                                        .child(
                                            div()
                                                .w(px(34.0))
                                                .text_right()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(if any_in_view {
                                                    Theme::text_primary()
                                                } else {
                                                    Theme::text_muted()
                                                })
                                                .child(format!("{}%", avg_bri.round() as u32)),
                                        ),
                                ),
                        )
                    })
                    // Quick Scenes row
                    .when(!scenes.is_empty(), |el| {
                        el.child(
                            div().flex().flex_wrap().gap(px(6.0)).children(
                                scenes
                                    .into_iter()
                                    .take(6)
                                    .map(|scene| self.render_scene_chip(scene)),
                            ),
                        )
                    })
                    // Lights list
                    .children(lights.into_iter().map(|light| {
                        let is_exp = expanded_id.as_deref() == Some(light.id.as_str());
                        self.render_quick_light_row(light, is_exp, cx)
                    })),
            )
            // Compact footer bar
            .child(
                div()
                    .px(px(14.0))
                    .py(px(10.0))
                    .border_t_1()
                    .border_color(Theme::border_subtle())
                    .bg(rgba(0x09090BCC))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("pop-status-connect")
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .on_click(|_, window, cx| {
                                AppShell::note_popover_dismissed(cx);
                                window.remove_window();
                                AppShell::open_studio(cx, None, true);
                            })
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(status_dot),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .truncate()
                                    .child(status_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("pop-refresh")
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(6.0))
                                    .bg(rgba(0xFFFFFF08))
                                    .hover(|s| s.bg(rgba(0xFFFFFF16)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .on_click(move |_, _, cx| {
                                        app_refresh.update(cx, |app, cx| app.refresh_state(cx));
                                    })
                                    .child("↻"),
                            )
                            .child(
                                div()
                                    .id("pop-open-studio")
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xF59E0B22))
                                    .hover(|s| s.bg(rgba(0xF59E0B38)))
                                    .border_1()
                                    .border_color(rgba(0xF59E0B55))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::accent_hover())
                                    .on_click(|_, window, cx| {
                                        AppShell::note_popover_dismissed(cx);
                                        window.remove_window();
                                        AppShell::open_studio(cx, None, false);
                                    })
                                    .child("Studio ↗"),
                            )
                            .child(
                                div()
                                    .id("pop-quit")
                                    .px(px(7.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xFFFFFF08))
                                    .hover(|s| s.bg(rgba(0xF8717126)))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .on_click(|_, _, cx| {
                                        cx.quit();
                                    })
                                    .child("Quit"),
                            ),
                    ),
            )
    }
}
