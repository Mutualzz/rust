use crate::utils::hsva::Hsva;

pub const MAX_RECENT_COLORS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorValueFormat {
    Hex,
    Rgb,
    Hsl,
}

impl ColorValueFormat {
    pub const ALL: [ColorValueFormat; 3] = [
        ColorValueFormat::Hex,
        ColorValueFormat::Rgb,
        ColorValueFormat::Hsl,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ColorValueFormat::Hex => "HEX",
            ColorValueFormat::Rgb => "RGB",
            ColorValueFormat::Hsl => "HSL",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ColorValueFormat::Hex => ColorValueFormat::Rgb,
            ColorValueFormat::Rgb => ColorValueFormat::Hsl,
            ColorValueFormat::Hsl => ColorValueFormat::Hex,
        }
    }

    pub fn channel_labels(self) -> [&'static str; 3] {
        match self {
            ColorValueFormat::Hsl => ["H", "S", "L"],
            _ => ["R", "G", "B"],
        }
    }

    pub fn channel_max(self, channel: usize) -> u32 {
        match (self, channel) {
            (ColorValueFormat::Hsl, 0) => 360,
            (ColorValueFormat::Hsl, _) => 100,
            _ => 255,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorFieldValues {
    pub hex: String,
    pub rgb: [u32; 3],
    pub hsl: [u32; 3],
}

impl ColorFieldValues {
    pub fn channels(&self, format: ColorValueFormat) -> [u32; 3] {
        match format {
            ColorValueFormat::Hsl => self.hsl,
            _ => self.rgb,
        }
    }
}

fn rgb_to_hsl(red: f32, green: f32, blue: f32) -> (f32, f32, f32) {
    let red = red / 255.0;
    let green = green / 255.0;
    let blue = blue / 255.0;
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let lightness = (max + min) / 2.0;
    let hue = if delta == 0.0 {
        0.0
    } else if max == red {
        60.0 * ((green - blue) / delta).rem_euclid(6.0)
    } else if max == green {
        60.0 * ((blue - red) / delta + 2.0)
    } else {
        60.0 * ((red - green) / delta + 4.0)
    };
    let saturation = if delta == 0.0 {
        0.0
    } else if lightness <= 0.5 {
        delta / (max + min)
    } else {
        delta / (2.0 - max - min)
    };
    (hue, saturation * 100.0, lightness * 100.0)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> (f32, f32, f32) {
    let saturation = saturation / 100.0;
    let lightness = lightness / 100.0;
    let amplitude = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f32| {
        let sector = (offset + hue / 30.0).rem_euclid(12.0);
        (lightness - amplitude * (sector - 3.0).min(9.0 - sector).clamp(-1.0, 1.0)) * 255.0
    };
    (channel(0.0), channel(8.0), channel(4.0))
}

pub fn hsva_to_field_values(hsva: Hsva) -> ColorFieldValues {
    let (red, green, blue, _alpha) = Hsva { alpha: 1.0, ..hsva }.to_rgba_channels();
    let (hue, saturation, lightness) = rgb_to_hsl(red, green, blue);
    let round = |value: f32| value.round().max(0.0) as u32;
    ColorFieldValues {
        hex: Hsva { alpha: 1.0, ..hsva }
            .to_hex()
            .trim_start_matches('#')
            .to_uppercase(),
        rgb: [round(red), round(green), round(blue)],
        hsl: [round(hue) % 360, round(saturation), round(lightness)],
    }
}

pub fn parse_hex_field(text: &str) -> Option<Hsva> {
    let digits = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if !matches!(digits.len(), 3 | 6) || !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    Hsva::from_hex(digits).map(|hsva| Hsva { alpha: 1.0, ..hsva })
}

pub fn channels_to_hsva(format: ColorValueFormat, channels: [u32; 3], previous_hue: f32) -> Hsva {
    let clamped: [f32; 3] =
        std::array::from_fn(|index| channels[index].min(format.channel_max(index)) as f32);
    let (red, green, blue) = match format {
        ColorValueFormat::Hsl => hsl_to_rgb(clamped[0] % 360.0, clamped[1], clamped[2]),
        _ => (clamped[0], clamped[1], clamped[2]),
    };
    let converted = Hsva::from_rgba_channels(red, green, blue, 1.0);
    let hue = match format {
        ColorValueFormat::Hsl => clamped[0] % 360.0,
        _ if converted.s == 0.0 || converted.v == 0.0 => previous_hue,
        _ => converted.h,
    };
    Hsva {
        h: hue,
        ..converted
    }
}

pub fn normalize_hex(value: &str) -> Option<String> {
    parse_hex_field(value).map(|hsva| hsva.to_hex().to_uppercase())
}

pub fn merge_recent_colors(current: &[String], added: &[String]) -> Vec<String> {
    let mut merged: Vec<String> = Vec::with_capacity(MAX_RECENT_COLORS);
    for color in added.iter().chain(current.iter()) {
        let Some(normalized) = normalize_hex(color) else {
            continue;
        };
        if !merged.contains(&normalized) {
            merged.push(normalized);
        }
        if merged.len() == MAX_RECENT_COLORS {
            break;
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_values_match_the_electron_picker() {
        let red = Hsva {
            h: 0.0,
            s: 100.0,
            v: 100.0,
            alpha: 1.0,
        };
        let values = hsva_to_field_values(red);
        assert_eq!(values.hex, "FF0000");
        assert_eq!(values.rgb, [255, 0, 0]);
        assert_eq!(values.hsl, [0, 100, 50]);
    }

    #[test]
    fn hex_fields_accept_short_and_long_forms() {
        assert!(parse_hex_field("#fff").is_some_and(|hsva| hsva.s == 0.0 && hsva.v == 100.0));
        assert!(parse_hex_field("00ff00").is_some_and(|hsva| hsva.h == 120.0));
        assert!(parse_hex_field("#12345").is_none());
        assert!(parse_hex_field("zzzzzz").is_none());
        assert!(parse_hex_field("#ff000080").is_none());
    }

    #[test]
    fn channels_clamp_and_gray_keeps_the_hue() {
        let clamped = channels_to_hsva(ColorValueFormat::Rgb, [300, 0, 0], 0.0);
        assert_eq!((clamped.h, clamped.s, clamped.v), (0.0, 100.0, 100.0));
        assert_eq!(
            channels_to_hsva(ColorValueFormat::Rgb, [128, 128, 128], 200.0).h,
            200.0
        );
        let blue = channels_to_hsva(ColorValueFormat::Hsl, [240, 100, 50], 0.0);
        assert_eq!(blue.to_hex(), "#0000ff");
        assert_eq!(blue.h, 240.0);
    }

    #[test]
    fn hsl_round_trips_through_the_fields() {
        for hex in ["#ed4245", "#3498db", "#57f287", "#808080"] {
            let hsva = Hsva::from_hex(hex).expect("hex");
            let values = hsva_to_field_values(hsva);
            let back = channels_to_hsva(ColorValueFormat::Hsl, values.hsl, hsva.h);
            let original = hsva_to_field_values(hsva).rgb;
            let restored = hsva_to_field_values(back).rgb;
            for channel in 0..3 {
                assert!(original[channel].abs_diff(restored[channel]) <= 3, "{hex}");
            }
        }
    }

    #[test]
    fn recent_colors_dedupe_and_cap() {
        let current = vec!["#00FF00".to_owned()];
        let merged = merge_recent_colors(&current, &["#ff0000".to_owned(), "#FF0000".to_owned()]);
        assert_eq!(merged, vec!["#FF0000", "#00FF00"]);
        let many: Vec<String> = (0..20).map(|index| format!("#0000{index:02x}")).collect();
        assert_eq!(merge_recent_colors(&merged, &many).len(), MAX_RECENT_COLORS);
    }
}
