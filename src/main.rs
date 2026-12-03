#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hue;
mod platform_tray;
mod ui;

use std::rc::Rc;

use gpui::{App, Application, prelude::*};

use platform_tray::{PlatformStatusTray, TrayCommand, set_accessory_activation_policy};
use ui::app::{AppShell, HueApp, bind_keys};

fn main() {
    Application::new().run(|cx: &mut App| {
        bind_keys(cx);
        set_accessory_activation_policy();

        let app = cx.new(HueApp::new);
        AppShell::init(app.clone(), cx);

        let (tray_tx, tray_rx) = async_channel::unbounded::<TrayCommand>();
        let tray = Rc::new(PlatformStatusTray::new(tray_tx));

        // Sync initial tray / menu bar icon state
        {
            let state = &app.read(cx).state;
            let on_count = state.lights.iter().filter(|l| l.on.on).count();
            tray.update_status(on_count > 0, on_count, state.lights.len());
        }

        // Keep the tray / menu bar icon & tooltip synced live with Hue state / SSE updates
        let tray_for_observer = tray.clone();
        cx.observe(&app, move |app, cx| {
            let state = &app.read(cx).state;
            let on_count = state.lights.iter().filter(|l| l.on.on).count();
            tray_for_observer.update_status(on_count > 0, on_count, state.lights.len());
        })
        .detach();

        // Listen for tray / menu bar clicks and context menu commands
        let tray_keepalive = tray.clone();
        cx.spawn(async move |cx| {
            let _keep_tray_alive = tray_keepalive;
            while let Ok(cmd) = tray_rx.recv().await {
                let _ = cx.update(|cx| match cmd {
                    TrayCommand::TogglePopover(anchor) => {
                        AppShell::toggle_popover(anchor, cx);
                    }
                    TrayCommand::OpenStudio => {
                        AppShell::open_studio(cx, None, false);
                    }
                    TrayCommand::Quit => {
                        cx.quit();
                    }
                });
            }
        })
        .detach();

        // On macOS, open the docked popover right under the menu bar icon on launch;
        // on Windows, open Studio while staying alive in the system tray when closed;
        // on Linux (no tray), exit when the last window closes.
        #[cfg(target_os = "macos")]
        {
            if let Some(anchor) = tray.current_anchor() {
                AppShell::open_popover(anchor, app, cx);
            } else {
                AppShell::open_studio(cx, None, false);
            }
        }
        #[cfg(target_os = "windows")]
        {
            AppShell::open_studio(cx, None, false);
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            AppShell::open_studio(cx, None, false);
        }
    });
}
