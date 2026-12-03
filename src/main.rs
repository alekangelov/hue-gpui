#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hue;
mod platform_tray;
mod ui;

use std::rc::Rc;

use gpui::{App, Application, prelude::*};

use platform_tray::{MacStatusTray, TrayAnchor, set_accessory_activation_policy};
use ui::app::{AppShell, HueApp, bind_keys};

fn main() {
    Application::new().run(|cx: &mut App| {
        bind_keys(cx);
        set_accessory_activation_policy();

        let app = cx.new(HueApp::new);
        AppShell::init(app.clone(), cx);

        let (tray_tx, tray_rx) = async_channel::unbounded::<TrayAnchor>();
        let tray = Rc::new(MacStatusTray::new(tray_tx));

        // Sync initial menu bar icon state
        {
            let state = &app.read(cx).state;
            let on_count = state.lights.iter().filter(|l| l.on.on).count();
            tray.update_status(on_count > 0, on_count, state.lights.len());
        }

        // Keep the macOS menu bar icon & tooltip synced live with Hue state / SSE updates
        let tray_for_observer = tray.clone();
        cx.observe(&app, move |app, cx| {
            let state = &app.read(cx).state;
            let on_count = state.lights.iter().filter(|l| l.on.on).count();
            tray_for_observer.update_status(on_count > 0, on_count, state.lights.len());
        })
        .detach();

        // Listen for clicks on the top menu bar icon to toggle the docked quick-edit popover
        let tray_keepalive = tray.clone();
        cx.spawn(async move |cx| {
            let _keep_tray_alive = tray_keepalive;
            while let Ok(anchor) = tray_rx.recv().await {
                let _ = cx.update(|cx| {
                    AppShell::toggle_popover(anchor, cx);
                });
            }
        })
        .detach();

        // On macOS, open the docked popover right under the menu bar icon on launch;
        // on other platforms, open the full Studio window.
        #[cfg(target_os = "macos")]
        {
            if let Some(anchor) = tray.current_anchor() {
                AppShell::open_popover(anchor, app, cx);
            } else {
                AppShell::open_studio(cx, None, false);
            }
        }
        #[cfg(not(target_os = "macos"))]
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
