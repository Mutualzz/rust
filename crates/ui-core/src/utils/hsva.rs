use gpui::{Hsla, Rgba};

const SV_MAX: f32 = 100.0;
const RGB_MAX: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsva {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub alpha: f32,
}

impl Hsva {
    pub fn to_rgba_channels(self) -> (f32, f32, f32, f32) {
        let hue = self.h / 60.0;
        let saturation = self.s / SV_MAX;
        let value = self.v / SV_MAX;
        let sector = (hue.floor() as i64).rem_euclid(6);
        let fraction = hue - hue.floor();
        let low = RGB_MAX * value * (1.0 - saturation);
        let falling = RGB_MAX * value * (1.0 - saturation * fraction);
        let rising = RGB_MAX * value * (1.0 - saturation * (1.0 - fraction));
        let high = value * RGB_MAX;
        let (red, green, blue) = match sector {
            0 => (high, rising, low),
            1 => (falling, high, low),
            2 => (low, high, rising),
            3 => (low, falling, high),
            4 => (rising, low, high),
            _ => (high, low, falling),
        };
        (red, green, blue, self.alpha)
    }

    pub fn to_hsla(self) -> Hsla {
        let (red, green, blue, alpha) = self.to_rgba_channels();
        Hsla::from(Rgba {
            r: red / RGB_MAX,
            g: green / RGB_MAX,
            b: blue / RGB_MAX,
            a: alpha,
        })
    }

    pub fn to_hex(self) -> String {
        let (red, green, blue, _) = self.to_rgba_channels();
        format!(
            "#{:02x}{:02x}{:02x}",
            red.round().clamp(0.0, 255.0) as u8,
            green.round().clamp(0.0, 255.0) as u8,
            blue.round().clamp(0.0, 255.0) as u8
        )
    }

    pub fn from_rgba_channels(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        let max = red.max(green).max(blue);
        let delta = max - red.min(green).min(blue);
        let hue_sector = if delta == 0.0 {
            0.0
        } else if max == red {
            (green - blue) / delta
        } else if max == green {
            2.0 + (blue - red) / delta
        } else {
            4.0 + (red - green) / delta
        };
        Self {
            h: 60.0
                * if hue_sector < 0.0 {
                    hue_sector + 6.0
                } else {
                    hue_sector
                },
            s: if max == 0.0 {
                0.0
            } else {
                delta / max * SV_MAX
            },
            v: max / RGB_MAX * SV_MAX,
            alpha,
        }
    }

    pub fn from_hsla(color: Hsla) -> Self {
        let rgba = color.to_rgb();
        Self::from_rgba_channels(rgba.r * RGB_MAX, rgba.g * RGB_MAX, rgba.b * RGB_MAX, rgba.a)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let digits = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        let expanded: String = match digits.len() {
            3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
            6 | 8 => digits.to_owned(),
            _ => return None,
        };
        let channel = |index: usize| u8::from_str_radix(expanded.get(index..index + 2)?, 16).ok();
        let red = channel(0)?;
        let green = channel(2)?;
        let blue = channel(4)?;
        let alpha = if expanded.len() == 8 {
            f32::from(channel(6)?) / RGB_MAX
        } else {
            1.0
        };
        Some(Self::from_rgba_channels(
            f32::from(red),
            f32::from(green),
            f32::from(blue),
            alpha,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_through_hsva() {
        for hex in ["#ed4245", "#000000", "#ffffff", "#3498db", "#57f287"] {
            assert_eq!(Hsva::from_hex(hex).unwrap().to_hex(), hex);
        }
    }

    #[test]
    fn pure_red_has_full_saturation_and_value() {
        let red = Hsva::from_hex("#f00").unwrap();
        assert_eq!((red.h, red.s, red.v), (0.0, 100.0, 100.0));
        assert!(Hsva::from_hex("#12").is_none());
    }
}
