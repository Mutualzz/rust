use mutualzz_protocol::{ApiTheme, ApiThemeColors, ApiThemeCommonColors, ApiThemeTypographyColors};

const LAB_KN: f64 = 18.0;
const LAB_XN: f64 = 0.95047;
const LAB_YN: f64 = 1.0;
const LAB_ZN: f64 = 1.08883;
const LAB_KE: f64 = 216.0 / 24389.0;
const LAB_KKE: f64 = 8.0;
const LAB_KK: f64 = 24389.0 / 27.0;
const LAB_AS: f64 = 0.9414285350000001;
const LAB_BS: f64 = 1.040417467;
const LAB_CS: f64 = 1.089532651;

const RGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.4124564390896922, 0.21267285140562253, 0.0193338955823293],
    [0.357576077643909, 0.715152155287818, 0.11919202588130297],
    [0.18043748326639894, 0.07217499330655958, 0.9503040785363679],
];
const XYZ_TO_RGB: [[f64; 3]; 3] = [
    [
        3.2404541621141045,
        -0.9692660305051868,
        0.055643430959114726,
    ],
    [-1.5371385127977166, 1.8760108454466942, -0.2040259135167538],
    [-0.498531409556016, 0.041556017530349834, 1.0572251882231791],
];
const ADAPT_MA: [[f64; 3]; 3] = [
    [0.8951, -0.7502, 0.0389],
    [0.2664, 1.7135, -0.0685],
    [-0.1614, 0.0367, 1.0296],
];
const ADAPT_MA_INVERSE: [[f64; 3]; 3] = [
    [
        0.9869929054667123,
        0.43230526972339456,
        -0.008528664575177328,
    ],
    [
        -0.14705425642099013,
        0.5183602715367776,
        0.04004282165408487,
    ],
    [0.15996265166373125, 0.0492912282128556, 0.9684866957875502],
];

const DARK_SEMANTIC: SemanticBases = SemanticBases {
    danger: "#B63B44",
    info: "#4EDFD3",
    success: "#2F7A54",
    warning: "#A0652A",
};
const LIGHT_SEMANTIC: SemanticBases = SemanticBases {
    danger: "#B21F3D",
    info: "#3FB8AD",
    success: "#2F7A54",
    warning: "#B15A14",
};
const CONTRAST_STEP: f64 = 0.03;
const CONTRAST_MAX_STEPS: u32 = 40;
const TEXT_CONTRAST_MAX_STEPS: u32 = 100;
const MUTED_TEXT_MIX: f64 = 0.35;
const SEMANTIC_MIX: f64 = 0.4;
const SEMANTIC_LIGHTNESS: f64 = 0.6;
const DARK_SURFACE_LIGHTEN: f64 = 10.0;
const LIGHT_SURFACE_LIGHTEN: f64 = 50.0;
const DARK_NEUTRAL_LIGHTNESS: f64 = 0.85;
const LIGHT_NEUTRAL_LIGHTNESS: f64 = 0.25;
const FALLBACK_GRADIENT_COLOR: &str = "#808080";

struct SemanticBases {
    danger: &'static str,
    info: &'static str,
    success: &'static str,
    warning: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Chroma {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

impl Chroma {
    fn clipped(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: red.clamp(0.0, 255.0),
            green: green.clamp(0.0, 255.0),
            blue: blue.clamp(0.0, 255.0),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }

    fn parse(value: &str) -> Option<Self> {
        let (red, green, blue, alpha) = parse_rgba(value)?;
        Some(Self::clipped(red, green, blue, alpha))
    }

    fn lab(self) -> [f64; 3] {
        let linear = [
            srgb_to_linear(self.red / 255.0),
            srgb_to_linear(self.green / 255.0),
            srgb_to_linear(self.blue / 255.0),
        ];
        let xyz = multiply(linear, RGB_TO_XYZ);
        let destination = multiply([LAB_XN, LAB_YN, LAB_ZN], ADAPT_MA);
        let cone = multiply(xyz, ADAPT_MA);
        let adapted = [
            cone[0] * destination[0] / LAB_AS,
            cone[1] * destination[1] / LAB_BS,
            cone[2] * destination[2] / LAB_CS,
        ];
        let [x, y, z] = multiply(adapted, ADAPT_MA_INVERSE);
        let pivot = |value: f64| {
            if value > LAB_KE {
                value.powf(1.0 / 3.0)
            } else {
                (LAB_KK * value + 16.0) / 116.0
            }
        };
        let fx = pivot(x / LAB_XN);
        let fy = pivot(y / LAB_YN);
        let fz = pivot(z / LAB_ZN);
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    fn from_lab(lab: [f64; 3], alpha: f64) -> Self {
        let [lightness, a, b] = lab;
        let fy = (lightness + 16.0) / 116.0;
        let fx = 0.002 * a + fy;
        let fz = fy - 0.005 * b;
        let fx3 = fx * fx * fx;
        let fz3 = fz * fz * fz;
        let xr = if fx3 > LAB_KE {
            fx3
        } else {
            (116.0 * fx - 16.0) / LAB_KK
        };
        let yr = if lightness > LAB_KKE {
            ((lightness + 16.0) / 116.0).powf(3.0)
        } else {
            lightness / LAB_KK
        };
        let zr = if fz3 > LAB_KE {
            fz3
        } else {
            (116.0 * fz - 16.0) / LAB_KK
        };
        let xyz = [xr * LAB_XN, yr * LAB_YN, zr * LAB_ZN];
        let source = multiply([LAB_XN, LAB_YN, LAB_ZN], ADAPT_MA);
        let destination = multiply([LAB_XN, LAB_YN, LAB_ZN], ADAPT_MA);
        let cone = multiply(xyz, ADAPT_MA);
        let adapted = [
            cone[0] * destination[0] / source[0],
            cone[1] * destination[1] / source[1],
            cone[2] * destination[2] / source[2],
        ];
        let white_adapted = multiply(adapted, ADAPT_MA_INVERSE);
        let linear = multiply(white_adapted, XYZ_TO_RGB);
        Self::clipped(
            linear_to_srgb(linear[0]) * 255.0,
            linear_to_srgb(linear[1]) * 255.0,
            linear_to_srgb(linear[2]) * 255.0,
            alpha,
        )
    }

    fn lch(self) -> [f64; 3] {
        let [lightness, a, b] = self.lab();
        let chroma = (a * a + b * b).sqrt();
        let mut hue = (b.atan2(a).to_degrees() + 360.0) % 360.0;
        if (chroma * 10000.0).round() == 0.0 {
            hue = f64::NAN;
        }
        [lightness, chroma, hue]
    }

    fn from_lch(lch: [f64; 3], alpha: f64) -> Self {
        let [lightness, chroma, hue] = lch;
        let hue = if hue.is_nan() { 0.0 } else { hue.to_radians() };
        Self::from_lab([lightness, hue.cos() * chroma, hue.sin() * chroma], alpha)
    }

    fn hsl(self) -> [f64; 3] {
        let red = self.red / 255.0;
        let green = self.green / 255.0;
        let blue = self.blue / 255.0;
        let min = red.min(green).min(blue);
        let max = red.max(green).max(blue);
        let lightness = (max + min) / 2.0;
        if max == min {
            return [f64::NAN, 0.0, lightness];
        }
        let saturation = if lightness < 0.5 {
            (max - min) / (max + min)
        } else {
            (max - min) / (2.0 - max - min)
        };
        let mut hue = if red == max {
            (green - blue) / (max - min)
        } else if green == max {
            2.0 + (blue - red) / (max - min)
        } else {
            4.0 + (red - green) / (max - min)
        };
        hue *= 60.0;
        if hue < 0.0 {
            hue += 360.0;
        }
        [hue, saturation, lightness]
    }

    fn from_hsl(hsl: [f64; 3], alpha: f64) -> Self {
        let [hue, saturation, lightness] = hsl;
        if saturation == 0.0 {
            let channel = lightness * 255.0;
            return Self::clipped(channel, channel, channel, alpha);
        }
        let t2 = if lightness < 0.5 {
            lightness * (1.0 + saturation)
        } else {
            lightness + saturation - lightness * saturation
        };
        let t1 = 2.0 * lightness - t2;
        let normalized_hue = hue / 360.0;
        let mut channels = [
            normalized_hue + 1.0 / 3.0,
            normalized_hue,
            normalized_hue - 1.0 / 3.0,
        ];
        for channel in &mut channels {
            if *channel < 0.0 {
                *channel += 1.0;
            }
            if *channel > 1.0 {
                *channel -= 1.0;
            }
            *channel = if 6.0 * *channel < 1.0 {
                t1 + (t2 - t1) * 6.0 * *channel
            } else if 2.0 * *channel < 1.0 {
                t2
            } else if 3.0 * *channel < 2.0 {
                t1 + (t2 - t1) * (2.0 / 3.0 - *channel) * 6.0
            } else {
                t1
            };
        }
        Self::clipped(
            channels[0] * 255.0,
            channels[1] * 255.0,
            channels[2] * 255.0,
            alpha,
        )
    }

    fn brighten(self, amount: f64) -> Self {
        let mut lab = self.lab();
        lab[0] += LAB_KN * amount;
        Self::from_lab(lab, self.alpha)
    }

    fn saturate(self, amount: f64) -> Self {
        let mut lch = self.lch();
        lch[1] = (lch[1] + LAB_KN * amount).max(0.0);
        Self::from_lch(lch, self.alpha)
    }

    fn with_hsl_lightness(self, lightness: f64) -> Self {
        let mut hsl = self.hsl();
        hsl[2] = lightness;
        Self::from_hsl(hsl, self.alpha)
    }

    fn mix_lab(self, other: Self, fraction: f64) -> Self {
        let from = self.lab();
        let to = other.lab();
        let alpha = self.alpha + fraction * (other.alpha - self.alpha);
        Self::from_lab(
            [
                from[0] + fraction * (to[0] - from[0]),
                from[1] + fraction * (to[1] - from[1]),
                from[2] + fraction * (to[2] - from[2]),
            ],
            alpha,
        )
    }

    fn mix_linear(self, other: Self, fraction: f64) -> Self {
        let channel =
            |from: f64, to: f64| (from.powi(2) * (1.0 - fraction) + to.powi(2) * fraction).sqrt();
        let alpha = self.alpha + fraction * (other.alpha - self.alpha);
        Self::clipped(
            channel(self.red, other.red),
            channel(self.green, other.green),
            channel(self.blue, other.blue),
            alpha,
        )
    }

    fn luminance(self) -> f64 {
        let channel = |value: f64| {
            let value = value / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.red) + 0.7152 * channel(self.green) + 0.0722 * channel(self.blue)
    }

    fn contrast(self, other: Self) -> f64 {
        let first = self.luminance();
        let second = other.luminance();
        if first > second {
            (first + 0.05) / (second + 0.05)
        } else {
            (second + 0.05) / (first + 0.05)
        }
    }

    fn hex(self) -> String {
        let rgb = format!(
            "#{:02x}{:02x}{:02x}",
            self.red.round() as u8,
            self.green.round() as u8,
            self.blue.round() as u8
        );
        if self.alpha < 1.0 {
            format!("{rgb}{:02x}", (self.alpha * 255.0).round() as u8)
        } else {
            rgb
        }
    }
}

fn multiply(vector: [f64; 3], matrix: [[f64; 3]; 3]) -> [f64; 3] {
    [
        vector[0] * matrix[0][0] + vector[1] * matrix[1][0] + vector[2] * matrix[2][0],
        vector[0] * matrix[0][1] + vector[1] * matrix[1][1] + vector[2] * matrix[2][1],
        vector[0] * matrix[0][2] + vector[1] * matrix[1][2] + vector[2] * matrix[2][2],
    ]
}

fn srgb_to_linear(companded: f64) -> f64 {
    let sign = companded.signum();
    let magnitude = companded.abs();
    let linear = if magnitude <= 0.04045 {
        magnitude / 12.92
    } else {
        ((magnitude + 0.055) / 1.055).powf(2.4)
    };
    if companded == 0.0 { 0.0 } else { linear * sign }
}

fn linear_to_srgb(linear: f64) -> f64 {
    let sign = linear.signum();
    let magnitude = linear.abs();
    let companded = if magnitude <= 0.0031308 {
        magnitude * 12.92
    } else {
        1.055 * magnitude.powf(1.0 / 2.4) - 0.055
    };
    if linear == 0.0 { 0.0 } else { companded * sign }
}

fn parse_rgba(value: &str) -> Option<(f64, f64, f64, f64)> {
    let trimmed = value.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        let expanded: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|digit| [digit, digit]).collect(),
            6 | 8 => hex.to_owned(),
            _ => return None,
        };
        let channel = |index: usize| u8::from_str_radix(expanded.get(index..index + 2)?, 16).ok();
        let alpha = if expanded.len() == 8 {
            f64::from(channel(6)?) / 255.0
        } else {
            1.0
        };
        return Some((
            f64::from(channel(0)?),
            f64::from(channel(2)?),
            f64::from(channel(4)?),
            alpha,
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner
        .split(|character: char| character == ',' || character == '/' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let channel = |part: &str| -> Option<f64> {
        match part.strip_suffix('%') {
            Some(percent) => percent.parse::<f64>().ok().map(|percent| percent * 2.55),
            None => part.parse().ok(),
        }
    };
    let alpha = match parts.get(3) {
        Some(part) => match part.strip_suffix('%') {
            Some(percent) => percent.parse::<f64>().ok()? / 100.0,
            None => part.parse().ok()?,
        },
        None => 1.0,
    };
    Some((
        channel(parts[0])?,
        channel(parts[1])?,
        channel(parts[2])?,
        alpha,
    ))
}

fn is_gradient(value: &str) -> bool {
    value
        .trim()
        .to_ascii_lowercase()
        .starts_with("linear-gradient(")
}

fn split_top_level(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, character) in inner.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    parts
}

fn leading_color_token(part: &str) -> &str {
    let trimmed = part.trim();
    let mut depth = 0usize;
    for (index, character) in trimmed.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            character if character.is_whitespace() && depth == 0 => return &trimmed[..index],
            _ => {}
        }
    }
    trimmed
}

fn gradient_parts(value: &str) -> Option<Vec<&str>> {
    let trimmed = value.trim();
    let open = trimmed.find('(')?;
    let inner = trimmed[open + 1..].strip_suffix(')')?;
    Some(split_top_level(inner))
}

pub fn gradient_colors(value: &str) -> Vec<String> {
    gradient_parts(value)
        .unwrap_or_default()
        .into_iter()
        .map(leading_color_token)
        .filter(|token| parse_rgba(token).is_some())
        .map(str::to_owned)
        .collect()
}

fn map_gradient_colors(value: &str, map_color: impl Fn(&str) -> String) -> String {
    let Some(parts) = gradient_parts(value) else {
        return value.to_owned();
    };
    let mapped: Vec<String> = parts
        .into_iter()
        .map(|part| {
            let trimmed = part.trim();
            let token = leading_color_token(trimmed);
            if parse_rgba(token).is_some() {
                format!("{}{}", map_color(token), &trimmed[token.len()..])
            } else {
                trimmed.to_owned()
            }
        })
        .collect();
    format!("linear-gradient({})", mapped.join(", "))
}

fn lighten_hex(value: &str, percent: f64) -> String {
    let Some((red, green, blue, _alpha)) = parse_rgba(value) else {
        return value.to_owned();
    };
    let red = red / 255.0;
    let green = green / 255.0;
    let blue = blue / 255.0;
    let min = red.min(green).min(blue);
    let max = red.max(green).max(blue);
    let delta = max - min;
    let mut hue = if max == min {
        0.0
    } else if red == max {
        (green - blue) / delta
    } else if green == max {
        2.0 + (blue - red) / delta
    } else {
        4.0 + (red - green) / delta
    };
    hue = (hue * 60.0).min(360.0);
    if hue < 0.0 {
        hue += 360.0;
    }
    let mut lightness = (min + max) / 2.0;
    let saturation = if max == min {
        0.0
    } else if lightness <= 0.5 {
        delta / (max + min)
    } else {
        delta / (2.0 - max - min)
    };
    lightness += lightness * (percent / 100.0);
    let channels = if saturation == 0.0 {
        [lightness; 3]
    } else {
        let t2 = if lightness < 0.5 {
            lightness * (1.0 + saturation)
        } else {
            lightness + saturation - lightness * saturation
        };
        let t1 = 2.0 * lightness - t2;
        let normalized_hue = hue / 360.0;
        let mut channels = [0.0; 3];
        for (i, channel) in channels.iter_mut().enumerate() {
            let mut t3 = normalized_hue + 1.0 / 3.0 * -(i as f64 - 1.0);
            if t3 < 0.0 {
                t3 += 1.0;
            }
            if t3 > 1.0 {
                t3 -= 1.0;
            }
            *channel = if 6.0 * t3 < 1.0 {
                t1 + (t2 - t1) * 6.0 * t3
            } else if 2.0 * t3 < 1.0 {
                t2
            } else if 3.0 * t3 < 2.0 {
                t1 + (t2 - t1) * (2.0 / 3.0 - t3) * 6.0
            } else {
                t1
            };
        }
        channels
    };
    let byte = |channel: f64| (channel * 255.0).clamp(0.0, 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        byte(channels[0]),
        byte(channels[1]),
        byte(channels[2])
    )
}

fn format_lighten(value: &str, percent: f64) -> String {
    if is_gradient(value) {
        map_gradient_colors(value, |color| lighten_hex(color, percent))
    } else {
        lighten_hex(value, percent)
    }
}

fn average_colors(colors: &[String]) -> Option<Chroma> {
    let mut iterator = colors.iter();
    let mut average = Chroma::parse(iterator.next()?)?;
    for (index, color) in iterator.enumerate() {
        average = average.mix_linear(Chroma::parse(color)?, 1.0 / (index as f64 + 2.0));
    }
    Some(average)
}

fn ensure_contrast(background: Chroma, foreground: Chroma, min_ratio: f64) -> String {
    let mut lighter = background;
    let mut darker = background;
    let mut lighter_steps = 0;
    let mut darker_steps = 0;
    while lighter.contrast(foreground) < min_ratio && lighter_steps < CONTRAST_MAX_STEPS {
        lighter = lighter.brighten(CONTRAST_STEP);
        lighter_steps += 1;
    }
    while darker.contrast(foreground) < min_ratio && darker_steps < CONTRAST_MAX_STEPS {
        darker = darker.brighten(-CONTRAST_STEP);
        darker_steps += 1;
    }
    if lighter_steps < darker_steps {
        lighter.hex()
    } else {
        darker.hex()
    }
}

fn ensure_contrast_against(color: Chroma, references: &[Chroma], min_ratio: f64) -> String {
    let lowest_contrast = |candidate: Chroma| {
        references
            .iter()
            .map(|reference| candidate.contrast(*reference))
            .fold(f64::INFINITY, f64::min)
    };
    let mut lighter = color;
    let mut darker = color;
    let mut lighter_steps = 0;
    let mut darker_steps = 0;
    while lowest_contrast(lighter) < min_ratio && lighter_steps < TEXT_CONTRAST_MAX_STEPS {
        lighter = lighter.brighten(CONTRAST_STEP);
        lighter_steps += 1;
    }
    while lowest_contrast(darker) < min_ratio && darker_steps < TEXT_CONTRAST_MAX_STEPS {
        darker = darker.brighten(-CONTRAST_STEP);
        darker_steps += 1;
    }
    let lighter_passes = lowest_contrast(lighter) >= min_ratio;
    let darker_passes = lowest_contrast(darker) >= min_ratio;
    let chosen = match (lighter_passes, darker_passes) {
        (true, true) if lighter_steps <= darker_steps => lighter,
        (true, true) => darker,
        (true, false) => lighter,
        (false, true) => darker,
        (false, false) if lowest_contrast(lighter) >= lowest_contrast(darker) => lighter,
        (false, false) => darker,
    };
    chosen.hex()
}

fn blend_semantic(semantic: &str, theme_base: Chroma) -> Option<Chroma> {
    Some(
        Chroma::parse(semantic)?
            .mix_lab(theme_base, SEMANTIC_MIX)
            .saturate(1.0)
            .with_hsl_lightness(SEMANTIC_LIGHTNESS),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptedColors {
    pub colors: ApiThemeColors,
    pub typography: ApiThemeTypographyColors,
}

pub fn adapt_colors(
    base_color: &str,
    primary_color: &str,
    primary_text: &str,
    prefers_dark: bool,
) -> Option<AdaptedColors> {
    let gradient_stops = if is_gradient(base_color) {
        let colors = gradient_colors(base_color);
        if colors.is_empty() {
            vec![FALLBACK_GRADIENT_COLOR.to_owned()]
        } else {
            colors
        }
    } else {
        vec![base_color.to_owned()]
    };
    let semantic = if prefers_dark {
        DARK_SEMANTIC
    } else {
        LIGHT_SEMANTIC
    };
    let surface_lighten = if prefers_dark {
        DARK_SURFACE_LIGHTEN
    } else {
        LIGHT_SURFACE_LIGHTEN
    };
    let base = average_colors(&gradient_stops)?;
    let primary = Chroma::parse(primary_color)?;
    let text = Chroma::parse(primary_text)?;
    let surface = format_lighten(base_color, surface_lighten);
    let surface_stops: Vec<String> = gradient_stops
        .iter()
        .map(|color| format_lighten(color, surface_lighten))
        .collect();
    let surface_base = average_colors(&surface_stops)?;
    let neutral_lightness = if prefers_dark {
        DARK_NEUTRAL_LIGHTNESS
    } else {
        LIGHT_NEUTRAL_LIGHTNESS
    };
    let neutral = base
        .mix_linear(surface_base, 0.5)
        .saturate(-5.0)
        .with_hsl_lightness(neutral_lightness)
        .hex();
    let text_backgrounds = [base, surface_base];
    Some(AdaptedColors {
        colors: ApiThemeColors {
            common: Some(ApiThemeCommonColors {
                white: "#FFFFFF".to_owned(),
                black: "#000000".to_owned(),
            }),
            primary: primary.hex(),
            neutral,
            background: base_color.to_owned(),
            surface,
            danger: ensure_contrast(blend_semantic(semantic.danger, base)?, text, 4.5),
            info: ensure_contrast(blend_semantic(semantic.info, base)?, text, 4.5),
            success: ensure_contrast(blend_semantic(semantic.success, base)?, text, 4.5),
            warning: ensure_contrast(blend_semantic(semantic.warning, base)?, text, 4.5),
        },
        typography: ApiThemeTypographyColors {
            primary: ensure_contrast_against(text, &text_backgrounds, 4.5),
            secondary: ensure_contrast_against(text.brighten(0.5), &text_backgrounds, 4.5),
            accent: ensure_contrast_against(primary, &text_backgrounds, 4.5),
            muted: ensure_contrast_against(
                text.saturate(-2.0).mix_linear(base, MUTED_TEXT_MIX),
                &text_backgrounds,
                3.0,
            ),
        },
    })
}

pub fn apply_adaptive_theme_values(theme: &ApiTheme) -> ApiTheme {
    let generate_dark = is_dark_color(&theme.colors.background);
    let Some(adapted) = adapt_colors(
        &theme.colors.background,
        &theme.colors.primary,
        &theme.typography.colors.primary,
        generate_dark,
    ) else {
        return theme.clone();
    };
    let mut adapted_theme = theme.clone();
    adapted_theme.kind = if generate_dark { "dark" } else { "light" }.to_owned();
    adapted_theme.colors = adapted.colors;
    adapted_theme.typography.colors = adapted.typography;
    adapted_theme
}

pub fn is_dark_color(value: &str) -> bool {
    let source = if is_gradient(value) {
        gradient_colors(value).into_iter().next()
    } else {
        Some(value.to_owned())
    };
    source
        .and_then(|color| parse_rgba(&color))
        .is_some_and(|(red, green, blue, _alpha)| {
            (red * 2126.0 + green * 7152.0 + blue * 722.0) / 10000.0 < 128.0
        })
}

pub fn solid_color_stops(value: &str) -> Vec<String> {
    if is_gradient(value) {
        gradient_colors(value)
    } else {
        vec![value.to_owned()]
    }
}

fn stop_position(part: &str) -> Option<f64> {
    let color = leading_color_token(part);
    part.trim()[color.len()..]
        .trim()
        .strip_suffix('%')
        .and_then(|percent| percent.trim().parse::<f64>().ok())
        .map(|percent| percent / 100.0)
}

pub fn visible_solid_color_stops(value: &str) -> Vec<String> {
    if !is_gradient(value) {
        return vec![value.to_owned()];
    }

    let stops: Vec<(String, Option<f64>)> = gradient_parts(value)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| parse_rgba(leading_color_token(part)).is_some())
        .map(|part| (leading_color_token(part).to_owned(), stop_position(part)))
        .collect();

    let Some(positions) = stops
        .iter()
        .map(|(_, position)| *position)
        .collect::<Option<Vec<f64>>>()
    else {
        return stops.into_iter().map(|(color, _)| color).collect();
    };

    let last_index = stops.len().saturating_sub(1);
    stops
        .into_iter()
        .enumerate()
        .filter(|(index, _)| {
            let position = positions[*index];
            let covers_before = *index > 0 && position > positions[index - 1];
            let covers_after = *index < last_index && positions[index + 1] > position;
            let first_from_start = *index == 0 && position > 0.0;
            let last_to_end = *index == last_index && position < 1.0;
            covers_before || covers_after || first_from_start || last_to_end
        })
        .map(|(_, (color, _))| color)
        .collect()
}

pub fn contrast_ratio(foreground: &str, background: &str) -> Option<f64> {
    Some(Chroma::parse(foreground)?.contrast(Chroma::parse(background)?))
}

pub fn is_gradient_color(value: &str) -> bool {
    is_gradient(value) && !gradient_colors(value).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Expected {
        primary: &'static str,
        neutral: &'static str,
        surface: &'static str,
        danger: &'static str,
        info: &'static str,
        success: &'static str,
        warning: &'static str,
        text: [&'static str; 4],
    }

    fn check(base: &str, primary: &str, text: &str, prefers_dark: bool, expected: Expected) {
        let adapted = adapt_colors(base, primary, text, prefers_dark).expect("adapt");
        assert_eq!(adapted.colors.primary, expected.primary);
        assert_eq!(adapted.colors.neutral, expected.neutral);
        assert_eq!(adapted.colors.background, base);
        assert_eq!(adapted.colors.surface, expected.surface);
        assert_eq!(adapted.colors.danger, expected.danger);
        assert_eq!(adapted.colors.info, expected.info);
        assert_eq!(adapted.colors.success, expected.success);
        assert_eq!(adapted.colors.warning, expected.warning);
        assert_eq!(
            [
                adapted.typography.primary.as_str(),
                adapted.typography.secondary.as_str(),
                adapted.typography.accent.as_str(),
                adapted.typography.muted.as_str(),
            ],
            expected.text
        );
    }

    #[test]
    fn dark_base_matches_chroma_js() {
        check(
            "#1e1e2e",
            "#cba6f7",
            "#cdd6f4",
            true,
            Expected {
                primary: "#cba6f7",
                neutral: "#d9d9d9",
                surface: "#212133",
                danger: "#b31d4e",
                info: "#00bdc2",
                success: "#00c187",
                warning: "#a2571b",
                text: ["#cdd6f4", "#e6f0ff", "#cba6f7", "#aeaeaf"],
            },
        );
    }

    #[test]
    fn light_preference_matches_chroma_js() {
        check(
            "#1e1e2e",
            "#cba6f7",
            "#cdd6f4",
            false,
            Expected {
                primary: "#cba6f7",
                neutral: "#404040",
                surface: "#2D2D45",
                danger: "#bb0048",
                info: "#00bbc2",
                success: "#00c187",
                warning: "#ae4a06",
                text: ["#cdd6f4", "#e6f0ff", "#cba6f7", "#aeaeaf"],
            },
        );
    }

    #[test]
    fn light_base_matches_chroma_js() {
        check(
            "#f5f0e6",
            "#d9480f",
            "#222222",
            false,
            Expected {
                primary: "#d9480f",
                neutral: "#404040",
                surface: "#FFFFFF",
                danger: "#f14e54",
                info: "#5bd7c4",
                success: "#78ba8e",
                warning: "#e58f4d",
                text: ["#222222", "#353535", "#c93a00", "#8c8a84"],
            },
        );
    }

    #[test]
    fn gradient_base_matches_chroma_js() {
        check(
            "linear-gradient(135deg, #0f2027, #203a43, #2c5364)",
            "#00bcd4",
            "#e0f7fa",
            true,
            Expected {
                primary: "#00bcd4",
                neutral: "#d9d9d9",
                surface: "linear-gradient(135deg, #11232B, #23404A, #305B6E)",
                danger: "#b54d5e",
                info: "#00c1c2",
                success: "#00c18d",
                warning: "#9c6622",
                text: ["#e0f7fa", "#faffff", "#00bcd4", "#c5c7c8"],
            },
        );
    }

    #[test]
    fn adaptive_mode_follows_the_base_color_not_the_system() {
        let mut theme = crate::theme_creator::base_theme(false);
        theme.colors.background = "#5a5a5a".to_owned();
        theme.colors.primary = "#cba6f7".to_owned();
        theme.typography.colors.primary = "#cdd6f4".to_owned();
        theme.kind = "light".to_owned();
        let adapted = apply_adaptive_theme_values(&theme);
        assert_eq!(adapted.kind, "dark");
        theme.colors.background = "#f5f0e6".to_owned();
        assert_eq!(apply_adaptive_theme_values(&theme).kind, "light");
    }
}
