use gpui::{
    BoxShadow, Context, SharedString, div, linear_color_stop, linear_gradient, point, prelude::*,
    px, rgb, rgba,
};

use crate::hue::color::{
    COLOR_PRESETS, TEMP_PRESETS, hsv_to_rgb, mirek_to_kelvin, mirek_to_rgb, rgb_to_hsv,
};
use crate::hue::types::Light;
use crate::ui::app::{HueApp, InspectorTab};
use crate::ui::components::{
    capitalize_effect, effect_accent, render_light_orb, render_power_switch,
};
use crate::ui::slider::{SliderTrack, render_slider};
use crate::ui::theme::Theme;

impl HueApp {
    pub(crate) fn render_inspector(&self, light: Light, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = light.preview_rgb();
        let (hue, sat) = match &self.inspector_hsv {
            Some((id, h, s)) if id == &light.id => (*h, *s),
            _ => {
                let (h, s, _) = rgb_to_hsv(preview);
                (h, s)
            }
        };

        let (min_mirek, max_mirek) = light.mirek_range();
        let cur_mirek = light
            .color_temperature
            .and_then(|ct| ct.mirek)
            .unwrap_or(300)
            .clamp(min_mirek, max_mirek);
        let ct_ratio =
            (max_mirek as f32 - cur_mirek as f32) / (max_mirek - min_mirek).max(1) as f32;
        let bri = light.brightness();
        let is_on = light.on.on;
        let active_effect = light.active_effect().to_string();
        let effects = light.available_effects();

        let supports_color = light.supports_color();
        let supports_ct = light.supports_color_temp();
        let supports_effects = !effects.is_empty();
        let supports_dimming = light.supports_dimming();

        // Resolve active tab to a supported capability
        let active_tab = match self.inspector_tab {
            InspectorTab::Color if supports_color => InspectorTab::Color,
            InspectorTab::Whites if supports_ct => InspectorTab::Whites,
            InspectorTab::Effects if supports_effects => InspectorTab::Effects,
            _ if supports_color => InspectorTab::Color,
            _ if supports_ct => InspectorTab::Whites,
            _ => InspectorTab::Effects,
        };

        let entity = cx.entity().clone();
        let id_toggle = light.id.clone();
        let id_bri = light.id.clone();
        let id_hue = light.id.clone();
        let id_sat = light.id.clone();
        let id_ct = light.id.clone();

        let entity_bri = entity.clone();
        let entity_hue = entity.clone();
        let entity_sat = entity.clone();
        let entity_ct = entity;

        let transition_options = [
            ("Instant", 0u32),
            ("Crisp", 200),
            ("Smooth", 400),
            ("Slow", 1200),
        ];

        div()
            .w(px(352.0))
            .h_full()
            .flex_shrink_0()
            .bg(Theme::bg_panel())
            .border_l_1()
            .border_color(Theme::border_subtle())
            .flex()
            .flex_col()
            // Luminous top header
            .child(
                div()
                    .pt(px(34.0))
                    .px(px(20.0))
                    .pb(px(18.0))
                    .bg(if is_on {
                        linear_gradient(
                            180.0,
                            linear_color_stop(Theme::rgb8_to_hsla(preview, 0.22), 0.0),
                            linear_color_stop(rgba(0x11111500), 1.0),
                        )
                    } else {
                        linear_gradient(
                            180.0,
                            linear_color_stop(rgba(0xFFFFFF06), 0.0),
                            linear_color_stop(rgba(0x11111500), 1.0),
                        )
                    })
                    .border_b_1()
                    .border_color(Theme::border_subtle())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(render_light_orb(preview, is_on, 32.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(Theme::text_primary())
                                            .truncate()
                                            .child(light.metadata.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(Theme::text_muted())
                                            .truncate()
                                            .child(light.archetype_label()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                render_power_switch(
                                    SharedString::from(format!("insp-toggle-{}", light.id)),
                                    is_on,
                                    preview,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.toggle_light(id_toggle.clone(), cx);
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .id("insp-close")
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(0xFFFFFF0B))
                                    .hover(|s| s.bg(rgba(0xFFFFFF16)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(Theme::text_secondary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.selected_light_id = None;
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            ),
                    ),
            )
            // Scrollable inspector controls
            .child(
                div()
                    .id("inspector-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(20.0))
                    // Brightness card
                    .when(supports_dimming, |el| {
                        el.child(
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
                                                .child("BRIGHTNESS"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(Theme::text_primary())
                                                .child(format!("{}%", bri.round() as u32)),
                                        ),
                                )
                                .child(render_slider(
                                    SharedString::from(format!("insp-bri-{}", light.id)),
                                    bri / 100.0,
                                    SliderTrack::BrightnessPill {
                                        accent: preview,
                                        enabled: is_on,
                                        height: 30.0,
                                    },
                                    move |ratio, commit, _window, cx| {
                                        let next = (ratio * 100.0).max(1.0);
                                        let lid = id_bri.clone();
                                        entity_bri.update(cx, |this, cx| {
                                            this.set_light_brightness(lid, next, commit, cx);
                                        });
                                    },
                                ))
                                .child(div().flex().gap(px(6.0)).children(
                                    [15.0f32, 40.0, 75.0, 100.0].into_iter().map(|pct| {
                                        let lid = light.id.clone();
                                        let near = is_on && (bri - pct).abs() < 4.0;
                                        div()
                                            .id(SharedString::from(format!("bri-step-{pct}")))
                                            .flex_1()
                                            .py(px(6.0))
                                            .rounded(px(8.0))
                                            .bg(if near {
                                                rgba(0xFFFFFF18)
                                            } else {
                                                rgba(0xFFFFFF08)
                                            })
                                            .hover(|s| s.bg(rgba(0xFFFFFF14)))
                                            .border_1()
                                            .border_color(if near {
                                                Theme::border_strong()
                                            } else {
                                                Theme::border_subtle()
                                            })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(if near {
                                                Theme::text_primary()
                                            } else {
                                                Theme::text_secondary()
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_light_brightness(
                                                    lid.clone(),
                                                    pct,
                                                    true,
                                                    cx,
                                                );
                                            }))
                                            .child(format!("{}%", pct as u32))
                                    }),
                                )),
                        )
                    })
                    // Mode Segmented Switcher (Color / Whites / Effects)
                    .when(
                        (supports_color as usize + supports_ct as usize + supports_effects as usize)
                            > 1,
                        |el| {
                            let mut tabs = Vec::new();
                            if supports_color {
                                tabs.push(("Color", InspectorTab::Color));
                            }
                            if supports_ct {
                                tabs.push(("Whites", InspectorTab::Whites));
                            }
                            if supports_effects {
                                tabs.push(("Effects", InspectorTab::Effects));
                            }
                            el.child(
                                div()
                                    .p(px(4.0))
                                    .rounded(px(11.0))
                                    .bg(rgba(0xFFFFFF08))
                                    .border_1()
                                    .border_color(Theme::border_subtle())
                                    .flex()
                                    .gap(px(4.0))
                                    .children(tabs.into_iter().map(|(label, tab)| {
                                        let is_cur = active_tab == tab;
                                        div()
                                            .id(SharedString::from(format!("insp-tab-{label}")))
                                            .flex_1()
                                            .py(px(7.0))
                                            .rounded(px(8.0))
                                            .cursor_pointer()
                                            .bg(if is_cur {
                                                rgba(0xFFFFFF18)
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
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
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.inspector_tab = tab;
                                                cx.notify();
                                            }))
                                            .child(label)
                                    })),
                            )
                        },
                    )
                    // TAB: COLOR
                    .when(active_tab == InspectorTab::Color && supports_color, |el| {
                        let lid_presets = light.id.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(16.0))
                                // Hue slider
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(Theme::text_secondary())
                                                        .child("Hue"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(Theme::text_muted())
                                                        .child(format!(
                                                            "{}° · {}",
                                                            hue.round() as u32,
                                                            preview.hex_string()
                                                        )),
                                                ),
                                        )
                                        .child(render_slider(
                                            SharedString::from(format!("insp-hue-{}", light.id)),
                                            hue / 360.0,
                                            SliderTrack::HueSpectrum,
                                            move |ratio, commit, _window, cx| {
                                                let next_hue = ratio * 360.0;
                                                let next_sat = if sat < 0.12 { 0.88 } else { sat };
                                                let lid = id_hue.clone();
                                                entity_hue.update(cx, |this, cx| {
                                                    this.set_light_hsv(
                                                        lid, next_hue, next_sat, commit, cx,
                                                    );
                                                });
                                            },
                                        )),
                                )
                                // Saturation slider
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(Theme::text_secondary())
                                                        .child("Saturation"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(Theme::text_muted())
                                                        .child(format!(
                                                            "{}%",
                                                            (sat * 100.0).round() as u32
                                                        )),
                                                ),
                                        )
                                        .child(render_slider(
                                            SharedString::from(format!("insp-sat-{}", light.id)),
                                            sat,
                                            SliderTrack::Saturation { hue_deg: hue },
                                            move |ratio, commit, _window, cx| {
                                                let lid = id_sat.clone();
                                                entity_sat.update(cx, |this, cx| {
                                                    this.set_light_hsv(lid, hue, ratio, commit, cx);
                                                });
                                            },
                                        )),
                                )
                                // Circular luminous swatch orbs
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(10.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(Theme::text_muted())
                                                .child("PRESET SWATCHES"),
                                        )
                                        .child(div().flex().flex_wrap().gap(px(12.0)).children(
                                            COLOR_PRESETS.iter().enumerate().map(|(idx, preset)| {
                                                let lid = lid_presets.clone();
                                                let c = preset.rgb;
                                                let current_rgb = hsv_to_rgb(hue, sat, 1.0);
                                                let is_match = (current_rgb.r as i16 - c.r as i16).abs() < 18
                                                    && (current_rgb.g as i16 - c.g as i16).abs() < 18
                                                    && (current_rgb.b as i16 - c.b as i16).abs() < 18;
                                                div()
                                                    .id(SharedString::from(format!("swatch-{idx}")))
                                                    .w(px(40.0))
                                                    .h(px(40.0))
                                                    .rounded_full()
                                                    .bg(linear_gradient(
                                                        135.0,
                                                        linear_color_stop(
                                                            Theme::rgb8_to_hsla(
                                                                Theme::lighten(c, 0.25),
                                                                1.0,
                                                            ),
                                                            0.0,
                                                        ),
                                                        linear_color_stop(
                                                            Theme::rgb8_to_hsla(c, 1.0),
                                                            1.0,
                                                        ),
                                                    ))
                                                    .border_2()
                                                    .border_color(if is_match {
                                                        rgb(0xFFFFFF)
                                                    } else {
                                                        rgba(0xFFFFFF22)
                                                    })
                                                    .hover(|s| s.border_color(rgb(0xFFFFFF)))
                                                    .shadow(vec![BoxShadow {
                                                        color: Theme::rgb8_to_hsla(
                                                            c,
                                                            if is_match { 0.55 } else { 0.22 },
                                                        ),
                                                        offset: point(px(0.0), px(2.0)),
                                                        blur_radius: px(12.0),
                                                        spread_radius: px(0.0),
                                                    }])
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_light_rgb(
                                                            lid.clone(),
                                                            c,
                                                            true,
                                                            cx,
                                                        );
                                                    }))
                                            }),
                                        )),
                                ),
                        )
                    })
                    // TAB: WHITES (Color Temperature)
                    .when(active_tab == InspectorTab::Whites && supports_ct, |el| {
                        let lid_temps = light.id.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(16.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(Theme::text_secondary())
                                                        .child("Color Temperature"),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(Theme::text_primary())
                                                        .child(format!(
                                                            "{}K",
                                                            mirek_to_kelvin(cur_mirek)
                                                        )),
                                                ),
                                        )
                                        .child(render_slider(
                                            SharedString::from(format!("insp-ct-{}", light.id)),
                                            ct_ratio,
                                            SliderTrack::ColorTemp {
                                                min_mirek,
                                                max_mirek,
                                            },
                                            move |ratio, commit, _window, cx| {
                                                let mirek = (max_mirek as f32
                                                    - ratio * (max_mirek - min_mirek) as f32)
                                                    .round() as u16;
                                                let lid = id_ct.clone();
                                                entity_ct.update(cx, |this, cx| {
                                                    this.set_light_mirek(lid, mirek, commit, cx);
                                                });
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .children(TEMP_PRESETS.iter().map(|preset| {
                                            let lid = lid_temps.clone();
                                            let m = preset.mirek.clamp(min_mirek, max_mirek);
                                            let swatch = mirek_to_rgb(m);
                                            let is_cur = light
                                                .color_temperature
                                                .is_some_and(|ct| ct.mirek_valid)
                                                && (cur_mirek as i32 - m as i32).abs() <= 14;
                                            div()
                                                .id(SharedString::from(format!(
                                                    "temp-{}",
                                                    preset.name
                                                )))
                                                .px(px(12.0))
                                                .py(px(10.0))
                                                .rounded(px(11.0))
                                                .bg(if is_cur {
                                                    Theme::rgb8_to_hsla(swatch, 0.16)
                                                } else {
                                                    rgba(0xFFFFFF08).into()
                                                })
                                                .hover(|s| s.bg(rgba(0xFFFFFF12)))
                                                .border_1()
                                                .border_color(if is_cur {
                                                    Theme::rgb8_to_hsla(swatch, 0.7)
                                                } else {
                                                    Theme::border_subtle()
                                                })
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_light_mirek(lid.clone(), m, true, cx);
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(10.0))
                                                        .child(
                                                            div()
                                                                .w(px(14.0))
                                                                .h(px(14.0))
                                                                .rounded_full()
                                                                .bg(rgb(swatch.to_hex()))
                                                                .shadow(vec![BoxShadow {
                                                                    color: Theme::rgb8_to_hsla(
                                                                        swatch, 0.45,
                                                                    ),
                                                                    offset: point(px(0.0), px(0.0)),
                                                                    blur_radius: px(8.0),
                                                                    spread_radius: px(0.0),
                                                                }]),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(
                                                                    gpui::FontWeight::MEDIUM,
                                                                )
                                                                .text_color(Theme::text_primary())
                                                                .child(preset.name),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(Theme::text_muted())
                                                        .child(format!("{}K", mirek_to_kelvin(m))),
                                                )
                                        })),
                                ),
                        )
                    })
                    // TAB: EFFECTS
                    .when(active_tab == InspectorTab::Effects && supports_effects, |el| {
                        let lid_eff = light.id.clone();
                        el.child(div().flex().flex_wrap().gap(px(8.0)).children(
                            effects.into_iter().map(|eff| {
                                let is_cur = active_effect == eff;
                                let lid = lid_eff.clone();
                                let eff_send = eff.clone();
                                let accent = effect_accent(&eff);
                                let label = if eff == "no_effect" {
                                    "None".to_string()
                                } else {
                                    capitalize_effect(&eff)
                                };

                                div()
                                    .id(SharedString::from(format!("eff-{eff}")))
                                    .w(px(148.0))
                                    .px(px(12.0))
                                    .py(px(10.0))
                                    .rounded(px(11.0))
                                    .cursor_pointer()
                                    .bg(if is_cur {
                                        Theme::rgb8_to_hsla(accent, 0.2)
                                    } else {
                                        rgba(0xFFFFFF08).into()
                                    })
                                    .hover(|s| s.bg(rgba(0xFFFFFF12)))
                                    .border_1()
                                    .border_color(if is_cur {
                                        Theme::rgb8_to_hsla(accent, 0.8)
                                    } else {
                                        Theme::border_subtle()
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_light_effect(lid.clone(), eff_send.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .w(px(10.0))
                                            .h(px(10.0))
                                            .rounded_full()
                                            .bg(rgb(accent.to_hex())),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(if is_cur {
                                                Theme::text_primary()
                                            } else {
                                                Theme::text_secondary()
                                            })
                                            .child(label),
                                    )
                            }),
                        ))
                    }),
            )
            // Subtle footer: Transition speed selector
            .child(
                div()
                    .px(px(20.0))
                    .py(px(14.0))
                    .border_t_1()
                    .border_color(Theme::border_subtle())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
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
                                    .child("FADE TRANSITION"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .child(format!("{}ms", self.transition_ms)),
                            ),
                    )
                    .child(
                        div()
                            .p(px(3.0))
                            .rounded(px(9.0))
                            .bg(rgba(0xFFFFFF08))
                            .border_1()
                            .border_color(Theme::border_subtle())
                            .flex()
                            .gap(px(3.0))
                            .children(transition_options.into_iter().map(|(label, ms)| {
                                let active = self.transition_ms == ms;
                                div()
                                    .id(SharedString::from(format!("trans-{ms}")))
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .bg(if active {
                                        rgba(0xFFFFFF18)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .hover(|s| s.bg(rgba(0xFFFFFF10)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(if active {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if active {
                                        Theme::text_primary()
                                    } else {
                                        Theme::text_muted()
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.transition_ms = ms;
                                        this.config.transition_ms = Some(ms);
                                        let _ = this.config.save();
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    ),
            )
    }
}
