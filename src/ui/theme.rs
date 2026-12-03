use gpui::{
    Background, BoxShadow, Hsla, Rgba, linear_color_stop, linear_gradient, point, px, rgb, rgba,
};

use crate::hue::color::Rgb8;

/// Neutral-obsidian glass palette engineered so real Hue colors glow effortlessly.
pub struct Theme;

impl Theme {
    // Core obsidian surfaces (neutral charcoal — never muddy blue)
    pub fn bg_app() -> Rgba {
        rgb(0x09090B)
    }

    pub fn bg_sidebar() -> Rgba {
        rgb(0x0D0D10)
    }

    pub fn bg_panel() -> Rgba {
        rgb(0x111115)
    }

    // Translucent specular hairlines
    pub fn border_subtle() -> Hsla {
        rgba(0xFFFFFF0F).into() // ~6% white
    }

    pub fn border_medium() -> Hsla {
        rgba(0xFFFFFF1A).into() // ~10% white
    }

    pub fn border_strong() -> Hsla {
        rgba(0xFFFFFF29).into() // ~16% white
    }

    // Typography hierarchy
    pub fn text_primary() -> Rgba {
        rgb(0xF5F5F7)
    }

    pub fn text_secondary() -> Rgba {
        rgb(0xA1A1AA)
    }

    pub fn text_muted() -> Rgba {
        rgb(0x63636E)
    }

    // Semantic accents
    pub fn accent() -> Rgba {
        rgb(0xF59E0B) // Warm studio amber-gold
    }

    pub fn accent_hover() -> Rgba {
        rgb(0xFBBF24)
    }

    pub fn accent_violet() -> Rgba {
        rgb(0x8B5CF6)
    }

    pub fn success() -> Rgba {
        rgb(0x34D399)
    }

    pub fn warning() -> Rgba {
        rgb(0xFBBF24)
    }

    pub fn danger() -> Rgba {
        rgb(0xF87171)
    }

    pub fn rgb8_to_hsla(c: Rgb8, alpha: f32) -> Hsla {
        let mut hsla: Hsla = rgb(c.to_hex()).into();
        hsla.a = alpha.clamp(0.0, 1.0);
        hsla
    }

    /// Subtle top-left-to-bottom-right luminous gradient wash for active light cards.
    pub fn card_background(c: Rgb8, active: bool, brightness_ratio: f32) -> Background {
        if active {
            let intensity = 0.08 + brightness_ratio.clamp(0.0, 1.0) * 0.13;
            linear_gradient(
                145.0,
                linear_color_stop(Self::rgb8_to_hsla(c, intensity), 0.0),
                linear_color_stop(rgba(0x15151AF5), 0.82),
            )
        } else {
            linear_gradient(
                180.0,
                linear_color_stop(rgba(0x16161BFF), 0.0),
                linear_color_stop(rgba(0x121216FF), 1.0),
            )
        }
    }

    /// Room / Zone atmospheric hero gradient from up to two active light colors.
    pub fn hero_background(primary: Rgb8, secondary: Rgb8, active: bool) -> Background {
        if active {
            linear_gradient(
                125.0,
                linear_color_stop(Self::rgb8_to_hsla(primary, 0.20), 0.0),
                linear_color_stop(Self::rgb8_to_hsla(secondary, 0.07), 1.0),
            )
        } else {
            linear_gradient(
                125.0,
                linear_color_stop(rgba(0x16161BFF), 0.0),
                linear_color_stop(rgba(0x111115FF), 1.0),
            )
        }
    }

    /// Gradient surface for a scene tile using its first two palette colors.
    pub fn scene_background(c1: Rgb8, c2: Rgb8, active: bool) -> Background {
        let (a1, a2) = if active { (0.34, 0.18) } else { (0.14, 0.07) };
        linear_gradient(
            135.0,
            linear_color_stop(Self::rgb8_to_hsla(c1, a1), 0.0),
            linear_color_stop(Self::rgb8_to_hsla(c2, a2), 1.0),
        )
    }

    pub fn card_border(c: Rgb8, active: bool, selected: bool) -> Hsla {
        if selected {
            Self::rgb8_to_hsla(c, 0.78)
        } else if active {
            Self::rgb8_to_hsla(c, 0.24)
        } else {
            Self::border_subtle()
        }
    }

    /// Soft ambient bloom + depth shadow under light cards.
    pub fn card_shadows(c: Rgb8, active: bool, selected: bool) -> Vec<BoxShadow> {
        let mut shadows = vec![BoxShadow {
            color: rgba(0x00000066).into(),
            offset: point(px(0.0), px(8.0)),
            blur_radius: px(20.0),
            spread_radius: px(-4.0),
        }];
        if active {
            shadows.push(BoxShadow {
                color: Self::rgb8_to_hsla(c, if selected { 0.26 } else { 0.14 }),
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(if selected { 28.0 } else { 20.0 }),
                spread_radius: px(-2.0),
            });
        }
        shadows
    }

    /// Luminous radial halo behind an active bulb orb.
    pub fn orb_shadows(c: Rgb8, active: bool) -> Vec<BoxShadow> {
        if active {
            vec![
                BoxShadow {
                    color: Self::rgb8_to_hsla(c, 0.55),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(16.0),
                    spread_radius: px(1.0),
                },
                BoxShadow {
                    color: Self::rgb8_to_hsla(c, 0.25),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(28.0),
                    spread_radius: px(2.0),
                },
            ]
        } else {
            vec![BoxShadow {
                color: rgba(0x00000055).into(),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
            }]
        }
    }

    /// Subtle drop shadow for elevated cards / modals.
    pub fn panel_shadow() -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: rgba(0x00000080).into(),
            offset: point(px(0.0), px(16.0)),
            blur_radius: px(40.0),
            spread_radius: px(-6.0),
        }]
    }

    /// Lift/lighten a color slightly for gradient highlights.
    pub fn lighten(c: Rgb8, amount: f32) -> Rgb8 {
        let a = amount.clamp(0.0, 1.0);
        Rgb8::new(
            (c.r as f32 + (255.0 - c.r as f32) * a).round() as u8,
            (c.g as f32 + (255.0 - c.g as f32) * a).round() as u8,
            (c.b as f32 + (255.0 - c.b as f32) * a).round() as u8,
        )
    }

    /// Darken a color slightly for gradient depth.
    pub fn darken(c: Rgb8, amount: f32) -> Rgb8 {
        let f = 1.0 - amount.clamp(0.0, 1.0);
        Rgb8::new(
            (c.r as f32 * f).round() as u8,
            (c.g as f32 * f).round() as u8,
            (c.b as f32 * f).round() as u8,
        )
    }
}
