#![allow(unexpected_cfgs)]

/// Anchoring geometry of the native tray / menu bar status item in screen-local logical coordinates.
#[derive(Debug, Clone, Copy)]
pub struct TrayAnchor {
    /// Horizontal center of the tray icon relative to its screen's left edge.
    pub icon_center_x: f32,
    /// Anchor Y edge relative to the screen's top edge:
    /// - When `dock_above` is `false` (macOS top menu bar), the bottom edge of the menu bar.
    /// - When `dock_above` is `true` (Windows bottom taskbar), the top edge of the taskbar.
    pub anchor_y: f32,
    /// If `true`, open the popover above `anchor_y`; otherwise open below `anchor_y`.
    pub dock_above: bool,
    /// Dimensions of the screen containing the tray icon.
    pub screen_width: f32,
    #[allow(dead_code)]
    pub screen_height: f32,
    /// Global X origin of the screen (used to match the GPUI `DisplayId`).
    pub screen_origin_x: f32,
}

/// High-level commands emitted by the native macOS menu bar or Windows system tray.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum TrayCommand {
    TogglePopover(TrayAnchor),
    OpenStudio,
    Quit,
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::sync::{Once, OnceLock};

    use cocoa::appkit::{
        NSApplication, NSApplicationActivationPolicy, NSScreen, NSStatusBar, NSStatusItem,
        NSVariableStatusItemLength, NSWindow,
    };
    use cocoa::base::{BOOL, NO, YES, id, nil};
    use cocoa::foundation::{NSRect, NSString};
    use objc::declare::ClassDecl;
    use objc::runtime::{Class, Object, Sel};
    use objc::{class, msg_send, sel, sel_impl};

    use super::{TrayAnchor, TrayCommand};

    static TRAY_SENDER: OnceLock<async_channel::Sender<TrayCommand>> = OnceLock::new();
    static REGISTER_TARGET_CLASS: Once = Once::new();
    static mut TARGET_CLASS: *const Class = std::ptr::null();

    /// Switch the app to macOS Accessory mode so it lives cleanly in the top menu bar
    /// without cluttering the Dock, while still allowing both Popover and Full Studio windows.
    pub fn set_accessory_activation_policy() {
        unsafe {
            let app = NSApplication::sharedApplication(nil);
            app.setActivationPolicy_(
                NSApplicationActivationPolicy::NSApplicationActivationPolicyAccessory,
            );
        }
    }

    pub struct PlatformStatusTray {
        status_item: id,
        _target: id,
    }

    impl PlatformStatusTray {
        pub fn new(tx: async_channel::Sender<TrayCommand>) -> Self {
            let _ = TRAY_SENDER.set(tx);
            let target_cls = ensure_target_class();

            unsafe {
                let status_bar = NSStatusBar::systemStatusBar(nil);
                let status_item: id =
                    status_bar.statusItemWithLength_(NSVariableStatusItemLength);
                let _: id = msg_send![status_item, retain];

                let target: id = msg_send![target_cls, new];
                let button: id = status_item.button();
                if button != nil {
                    let _: () = msg_send![button, setTarget: target];
                    let _: () = msg_send![button, setAction: sel!(onStatusItemClick:)];
                    // Store pointer to status_item on the target so the click handler can read its live frame
                    (*target).set_ivar("status_item", status_item as *mut c_void);
                }

                let tray = Self {
                    status_item,
                    _target: target,
                };
                tray.update_status(false, 0, 0);
                tray
            }
        }

        /// Update the native menu bar icon (filled vs outline SF Symbol bulb) and tooltip.
        pub fn update_status(&self, any_on: bool, on_count: usize, total_count: usize) {
            unsafe {
                let button: id = self.status_item.button();
                if button == nil {
                    return;
                }

                let symbol_name = if any_on {
                    "lightbulb.fill"
                } else {
                    "lightbulb"
                };
                let ns_sym = NSString::alloc(nil).init_str(symbol_name);
                let ns_desc = NSString::alloc(nil).init_str("Hue Studio");
                let image: id = msg_send![
                    class!(NSImage),
                    imageWithSystemSymbolName: ns_sym
                    accessibilityDescription: ns_desc
                ];

                if image != nil {
                    let _: () = msg_send![image, setTemplate: YES];
                    let _: () = msg_send![button, setImage: image];
                    let empty = NSString::alloc(nil).init_str("");
                    let _: () = msg_send![button, setTitle: empty];
                } else {
                    let fallback = NSString::alloc(nil).init_str(if any_on { "☀" } else { "○" });
                    let _: () = msg_send![button, setTitle: fallback];
                }

                let tooltip = format_tooltip(on_count, total_count);
                let ns_tip = NSString::alloc(nil).init_str(&tooltip);
                let _: () = msg_send![button, setToolTip: ns_tip];
            }
        }

        /// Query the status item's current screen anchor geometry.
        pub fn current_anchor(&self) -> Option<TrayAnchor> {
            unsafe { anchor_for_status_item(self.status_item) }
        }
    }

    fn ensure_target_class() -> *const Class {
        REGISTER_TARGET_CLASS.call_once(|| {
            let mut decl = ClassDecl::new("HueGpuiTrayTarget", class!(NSObject))
                .expect("failed to declare HueGpuiTrayTarget");
            decl.add_ivar::<*mut c_void>("status_item");
            unsafe {
                decl.add_method(
                    sel!(onStatusItemClick:),
                    on_status_item_click as extern "C" fn(&Object, Sel, id),
                );
            }
            unsafe {
                TARGET_CLASS = decl.register();
            }
        });
        unsafe { TARGET_CLASS }
    }

    extern "C" fn on_status_item_click(this: &Object, _sel: Sel, _sender: id) {
        unsafe {
            let ptr: *mut c_void = *this.get_ivar("status_item");
            let status_item = ptr as id;
            let anchor = anchor_for_status_item(status_item).unwrap_or(TrayAnchor {
                icon_center_x: 1180.0,
                anchor_y: 34.0,
                dock_above: false,
                screen_width: 1440.0,
                screen_height: 900.0,
                screen_origin_x: 0.0,
            });
            if let Some(tx) = TRAY_SENDER.get() {
                let _ = tx.try_send(TrayCommand::TogglePopover(anchor));
            }
        }
    }

    unsafe fn anchor_for_status_item(status_item: id) -> Option<TrayAnchor> {
        unsafe {
            if status_item == nil {
                return None;
            }
            let button: id = status_item.button();
            if button == nil {
                return None;
            }
            let btn_window: id = msg_send![button, window];
            if btn_window == nil {
                return None;
            }
            let btn_frame: NSRect = NSWindow::frame(btn_window);
            let mut screen: id = msg_send![btn_window, screen];
            if screen == nil {
                screen = NSScreen::mainScreen(nil);
            }
            if screen == nil {
                return None;
            }

            let screen_frame: NSRect = NSScreen::frame(screen);
            let visible_frame: NSRect = NSScreen::visibleFrame(screen);

            let icon_center_x =
                ((btn_frame.origin.x - screen_frame.origin.x) + btn_frame.size.width * 0.5) as f32;

            let screen_top = screen_frame.origin.y + screen_frame.size.height;
            let vis_top = visible_frame.origin.y + visible_frame.size.height;
            let menu_bar_h = (screen_top - vis_top).max(24.0);
            let btn_bottom_from_top = (screen_top - btn_frame.origin.y).max(menu_bar_h);

            let _unused_bool: BOOL = NO;
            let _ = _unused_bool;

            Some(TrayAnchor {
                icon_center_x,
                anchor_y: btn_bottom_from_top as f32,
                dock_above: false,
                screen_width: screen_frame.size.width as f32,
                screen_height: screen_frame.size.height as f32,
                screen_origin_x: screen_frame.origin.x as f32,
            })
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::mpsc;

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GWL_STYLE, GetCursorPos, GetMessageW, HWND_TOPMOST, ICON_BIG, ICON_SMALL,
        IMAGE_ICON, IsIconic, IsZoomed, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, MSG, PostMessageW,
        PostThreadMessageW, SC_MOVE, SW_HIDE, SW_MAXIMIZE, SW_NORMAL, SW_RESTORE, SW_SHOW,
        SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageW,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, ShowWindowAsync,
        TranslateMessage, WM_APP, WM_QUIT, WM_SETICON, WM_SYSCOMMAND, WS_POPUP, WS_VISIBLE,
    };

    use super::{TrayAnchor, TrayCommand, format_tooltip};

    const WM_TRAY_UPDATE: u32 = WM_APP + 1;

    pub fn set_accessory_activation_policy() {}

    /// Configure the tray quick-control popover on Windows as a true borderless always-on-top popup.
    pub fn configure_popover_window(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as isize);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                SetForegroundWindow(hwnd);
            }
        }
    }

    /// Apply the embedded Windows `.ico` resource (ID 1) to a GPUI window's taskbar & Alt+Tab icon.
    pub fn apply_window_icon(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                let res_id = 1usize as *const u16;
                let big = LoadImageW(hinst, res_id, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
                let small = LoadImageW(hinst, res_id, IMAGE_ICON, 16, 16, LR_SHARED);
                if !big.is_null() {
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
                }
                if !small.is_null() {
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
                }
            }
        }
    }

    /// Hide a GPUI window on Windows (minimize-to-tray behavior).
    pub fn hide_window(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                ShowWindowAsync(hwnd, SW_HIDE);
            }
        }
    }

    /// Show and bring a previously hidden GPUI window back to the foreground on Windows.
    pub fn show_window(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }

    /// Toggle maximize / restore asynchronously so GPUI processes `WM_SIZE` cleanly after input handling.
    pub fn toggle_maximize_window(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                if IsZoomed(hwnd) != 0 {
                    ShowWindowAsync(hwnd, SW_NORMAL);
                } else {
                    ShowWindowAsync(hwnd, SW_MAXIMIZE);
                }
            }
        }
    }

    /// Begin a native Windows titlebar drag (supports Aero Snap and drag-to-unmaximize).
    pub fn start_window_drag(window: &gpui::Window) {
        if let Some(hwnd) = hwnd_from_window(window) {
            unsafe {
                ReleaseCapture();
                PostMessageW(hwnd, WM_SYSCOMMAND, (SC_MOVE | 0x0002) as usize, 0);
            }
        }
    }

    fn hwnd_from_window(window: &gpui::Window) -> Option<HWND> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as *mut c_void as HWND),
            _ => None,
        }
    }

    struct TrayStatusUpdate {
        any_on: bool,
        on_count: usize,
        total_count: usize,
    }

    pub struct PlatformStatusTray {
        update_tx: mpsc::Sender<TrayStatusUpdate>,
        thread_id: u32,
    }

    impl Drop for PlatformStatusTray {
        fn drop(&mut self) {
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
        }
    }

    impl PlatformStatusTray {
        pub fn new(tx: async_channel::Sender<TrayCommand>) -> Self {
            let (update_tx, update_rx) = mpsc::channel::<TrayStatusUpdate>();
            let (tid_tx, tid_rx) = mpsc::sync_channel::<u32>(1);

            let tx_events = tx.clone();
            std::thread::Builder::new()
                .name("hue-win-tray".into())
                .spawn(move || {
                    let tid = unsafe { GetCurrentThreadId() };

                    let icon_on = build_bulb_icon(true);
                    let icon_off = build_bulb_icon(false);

                    let menu = Menu::new();
                    let open_item = MenuItem::new("Open Hue Studio", true, None);
                    let quit_item = MenuItem::new("Quit Hue Studio", true, None);
                    let open_id = open_item.id().clone();
                    let quit_id = quit_item.id().clone();
                    let _ = menu.append(&open_item);
                    let _ = menu.append(&quit_item);

                    let mut builder = TrayIconBuilder::new()
                        .with_tooltip(format_tooltip(0, 0))
                        .with_menu(Box::new(menu))
                        .with_menu_on_left_click(false);

                    if let Some(icon) = icon_off.clone() {
                        builder = builder.with_icon(icon);
                    }

                    let tray = match builder.build() {
                        Ok(t) => Some(t),
                        Err(err) => {
                            eprintln!("Failed to create Windows system tray icon: {err}");
                            None
                        }
                    };

                    // Forward left-clicks on the Windows tray icon to toggle the docked popover.
                    let tx_click = tx_events.clone();
                    std::thread::Builder::new()
                        .name("hue-win-tray-clicks".into())
                        .spawn(move || {
                            let rx = TrayIconEvent::receiver();
                            while let Ok(event) = rx.recv() {
                                if let TrayIconEvent::Click {
                                    button: MouseButton::Left,
                                    button_state: MouseButtonState::Up,
                                    position,
                                    ..
                                } = event
                                {
                                    let anchor = anchor_from_win32_point(
                                        position.x.round() as i32,
                                        position.y.round() as i32,
                                    );
                                    let _ = tx_click.try_send(TrayCommand::TogglePopover(anchor));
                                }
                            }
                        })
                        .ok();

                    // Forward right-click context menu selections (Open Studio / Quit).
                    std::thread::Builder::new()
                        .name("hue-win-tray-menu".into())
                        .spawn(move || {
                            let rx = MenuEvent::receiver();
                            while let Ok(event) = rx.recv() {
                                if event.id == open_id {
                                    let _ = tx_events.try_send(TrayCommand::OpenStudio);
                                } else if event.id == quit_id {
                                    let _ = tx_events.try_send(TrayCommand::Quit);
                                }
                            }
                        })
                        .ok();

                    // Force creation of this thread's Win32 message queue before sharing thread_id.
                    let mut msg: MSG = unsafe { std::mem::zeroed() };
                    let _ = tid_tx.send(tid);

                    let mut last_any_on: Option<bool> = None;

                    // Standard Win32 message pump dedicated to the tray icon's hidden HWND.
                    unsafe {
                        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                            if msg.message == WM_TRAY_UPDATE {
                                let mut latest = None;
                                while let Ok(u) = update_rx.try_recv() {
                                    latest = Some(u);
                                }
                                if let (Some(u), Some(tray)) = (latest, &tray) {
                                    if last_any_on != Some(u.any_on) {
                                        let icon = if u.any_on {
                                            icon_on.clone()
                                        } else {
                                            icon_off.clone()
                                        };
                                        if let Some(icon) = icon {
                                            let _ = tray.set_icon(Some(icon));
                                        }
                                        last_any_on = Some(u.any_on);
                                    }
                                    let _ = tray
                                        .set_tooltip(Some(format_tooltip(u.on_count, u.total_count)));
                                }
                                continue;
                            }
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }

                    // Explicitly drop `tray` on its owning thread before exit so the icon disappears cleanly.
                    drop(tray);
                })
                .ok();

            let thread_id = tid_rx.recv().unwrap_or(0);
            Self {
                update_tx,
                thread_id,
            }
        }

        pub fn update_status(&self, any_on: bool, on_count: usize, total_count: usize) {
            let _ = self.update_tx.send(TrayStatusUpdate {
                any_on,
                on_count,
                total_count,
            });
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_TRAY_UPDATE, 0, 0);
                }
            }
        }

        #[allow(dead_code)]
        pub fn current_anchor(&self) -> Option<TrayAnchor> {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe {
                if GetCursorPos(&mut pt) != 0 {
                    return Some(anchor_from_win32_point(pt.x, pt.y));
                }
            }
            None
        }
    }

    fn anchor_from_win32_point(px_x: i32, px_y: i32) -> TrayAnchor {
        unsafe {
            let pt = POINT { x: px_x, y: px_y };
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);

            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut info) == 0 {
                return TrayAnchor {
                    icon_center_x: 1700.0,
                    anchor_y: 1032.0,
                    dock_above: true,
                    screen_width: 1920.0,
                    screen_height: 1080.0,
                    screen_origin_x: 0.0,
                };
            }

            let mut dpi_x: u32 = 96;
            let mut dpi_y: u32 = 96;
            let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let scale = (dpi_x as f32 / 96.0).max(1.0);

            let mon = info.rcMonitor;
            let work = info.rcWork;

            let screen_origin_x = mon.left as f32 / scale;
            let screen_width = (mon.right - mon.left) as f32 / scale;
            let screen_height = (mon.bottom - mon.top) as f32 / scale;
            let icon_center_x = (px_x - mon.left) as f32 / scale;

            // Detect top-docked taskbar vs standard bottom-docked taskbar.
            let taskbar_at_top = work.top > mon.top && work.bottom == mon.bottom;
            let (dock_above, anchor_y) = if taskbar_at_top {
                (false, (work.top - mon.top) as f32 / scale)
            } else {
                (true, (work.bottom - mon.top) as f32 / scale)
            };

            TrayAnchor {
                icon_center_x,
                anchor_y,
                dock_above,
                screen_width,
                screen_height,
                screen_origin_x,
            }
        }
    }

    /// Procedurally render a crisp 32x32 RGBA lightbulb icon for the Windows system tray.
    fn build_bulb_icon(any_on: bool) -> Option<Icon> {
        const SIZE: usize = 32;
        let mut rgba = vec![0u8; SIZE * SIZE * 4];

        let cx = 15.5_f32;
        let bulb_cy = 12.0_f32;
        let bulb_r = 9.2_f32;

        for y in 0..SIZE {
            for x in 0..SIZE {
                let fx = x as f32;
                let fy = y as f32;
                let dx = fx - cx;
                let dy = fy - bulb_cy;
                let dist = (dx * dx + dy * dy).sqrt();

                let idx = (y * SIZE + x) * 4;

                // Soft outer glow when lights are on
                if any_on && dist > bulb_r && dist < 14.5 {
                    let t = (1.0 - (dist - bulb_r) / (14.5 - bulb_r)).clamp(0.0, 1.0);
                    let a = (t * t * 110.0) as u8;
                    rgba[idx] = 251;
                    rgba[idx + 1] = 191;
                    rgba[idx + 2] = 36;
                    rgba[idx + 3] = a;
                }

                // Bulb globe (circle + tapered neck)
                let in_neck = fy >= 18.0 && fy <= 22.5 && dx.abs() <= 4.6;
                let in_bulb = dist <= bulb_r || in_neck;

                if in_bulb {
                    if any_on {
                        // Warm luminous amber-to-gold gradient
                        let grad = ((fy - 3.0) / 20.0).clamp(0.0, 1.0);
                        let r = (254.0 - grad * 9.0) as u8;
                        let g = (226.0 - grad * 68.0) as u8;
                        let b = (92.0 - grad * 81.0) as u8;
                        // Anti-aliased edge
                        let alpha = if dist <= bulb_r {
                            ((bulb_r - dist + 0.8).clamp(0.0, 1.0) * 255.0) as u8
                        } else {
                            255
                        };
                        rgba[idx] = r;
                        rgba[idx + 1] = g;
                        rgba[idx + 2] = b;
                        rgba[idx + 3] = alpha;
                    } else {
                        // Clean outline bulb when all lights are off
                        let on_ring = dist >= bulb_r - 2.1 && dist <= bulb_r;
                        let on_neck_edge = in_neck && (dx.abs() >= 2.7 || fy >= 20.8);
                        if on_ring || on_neck_edge {
                            rgba[idx] = 212;
                            rgba[idx + 1] = 212;
                            rgba[idx + 2] = 216;
                            rgba[idx + 3] = 235;
                        }
                    }
                }

                // Screw base bars at bottom of bulb
                let in_base1 = fy >= 23.8 && fy <= 25.6 && dx.abs() <= 4.0;
                let in_base2 = fy >= 26.8 && fy <= 28.4 && dx.abs() <= 2.8;
                if in_base1 || in_base2 {
                    rgba[idx] = if any_on { 228 } else { 161 };
                    rgba[idx + 1] = if any_on { 228 } else { 161 };
                    rgba[idx + 2] = if any_on { 231 } else { 170 };
                    rgba[idx + 3] = 240;
                }
            }
        }

        Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).ok()
    }
}

#[allow(dead_code)]
fn format_tooltip(on_count: usize, total_count: usize) -> String {
    if total_count == 0 {
        "Hue Studio — Click to open quick controls".to_string()
    } else if on_count == 0 {
        format!("Hue Studio — All {total_count} lights off")
    } else {
        format!("Hue Studio — {on_count} of {total_count} lights on")
    }
}

#[cfg(target_os = "macos")]
pub use mac::{PlatformStatusTray, set_accessory_activation_policy};

#[cfg(target_os = "windows")]
pub use win::{
    PlatformStatusTray, apply_window_icon, configure_popover_window, hide_window,
    set_accessory_activation_policy, show_window, start_window_drag, toggle_maximize_window,
};

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn set_accessory_activation_policy() {}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub struct PlatformStatusTray;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl PlatformStatusTray {
    pub fn new(_tx: async_channel::Sender<TrayCommand>) -> Self {
        Self
    }

    pub fn update_status(&self, _any_on: bool, _on_count: usize, _total_count: usize) {}

    #[allow(dead_code)]
    pub fn current_anchor(&self) -> Option<TrayAnchor> {
        None
    }
}
