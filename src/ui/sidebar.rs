use gpui::{
    BoxShadow, Context, MouseButton, SharedString, div, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgb, rgba,
};

use crate::hue::color::Rgb8;
use crate::ui::app::{ConnectionMode, HueApp, NavSection};
use crate::ui::components::render_mini_toggle;
use crate::ui::theme::Theme;

impl HueApp {
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total_lights = self.state.lights.len();
        let active_lights = self.state.lights.iter().filter(|l| l.on.on).count();

        let (status_dot, status_text) = match &self.mode {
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

        let rooms_list: Vec<_> = self
            .state
            .rooms
            .iter()
            .map(|room| {
                let lights = self.state.lights_for_group(room);
                let on_count = lights.iter().filter(|l| l.on.on).count();
                let total = lights.len();
                let colors: Vec<Rgb8> = lights
                    .iter()
                    .filter(|l| l.on.on)
                    .take(3)
                    .map(|l| l.preview_rgb())
                    .collect();
                (
                    room.id.clone(),
                    room.metadata.name.clone(),
                    on_count,
                    total,
                    colors,
                )
            })
            .collect();

        let zones_list: Vec<_> = self
            .state
            .zones
            .iter()
            .map(|zone| {
                let lights = self.state.lights_for_group(zone);
                let on_count = lights.iter().filter(|l| l.on.on).count();
                let total = lights.len();
                let colors: Vec<Rgb8> = lights
                    .iter()
                    .filter(|l| l.on.on)
                    .take(3)
                    .map(|l| l.preview_rgb())
                    .collect();
                (
                    zone.id.clone(),
                    zone.metadata.name.clone(),
                    on_count,
                    total,
                    colors,
                )
            })
            .collect();

        div()
            .w(px(248.0))
            .h_full()
            .flex_shrink_0()
            .bg(Theme::bg_sidebar())
            .border_r_1()
            .border_color(Theme::border_subtle())
            .flex()
            .flex_col()
            // Top macOS traffic-light clearance + brand header
            .child(
                div()
                    .pt(px(if cfg!(target_os = "macos") {
                        44.0
                    } else {
                        18.0
                    }))
                    .px(px(16.0))
                    .pb(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        // Luminous multi-tone emblem
                                        div()
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded_full()
                                            .bg(linear_gradient(
                                                135.0,
                                                linear_color_stop(rgb(0xFBBF24), 0.0),
                                                linear_color_stop(rgb(0xEC4899), 1.0),
                                            ))
                                            .shadow(vec![BoxShadow {
                                                color: rgba(0xF59E0B55).into(),
                                                offset: point(px(0.0), px(0.0)),
                                                blur_radius: px(12.0),
                                                spread_radius: px(0.0),
                                            }]),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(Theme::text_primary())
                                            .child("Hue Studio"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-refresh-icon")
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xFFFFFF08))
                                    .hover(|s| s.bg(rgba(0xFFFFFF14)))
                                    .border_1()
                                    .border_color(Theme::border_subtle())
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_state(cx);
                                    }))
                                    .child("↻"),
                            ),
                    )
                    // Status pill
                    .child(
                        div()
                            .id("sidebar-status-pill")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(999.0))
                            .bg(rgba(0xFFFFFF07))
                            .hover(|s| s.bg(rgba(0xFFFFFF0E)))
                            .border_1()
                            .border_color(Theme::border_subtle())
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = NavSection::Connect;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(status_dot),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .truncate()
                                    .child(status_text),
                            ),
                    ),
            )
            // Scrollable navigation list
            .child(
                div()
                    .id("sidebar-nav-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.0))
                    .pb(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    // All Lights overview
                    .child(
                        div()
                            .id("nav-all-lights")
                            .px(px(11.0))
                            .py(px(9.0))
                            .rounded(px(10.0))
                            .cursor_pointer()
                            .bg(if self.nav == NavSection::AllLights {
                                rgba(0xFFFFFF12)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgba(0xFFFFFF0C)))
                            .border_1()
                            .border_color(if self.nav == NavSection::AllLights {
                                Theme::border_medium()
                            } else {
                                rgba(0x00000000).into()
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = NavSection::AllLights;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::text_primary())
                                    .child("All Lights"),
                            )
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(0xFFFFFF0D))
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .child(format!("{active_lights}/{total_lights}")),
                            ),
                    )
                    // Rooms section
                    .when(!rooms_list.is_empty(), |el| {
                        el.child(self.render_nav_group_section("ROOMS", false, rooms_list, cx))
                    })
                    // Zones section
                    .when(!zones_list.is_empty(), |el| {
                        el.child(self.render_nav_group_section("ZONES", true, zones_list, cx))
                    }),
            )
            // Bottom master dock
            .child(
                div()
                    .p(px(12.0))
                    .border_t_1()
                    .border_color(Theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-all-on")
                                    .flex_1()
                                    .py(px(8.0))
                                    .rounded(px(9.0))
                                    .bg(rgba(0xFFFFFF0B))
                                    .hover(|s| s.bg(rgba(0xFFFFFF15)))
                                    .border_1()
                                    .border_color(Theme::border_subtle())
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::text_primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_lights_power(true, cx);
                                    }))
                                    .child("All On"),
                            )
                            .child(
                                div()
                                    .id("btn-all-off")
                                    .flex_1()
                                    .py(px(8.0))
                                    .rounded(px(9.0))
                                    .bg(rgba(0xF8717114))
                                    .hover(|s| s.bg(rgba(0xF8717126)))
                                    .border_1()
                                    .border_color(rgba(0xF8717133))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::danger())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_all_lights_power(false, cx);
                                    }))
                                    .child("All Off"),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-bridge-setup")
                            .w_full()
                            .py(px(8.0))
                            .rounded(px(9.0))
                            .bg(if self.nav == NavSection::Connect {
                                rgba(0xF59E0B24)
                            } else {
                                rgba(0xFFFFFF06)
                            })
                            .hover(|s| s.bg(rgba(0xFFFFFF10)))
                            .border_1()
                            .border_color(if self.nav == NavSection::Connect {
                                rgba(0xF59E0B66).into()
                            } else {
                                Theme::border_subtle()
                            })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(if self.nav == NavSection::Connect {
                                Theme::accent_hover()
                            } else {
                                Theme::text_secondary()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = NavSection::Connect;
                                cx.notify();
                            }))
                            .child("Bridge Settings"),
                    ),
            )
    }

    fn render_nav_group_section(
        &self,
        heading: &'static str,
        is_zone: bool,
        items: Vec<(String, String, usize, usize, Vec<Rgb8>)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefix = if is_zone { "zone" } else { "room" };
        div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .px(px(10.0))
                    .pb(px(4.0))
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(Theme::text_muted())
                    .child(heading),
            )
            .children(items.into_iter().map(
                |(id, name, on_count, total, colors)| {
                    let is_selected = if is_zone {
                        self.nav == NavSection::Zone(id.clone())
                    } else {
                        self.nav == NavSection::Room(id.clone())
                    };
                    let any_on = on_count > 0;
                    let accent = colors
                        .first()
                        .copied()
                        .unwrap_or(Rgb8::from_hex(0xF59E0B));
                    let id_nav = id.clone();
                    let id_toggle = id.clone();

                    div()
                        .id(SharedString::from(format!("nav-{prefix}-{id}")))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .bg(if is_selected {
                            rgba(0xFFFFFF12)
                        } else {
                            rgba(0x00000000)
                        })
                        .hover(|s| s.bg(rgba(0xFFFFFF0A)))
                        .border_1()
                        .border_color(if is_selected {
                            Theme::border_medium()
                        } else {
                            rgba(0x00000000).into()
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.nav = if is_zone {
                                NavSection::Zone(id_nav.clone())
                            } else {
                                NavSection::Room(id_nav.clone())
                            };
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(if is_selected {
                                            gpui::FontWeight::SEMIBOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .text_color(if is_selected || any_on {
                                            Theme::text_primary()
                                        } else {
                                            Theme::text_secondary()
                                        })
                                        .truncate()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .when(!colors.is_empty(), |el| {
                                            el.child(div().flex().items_center().gap(px(3.0)).children(
                                                colors.into_iter().map(|c| {
                                                    div()
                                                        .w(px(6.0))
                                                        .h(px(6.0))
                                                        .rounded_full()
                                                        .bg(rgb(c.to_hex()))
                                                }),
                                            ))
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(Theme::text_muted())
                                                .child(if any_on {
                                                    format!("{on_count}/{total} on")
                                                } else {
                                                    format!("{total} off")
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            render_mini_toggle(
                                SharedString::from(format!("sb-toggle-{prefix}-{id}")),
                                any_on,
                                accent,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_group(id_toggle.clone(), !any_on, cx);
                                }),
                            ),
                        )
                },
            ))
    }
}
