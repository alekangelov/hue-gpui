use gpui::{
    BoxShadow, Div, ElementId, Stateful, div, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgb, rgba,
};

use crate::hue::color::Rgb8;
use crate::ui::theme::Theme;

/// Refined macOS/iOS-style pill power switch with glowing active track and elevated thumb.
pub fn render_power_switch(
    id: impl Into<ElementId>,
    on: bool,
    accent: Rgb8,
) -> Stateful<Div> {
    let track_bg = if on {
        linear_gradient(
            90.0,
            linear_color_stop(Theme::rgb8_to_hsla(Theme::darken(accent, 0.12), 0.95), 0.0),
            linear_color_stop(Theme::rgb8_to_hsla(Theme::lighten(accent, 0.08), 1.0), 1.0),
        )
    } else {
        linear_gradient(
            180.0,
            linear_color_stop(rgba(0xFFFFFF12), 0.0),
            linear_color_stop(rgba(0xFFFFFF0A), 1.0),
        )
    };

    div()
        .id(id)
        .w(px(44.0))
        .h(px(26.0))
        .p(px(3.0))
        .rounded_full()
        .cursor_pointer()
        .bg(track_bg)
        .border_1()
        .border_color(if on {
            Theme::rgb8_to_hsla(Theme::lighten(accent, 0.2), 0.7)
        } else {
            Theme::border_medium()
        })
        .when(on, |el| {
            el.shadow(vec![BoxShadow {
                color: Theme::rgb8_to_hsla(accent, 0.35),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(10.0),
                spread_radius: px(0.0),
            }])
        })
        .flex()
        .items_center()
        .when(on, |el| el.justify_end())
        .when(!on, |el| el.justify_start())
        .child(
            div()
                .w(px(18.0))
                .h(px(18.0))
                .rounded_full()
                .bg(if on { rgb(0xFFFFFF) } else { rgb(0xC4C4CC) })
                .shadow(vec![BoxShadow {
                    color: rgba(0x00000055).into(),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(3.0),
                    spread_radius: px(0.0),
                }]),
        )
}

/// Compact pill switch for sidebar rooms and zones.
pub fn render_mini_toggle(
    id: impl Into<ElementId>,
    on: bool,
    accent: Rgb8,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(32.0))
        .h(px(18.0))
        .p(px(2.0))
        .rounded_full()
        .cursor_pointer()
        .bg(if on {
            Theme::rgb8_to_hsla(accent, 0.92)
        } else {
            rgba(0xFFFFFF12).into()
        })
        .border_1()
        .border_color(if on {
            Theme::rgb8_to_hsla(Theme::lighten(accent, 0.2), 0.65)
        } else {
            Theme::border_subtle()
        })
        .flex()
        .items_center()
        .when(on, |el| el.justify_end())
        .when(!on, |el| el.justify_start())
        .child(
            div()
                .w(px(12.0))
                .h(px(12.0))
                .rounded_full()
                .bg(if on { rgb(0xFFFFFF) } else { rgb(0x8E8E98) }),
        )
}

/// Luminous glowing bulb orb with radial halo shadow when active.
pub fn render_light_orb(color: Rgb8, on: bool, size_px: f32) -> Div {
    let inner_bg = if on {
        linear_gradient(
            135.0,
            linear_color_stop(Theme::rgb8_to_hsla(Theme::lighten(color, 0.38), 1.0), 0.0),
            linear_color_stop(Theme::rgb8_to_hsla(color, 1.0), 1.0),
        )
    } else {
        linear_gradient(
            135.0,
            linear_color_stop(rgba(0x2A2A32FF), 0.0),
            linear_color_stop(rgba(0x1C1C22FF), 1.0),
        )
    };

    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .rounded_full()
        .bg(inner_bg)
        .border_1()
        .border_color(if on {
            rgba(0xFFFFFF55).into()
        } else {
            Theme::border_medium()
        })
        .shadow(Theme::orb_shadows(color, on))
}

/// Distinct visual accent color for each Hue Dynamic Effect.
pub fn effect_accent(effect: &str) -> Rgb8 {
    match effect {
        "candle" => Rgb8::from_hex(0xFFB347),
        "fire" => Rgb8::from_hex(0xFF5A36),
        "prism" => Rgb8::from_hex(0xA855F7),
        "sparkle" => Rgb8::from_hex(0x38BDF8),
        "opal" => Rgb8::from_hex(0x5EEAD4),
        "glisten" => Rgb8::from_hex(0xFDE047),
        "underwater" => Rgb8::from_hex(0x2563EB),
        "cosmos" => Rgb8::from_hex(0x818CF8),
        "sunbeam" => Rgb8::from_hex(0xFBBF24),
        "enchant" => Rgb8::from_hex(0xF472B6),
        _ => Rgb8::from_hex(0x94A3B8),
    }
}

pub fn capitalize_effect(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().replace('_', " "),
    }
}
