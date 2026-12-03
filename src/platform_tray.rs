#![allow(unexpected_cfgs)]

/// Anchoring geometry of the native menu bar status item in screen-local top-left coordinates.
#[derive(Debug, Clone, Copy)]
pub struct TrayAnchor {
    /// Horizontal center of the menu bar icon relative to its screen's left edge.
    pub icon_center_x: f32,
    /// Bottom edge of the menu bar relative to its screen's top edge.
    pub menu_bar_bottom_y: f32,
    /// Dimensions of the screen containing the menu bar icon.
    pub screen_width: f32,
    #[allow(dead_code)]
    pub screen_height: f32,
    /// Global X origin of the screen (used to match the GPUI `DisplayId`).
    pub screen_origin_x: f32,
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

    use super::TrayAnchor;

    static TRAY_SENDER: OnceLock<async_channel::Sender<TrayAnchor>> = OnceLock::new();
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

    pub struct MacStatusTray {
        status_item: id,
        _target: id,
    }

    impl MacStatusTray {
        pub fn new(tx: async_channel::Sender<TrayAnchor>) -> Self {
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

                let tooltip = if total_count == 0 {
                    "Hue Studio — Click to open quick controls".to_string()
                } else if on_count == 0 {
                    format!("Hue Studio — All {total_count} lights off")
                } else {
                    format!("Hue Studio — {on_count} of {total_count} lights on")
                };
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
                menu_bar_bottom_y: 34.0,
                screen_width: 1440.0,
                screen_height: 900.0,
                screen_origin_x: 0.0,
            });
            if let Some(tx) = TRAY_SENDER.get() {
                let _ = tx.try_send(anchor);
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
                menu_bar_bottom_y: btn_bottom_from_top as f32,
                screen_width: screen_frame.size.width as f32,
                screen_height: screen_frame.size.height as f32,
                screen_origin_x: screen_frame.origin.x as f32,
            })
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::{MacStatusTray, set_accessory_activation_policy};

#[cfg(not(target_os = "macos"))]
pub fn set_accessory_activation_policy() {}

#[cfg(not(target_os = "macos"))]
pub struct MacStatusTray;

#[cfg(not(target_os = "macos"))]
impl MacStatusTray {
    pub fn new(_tx: async_channel::Sender<TrayAnchor>) -> Self {
        Self
    }

    pub fn update_status(&self, _any_on: bool, _on_count: usize, _total_count: usize) {}

    #[allow(dead_code)]
    pub fn current_anchor(&self) -> Option<TrayAnchor> {
        None
    }
}
