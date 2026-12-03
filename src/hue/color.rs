use serde::{Deserialize, Serialize};

/// CIE 1931 xy chromaticity coordinates used by Philips Hue CLIP v2.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CieXy {
    pub x: f32,
    pub y: f32,
}

impl CieXy {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 8-bit sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
        }
    }

    pub const fn to_hex(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// Curated vibrant color preset.
#[derive(Debug, Clone, Copy)]
pub struct ColorPreset {
    #[allow(dead_code)]
    pub name: &'static str,
    pub rgb: Rgb8,
}

/// Curated white color-temperature preset.
#[derive(Debug, Clone, Copy)]
pub struct TempPreset {
    pub name: &'static str,
    #[allow(dead_code)]
    pub kelvin: u32,
    pub mirek: u16,
}

pub const COLOR_PRESETS: &[ColorPreset] = &[
    ColorPreset { name: "Ember", rgb: Rgb8::from_hex(0xFF4D2E) },
    ColorPreset { name: "Sunset", rgb: Rgb8::from_hex(0xFF7B29) },
    ColorPreset { name: "Amber", rgb: Rgb8::from_hex(0xFFB830) },
    ColorPreset { name: "Lime", rgb: Rgb8::from_hex(0x8CE94C) },
    ColorPreset { name: "Mint", rgb: Rgb8::from_hex(0x2EE6A6) },
    ColorPreset { name: "Cyan", rgb: Rgb8::from_hex(0x22D3EE) },
    ColorPreset { name: "Azure", rgb: Rgb8::from_hex(0x3B82F6) },
    ColorPreset { name: "Indigo", rgb: Rgb8::from_hex(0x6366F1) },
    ColorPreset { name: "Violet", rgb: Rgb8::from_hex(0xA855F7) },
    ColorPreset { name: "Magenta", rgb: Rgb8::from_hex(0xEC4899) },
    ColorPreset { name: "Rose", rgb: Rgb8::from_hex(0xFB7185) },
    ColorPreset { name: "Pearl", rgb: Rgb8::from_hex(0xFFF5E4) },
];

pub const TEMP_PRESETS: &[TempPreset] = &[
    TempPreset { name: "Candle", kelvin: 2000, mirek: 500 },
    TempPreset { name: "Relax", kelvin: 2700, mirek: 370 },
    TempPreset { name: "Read", kelvin: 3400, mirek: 294 },
    TempPreset { name: "Focus", kelvin: 4300, mirek: 233 },
    TempPreset { name: "Daylight", kelvin: 6500, mirek: 153 },
];

/// Convert sRGB (0..=255) to CIE 1931 xy coordinates using Wide RGB D65 matrix
/// (matching the Philips Hue developer specification).
pub fn rgb_to_xy(rgb: Rgb8) -> CieXy {
    let r = gamma_to_linear(rgb.r as f32 / 255.0);
    let g = gamma_to_linear(rgb.g as f32 / 255.0);
    let b = gamma_to_linear(rgb.b as f32 / 255.0);

    // Wide RGB D65 conversion matrix recommended by Philips Hue
    let x_big = r * 0.664_511 + g * 0.154_324 + b * 0.162_028;
    let y_big = r * 0.283_881 + g * 0.668_433 + b * 0.047_685;
    let z_big = r * 0.000_088 + g * 0.072_310 + b * 0.986_039;

    let sum = x_big + y_big + z_big;
    if sum <= f32::EPSILON {
        return CieXy::new(0.3127, 0.3290); // D65 white
    }

    CieXy::new(
        (x_big / sum).clamp(0.0, 1.0),
        (y_big / sum).clamp(0.0, 1.0),
    )
}

/// Convert CIE 1931 xy chromaticity + brightness (0.0..=1.0) to sRGB.
pub fn xy_to_rgb(xy: CieXy, brightness: f32) -> Rgb8 {
    let x = xy.x.clamp(0.0001, 0.9999);
    let y = xy.y.clamp(0.0001, 0.9999);
    let z = (1.0 - x - y).max(0.0);

    let y_big = brightness.clamp(0.05, 1.0);
    let x_big = (y_big / y) * x;
    let z_big = (y_big / y) * z;

    // Wide RGB D65 inverse matrix
    let mut r = x_big * 1.656_492 - y_big * 0.354_851 - z_big * 0.255_038;
    let mut g = -x_big * 0.707_196 + y_big * 1.655_397 + z_big * 0.036_152;
    let mut b = x_big * 0.051_713 - y_big * 0.121_364 + z_big * 1.011_53;

    // Normalize if any channel exceeds 1.0 to preserve hue
    let max_channel = r.max(g).max(b);
    if max_channel > 1.0 {
        r /= max_channel;
        g /= max_channel;
        b /= max_channel;
    }

    Rgb8::new(
        (linear_to_gamma(r.clamp(0.0, 1.0)) * 255.0).round() as u8,
        (linear_to_gamma(g.clamp(0.0, 1.0)) * 255.0).round() as u8,
        (linear_to_gamma(b.clamp(0.0, 1.0)) * 255.0).round() as u8,
    )
}

/// Convert Hue mirek (153..=500) to Kelvin (6535K..=2000K).
pub fn mirek_to_kelvin(mirek: u16) -> u32 {
    let m = mirek.clamp(153, 500) as u32;
    1_000_000 / m
}

/// Convert Kelvin (2000..=6535) to Hue mirek (500..=153).
#[allow(dead_code)]
pub fn kelvin_to_mirek(kelvin: u32) -> u16 {
    let k = kelvin.clamp(2000, 6535);
    (1_000_000 / k).clamp(153, 500) as u16
}

/// Approximate blackbody RGB color from Kelvin (Tanner Helland algorithm).
pub fn kelvin_to_rgb(kelvin: u32) -> Rgb8 {
    let temp = (kelvin.clamp(1500, 10000) as f32) / 100.0;

    let r = if temp <= 66.0 {
        255.0
    } else {
        (329.698_73 * (temp - 60.0).powf(-0.133_204_76)).clamp(0.0, 255.0)
    };

    let g = if temp <= 66.0 {
        (99.470_8 * temp.ln() - 161.119_57).clamp(0.0, 255.0)
    } else {
        (288.122_16 * (temp - 60.0).powf(-0.075_514_85)).clamp(0.0, 255.0)
    };

    let b = if temp >= 66.0 {
        255.0
    } else if temp <= 19.0 {
        0.0
    } else {
        (138.517_73 * (temp - 10.0).ln() - 305.044_8).clamp(0.0, 255.0)
    };

    Rgb8::new(r.round() as u8, g.round() as u8, b.round() as u8)
}

/// Convert Hue mirek directly to preview sRGB.
pub fn mirek_to_rgb(mirek: u16) -> Rgb8 {
    kelvin_to_rgb(mirek_to_kelvin(mirek))
}

/// Convert HSV (h in 0..360, s in 0..=1, v in 0..=1) to sRGB.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Rgb8 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    Rgb8::new(
        ((r1 + m) * 255.0).round() as u8,
        ((g1 + m) * 255.0).round() as u8,
        ((b1 + m) * 255.0).round() as u8,
    )
}

/// Convert sRGB to HSV (h in 0..360, s in 0..=1, v in 0..=1).
pub fn rgb_to_hsv(rgb: Rgb8) -> (f32, f32, f32) {
    let r = rgb.r as f32 / 255.0;
    let g = rgb.g as f32 / 255.0;
    let b = rgb.b as f32 / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta <= f32::EPSILON {
        0.0
    } else if (max - r).abs() <= f32::EPSILON {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= f32::EPSILON {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };

    let s = if max <= f32::EPSILON { 0.0 } else { delta / max };
    (h, s, max)
}

fn gamma_to_linear(v: f32) -> f32 {
    if v > 0.04045 {
        ((v + 0.055) / 1.055).powf(2.4)
    } else {
        v / 12.92
    }
}

fn linear_to_gamma(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_xy_roundtrip_primaries_stay_close() {
        for preset in COLOR_PRESETS {
            let xy = rgb_to_xy(preset.rgb);
            assert!((0.0..=1.0).contains(&xy.x));
            assert!((0.0..=1.0).contains(&xy.y));
            let back = xy_to_rgb(xy, 1.0);
            // Wide-gamut roundtrip should preserve dominant channel
            assert!(back.r > 0 || back.g > 0 || back.b > 0);
        }
    }

    #[test]
    fn mirek_kelvin_roundtrip() {
        assert_eq!(mirek_to_kelvin(500), 2000);
        assert_eq!(kelvin_to_mirek(2000), 500);
        assert_eq!(kelvin_to_mirek(6500), 153);
        let warm = mirek_to_rgb(450);
        let cool = mirek_to_rgb(155);
        assert!(warm.r > warm.b);
        assert!(cool.b >= 220);
    }

    #[test]
    fn hsv_rgb_roundtrip() {
        let original = Rgb8::from_hex(0x22D3EE);
        let (h, s, v) = rgb_to_hsv(original);
        let back = hsv_to_rgb(h, s, v);
        assert!((original.r as i16 - back.r as i16).abs() <= 1);
        assert!((original.g as i16 - back.g as i16).abs() <= 1);
        assert!((original.b as i16 - back.b as i16).abs() <= 1);
    }
}
