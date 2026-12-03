use gpui::{
    Context, Div, MouseButton, SharedString, Stateful, div, prelude::*, px, rgb, rgba,
};

use crate::hue::color::{Rgb8, mirek_to_kelvin};
use crate::hue::types::{Light, Scene};
use crate::ui::app::{HueApp, NavSection};
use crate::ui::components::{capitalize_effect, render_light_orb, render_power_switch};
use crate::ui::slider::{SliderTrack, render_slider};
use crate::ui::theme::Theme;

impl HueApp {
    pub(crate) fn render_stage(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, subtitle_kind, active_group_id, lights, scenes): (
            String,
            &'static str,
            Option<String>,
            Vec<Light>,
            Vec<Scene>,
        ) = match &self.nav {
            NavSection::AllLights => (
                "All Lights".to_string(),
                "Whole Home",
                None,
                self.state.lights.clone(),
                self.state.scenes.clone(),
            ),
            NavSection::Room(id) => {
                if let Some(room) = self.state.room_by_id(id) {
                    (
                        room.metadata.name.clone(),
                        "Room",
                        Some(room.id.clone()),
                        self.state
                            .lights_for_group(room)
                            .into_iter()
                            .cloned()
                            .collect(),
                        self.state
                            .scenes_for_group(&room.id)
                            .into_iter()
                            .cloned()
                            .collect(),
                    )
                } else {
                    ("Room".to_string(), "Room", None, Vec::new(), Vec::new())
                }
            }
            NavSection::Zone(id) => {
                if let Some(zone) = self.state.zone_by_id(id) {
                    (
                        zone.metadata.name.clone(),
                        "Zone",
                        Some(zone.id.clone()),
                        self.state
                            .lights_for_group(zone)
                            .into_iter()
                            .cloned()
                            .collect(),
                        self.state
                            .scenes_for_group(&zone.id)
                            .into_iter()
                            .cloned()
                            .collect(),
                    )
                } else {
                    ("Zone".to_string(), "Zone", None, Vec::new(), Vec::new())
                }
            }
            NavSection::Connect => unreachable!(),
        };

        let on_count = lights.iter().filter(|l| l.on.on).count();
        let total_count = lights.len();
        let any_on = on_count > 0;
        let avg_brightness = if on_count > 0 {
            lights
                .iter()
                .filter(|l| l.on.on)
                .map(|l| l.brightness())
                .sum::<f32>()
                / on_count as f32
        } else {
            // Show stored average brightness while dimmed/off so the bar reflects where lights will wake up
            let dimmable: Vec<f32> = lights
                .iter()
                .filter(|l| l.supports_dimming())
                .map(|l| l.brightness())
                .collect();
            if dimmable.is_empty() {
                0.0
            } else {
                dimmable.iter().sum::<f32>() / dimmable.len() as f32
            }
        };

        let active_colors: Vec<Rgb8> = lights
            .iter()
            .filter(|l| l.on.on)
            .map(|l| l.preview_rgb())
            .collect();
        let hero_primary = active_colors
            .first()
            .copied()
            .unwrap_or(Rgb8::from_hex(0xF59E0B));
        let hero_secondary = active_colors
            .get(1)
            .copied()
            .unwrap_or(Theme::darken(hero_primary, 0.3));

        let entity = cx.entity().clone();

        div()
            .id("main-stage-scroll")
            .flex_1()
            .h_full()
            .min_w_0()
            .overflow_y_scroll()
            .pt(px(34.0))
            .px(px(28.0))
            .pb(px(32.0))
            .flex()
            .flex_col()
            .gap(px(26.0))
            // Atmospheric Hero Header Card
            .child(
                div()
                    .w_full()
                    .p(px(22.0))
                    .rounded(px(18.0))
                    .bg(Theme::hero_background(hero_primary, hero_secondary, any_on))
                    .border_1()
                    .border_color(if any_on {
                        Theme::rgb8_to_hsla(hero_primary, 0.25)
                    } else {
                        Theme::border_subtle()
                    })
                    .shadow(Theme::card_shadows(hero_primary, any_on, false))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .text_2xl()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(Theme::text_primary())
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .px(px(9.0))
                                                    .py(px(3.0))
                                                    .rounded(px(999.0))
                                                    .bg(rgba(0xFFFFFF0D))
                                                    .border_1()
                                                    .border_color(Theme::border_subtle())
                                                    .text_xs()
                                                    .text_color(Theme::text_secondary())
                                                    .child(subtitle_kind),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(Theme::text_secondary())
                                            .child(if any_on {
                                                format!(
                                                    "{on_count} of {total_count} lights on · {}% brightness",
                                                    avg_brightness.round() as u32
                                                )
                                            } else {
                                                format!("All {total_count} lights off")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .when_some(active_group_id.clone(), |el, gid| {
                                        el.child(
                                            render_power_switch(
                                                SharedString::from(format!("hdr-toggle-{gid}")),
                                                any_on,
                                                hero_primary,
                                            )
                                            .on_click(cx.listener(
                                                move |this, _, _, cx| {
                                                    this.toggle_group(gid.clone(), !any_on, cx);
                                                },
                                            )),
                                        )
                                    })
                                    .when(active_group_id.is_none(), |el| {
                                        el.child(
                                            render_power_switch(
                                                "hdr-toggle-all",
                                                any_on,
                                                hero_primary,
                                            )
                                            .on_click(cx.listener(
                                                move |this, _, _, cx| {
                                                    this.set_all_lights_power(!any_on, cx);
                                                },
                                            )),
                                        )
                                    }),
                            ),
                    )
                    // Integrated full-width luminous room dimmer
                    .when_some(active_group_id, |el, gid| {
                        let entity_for_slider = entity.clone();
                        let gid_slider = gid.clone();
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(div().flex_1().child(render_slider(
                                    SharedString::from(format!("group-bri-{gid}")),
                                    avg_brightness / 100.0,
                                    SliderTrack::BrightnessPill {
                                        accent: hero_primary,
                                        enabled: any_on,
                                        height: 32.0,
                                    },
                                    move |ratio, commit, _window, cx| {
                                        let bri = (ratio * 100.0).max(1.0);
                                        let gid_inner = gid_slider.clone();
                                        entity_for_slider.update(cx, |this, cx| {
                                            this.set_group_brightness(gid_inner, bri, commit, cx);
                                        });
                                    },
                                )))
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .text_right()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(if any_on {
                                            Theme::text_primary()
                                        } else {
                                            Theme::text_muted()
                                        })
                                        .child(format!("{}%", avg_brightness.round() as u32)),
                                ),
                        )
                    }),
            )
            // Scenes gallery
            .when(!scenes.is_empty(), |el| {
                el.child(
                    div()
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
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(Theme::text_muted())
                                        .child("SCENES"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(Theme::text_muted())
                                        .child("Click to activate · ▶ for dynamic"),
                                ),
                        )
                        .child(div().flex().flex_wrap().gap(px(10.0)).children(
                            scenes.into_iter().map(|scene| self.render_scene_tile(scene, cx)),
                        )),
                )
            })
            // Lights Grid
            .child(
                div()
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
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(Theme::text_muted())
                                    .child("LIGHTS"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(Theme::text_muted())
                                    .child("Select any light for color, whites & effects"),
                            ),
                    )
                    .when(lights.is_empty(), |el| {
                        el.child(
                            div()
                                .p(px(28.0))
                                .rounded(px(14.0))
                                .bg(Theme::bg_panel())
                                .border_1()
                                .border_color(Theme::border_subtle())
                                .text_sm()
                                .text_color(Theme::text_muted())
                                .child("No lights found in this view."),
                        )
                    })
                    .when(!lights.is_empty(), |el| {
                        el.child(div().flex().flex_wrap().gap(px(14.0)).children(
                            lights.into_iter().map(|light| self.render_light_card(light, cx)),
                        ))
                    }),
            )
    }

    fn render_scene_tile(&self, scene: Scene, cx: &mut Context<Self>) -> Stateful<Div> {
        let is_active = scene.is_active();
        let is_dynamic = scene.is_dynamic_active();
        let swatches = scene.swatch_colors();
        let c1 = swatches
            .first()
            .copied()
            .unwrap_or(Rgb8::from_hex(0xF59E0B));
        let c2 = swatches.get(1).copied().unwrap_or(Theme::darken(c1, 0.25));

        let scene_id = scene.id.clone();
        let scene_id_dyn = scene.id.clone();

        div()
            .id(SharedString::from(format!("scene-{}", scene.id)))
            .min_w(px(164.0))
            .px(px(14.0))
            .py(px(11.0))
            .rounded(px(14.0))
            .cursor_pointer()
            .bg(Theme::scene_background(c1, c2, is_active))
            .hover(|s| s.border_color(Theme::rgb8_to_hsla(c1, 0.72)))
            .border_1()
            .border_color(if is_active {
                Theme::rgb8_to_hsla(c1, 0.85)
            } else {
                Theme::border_subtle()
            })
            .when(is_active, |el| el.shadow(Theme::card_shadows(c1, true, false)))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.recall_scene(scene_id.clone(), false, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .children(swatches.into_iter().map(|c| {
                                div()
                                    .w(px(9.0))
                                    .h(px(9.0))
                                    .rounded_full()
                                    .bg(rgb(c.to_hex()))
                                    .border_1()
                                    .border_color(rgba(0xFFFFFF44))
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(Theme::text_primary())
                            .child(scene.metadata.name),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("scene-dyn-{}", scene.id)))
                    .w(px(28.0))
                    .h(px(28.0))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(if is_dynamic {
                        Theme::rgb8_to_hsla(c1, 0.9)
                    } else {
                        rgba(0x00000044).into()
                    })
                    .hover(|s| s.bg(Theme::rgb8_to_hsla(c1, 0.75)))
                    .border_1()
                    .border_color(rgba(0xFFFFFF22))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(0xFFFFFF))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.recall_scene(scene_id_dyn.clone(), true, cx);
                        }),
                    )
                    .child("▶"),
            )
    }

    fn render_light_card(&self, light: Light, cx: &mut Context<Self>) -> Stateful<Div> {
        let is_on = light.on.on;
        let bri = light.brightness();
        let preview = light.preview_rgb();
        let is_selected = self.selected_light_id.as_deref() == Some(light.id.as_str());
        let effect = light.active_effect().to_string();
        let supports_dimming = light.supports_dimming();

        let mode_label = if effect != "no_effect" {
            capitalize_effect(&effect)
        } else if let Some(ct) = light.color_temperature
            && ct.mirek_valid
            && let Some(m) = ct.mirek
        {
            format!("{}K", mirek_to_kelvin(m))
        } else if light.supports_color() {
            preview.hex_string()
        } else if supports_dimming {
            "Dimmable".to_string()
        } else {
            "Switch".to_string()
        };

        let id_select = light.id.clone();
        let id_toggle = light.id.clone();
        let id_slider = light.id.clone();
        let entity = cx.entity().clone();

        div()
            .id(SharedString::from(format!("light-card-{}", light.id)))
            .w(px(276.0))
            .p(px(16.0))
            .rounded(px(16.0))
            .cursor_pointer()
            .bg(Theme::card_background(preview, is_on, bri / 100.0))
            .border_1()
            .border_color(Theme::card_border(preview, is_on, is_selected))
            .shadow(Theme::card_shadows(preview, is_on, is_selected))
            .hover(|s| {
                s.border_color(if is_selected {
                    Theme::rgb8_to_hsla(preview, 0.95)
                } else if is_on {
                    Theme::rgb8_to_hsla(preview, 0.45)
                } else {
                    Theme::border_strong()
                })
            })
            .flex()
            .flex_col()
            .gap(px(15.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_light(id_select.clone(), cx);
            }))
            // Card top row: glowing orb + name/subtitle + power switch
            .child(
                div()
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
                            .child(render_light_orb(preview, is_on, 34.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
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
                                            .child(format!(
                                                "{} · {}",
                                                light.archetype_label(),
                                                mode_label
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        render_power_switch(
                            SharedString::from(format!("light-toggle-{}", light.id)),
                            is_on,
                            preview,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_light(id_toggle.clone(), cx);
                            }),
                        )
                        .on_mouse_up(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        }),
                    ),
            )
            // Bottom control row: tactile luminous pill dimmer (or simple status for non-dimmable plugs)
            .when(supports_dimming, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().flex_1().child(render_slider(
                            SharedString::from(format!("light-bri-{}", light.id)),
                            bri / 100.0,
                            SliderTrack::BrightnessPill {
                                accent: preview,
                                enabled: is_on,
                                height: 26.0,
                            },
                            move |ratio, commit, _window, cx| {
                                let next_bri = (ratio * 100.0).max(1.0);
                                let lid = id_slider.clone();
                                entity.update(cx, |this, cx| {
                                    this.set_light_brightness(lid, next_bri, commit, cx);
                                });
                            },
                        )))
                        .child(
                            div()
                                .w(px(36.0))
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
            .when(!supports_dimming, |el| {
                el.child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(rgba(0xFFFFFF08))
                        .text_xs()
                        .text_color(if is_on {
                            Theme::text_primary()
                        } else {
                            Theme::text_muted()
                        })
                        .child(if is_on { "Power On" } else { "Power Off" }),
                )
            })
    }
}
