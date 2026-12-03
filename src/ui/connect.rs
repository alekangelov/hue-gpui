use gpui::{
    Context, SharedString, div, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba,
};

use crate::config::AppConfig;
use crate::ui::app::HueApp;
use crate::ui::theme::Theme;

impl HueApp {
    pub(crate) fn render_connect_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let bridges = self.discovered_bridges.clone();
        let busy = self.busy_label.clone();
        let config_path = AppConfig::display_config_path();

        div()
            .id("connect-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p(px(36.0))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(520.0))
                    .p(px(28.0))
                    .rounded(px(20.0))
                    .bg(linear_gradient(
                        155.0,
                        linear_color_stop(rgba(0x18181EFF), 0.0),
                        linear_color_stop(rgba(0x111115FF), 1.0),
                    ))
                    .border_1()
                    .border_color(Theme::border_medium())
                    .shadow(Theme::panel_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(Theme::text_primary())
                                    .child("Philips Hue Bridge"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(Theme::text_secondary())
                                    .child(format!(
                                        "Local CLIP v2 HTTPS + live SSE sync. Saved to {config_path}."
                                    )),
                            ),
                    )
                    // Discovery row
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(Theme::text_muted())
                                            .child("1. FIND BRIDGE"),
                                    )
                                    .child(
                                        div()
                                            .id("btn-discover")
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(rgba(0xFFFFFF0D))
                                            .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                            .border_1()
                                            .border_color(Theme::border_medium())
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(Theme::text_primary())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.discover_bridges(cx);
                                            }))
                                            .child("Scan Network"),
                                    ),
                            )
                            .when(!bridges.is_empty(), |el| {
                                el.child(div().flex().flex_wrap().gap(px(8.0)).children(
                                    bridges.into_iter().enumerate().map(|(i, b)| {
                                        let ip = b.internal_ip_address.clone();
                                        let ip_click = ip.clone();
                                        let label = match b.name {
                                            Some(name) => format!("{name} · {ip}"),
                                            None => format!("{ip} · {}", b.id),
                                        };
                                        div()
                                            .id(SharedString::from(format!("bridge-chip-{i}")))
                                            .px(px(11.0))
                                            .py(px(6.0))
                                            .rounded(px(9.0))
                                            .bg(rgba(0xF59E0B18))
                                            .hover(|s| s.bg(rgba(0xF59E0B2C)))
                                            .border_1()
                                            .border_color(rgba(0xF59E0B66))
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(Theme::text_primary())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.ip_input.update(cx, |input, cx| {
                                                    input.set_value(ip_click.clone(), cx);
                                                });
                                            }))
                                            .child(label)
                                    }),
                                ))
                            }),
                    )
                    // Bridge IP input
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_muted())
                                    .child("BRIDGE IP ADDRESS"),
                            )
                            .child(self.ip_input.clone()),
                    )
                    // App key input
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_muted())
                                    .child("2. HUE APPLICATION KEY (BLANK TO PAIR)"),
                            )
                            .child(self.key_input.clone()),
                    )
                    // Busy indicator
                    .when_some(busy, |el, label| {
                        el.child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(Theme::accent_hover())
                                .child(label),
                        )
                    })
                    // Action buttons
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("btn-pair-bridge")
                                    .flex_1()
                                    .py(px(11.0))
                                    .rounded(px(10.0))
                                    .bg(rgba(0xFFFFFF0D))
                                    .hover(|s| s.bg(rgba(0xFFFFFF18)))
                                    .border_1()
                                    .border_color(Theme::border_medium())
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::text_primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let ip = this.ip_input.read(cx).value().to_string();
                                        this.pair_bridge(ip, cx);
                                    }))
                                    .child("Press Link & Pair"),
                            )
                            .child(
                                div()
                                    .id("btn-connect-bridge")
                                    .flex_1()
                                    .py(px(11.0))
                                    .rounded(px(10.0))
                                    .bg(linear_gradient(
                                        90.0,
                                        linear_color_stop(rgb(0xF59E0B), 0.0),
                                        linear_color_stop(rgb(0xF97316), 1.0),
                                    ))
                                    .hover(|s| s.bg(Theme::accent_hover()))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x09090B))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.connect_or_pair_from_inputs(cx);
                                    }))
                                    .child("Connect Bridge"),
                            ),
                    )
                    // Demo mode button
                    .child(
                        div()
                            .pt(px(12.0))
                            .border_t_1()
                            .border_color(Theme::border_subtle())
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .child("Want to test locally without a bridge?"),
                            )
                            .child(
                                div()
                                    .id("btn-launch-demo")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(0xFFFFFF08))
                                    .hover(|s| s.bg(rgba(0xFFFFFF14)))
                                    .border_1()
                                    .border_color(Theme::border_subtle())
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(Theme::text_secondary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.enter_demo_mode(cx);
                                    }))
                                    .child("Demo Mode"),
                            ),
                    ),
            )
    }
}
