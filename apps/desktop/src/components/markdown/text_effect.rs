use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Div, HighlightStyle, Hsla, StyledText, TextShadow, div, hsla, prelude::*, px,
};
use mutualzz_ui_core::{hex, with_alpha};

const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
const SHADOW_ALPHA: u8 = 70;
const SHADOW_OFFSET: f32 = 2.0;
const OUTLINE_WIDTH: f32 = 1.0;
const SAME_COLOR_DISTANCE: f32 = 0.02;
const SHINE_PEAK_ALPHA: f32 = 0.85;
const SHINE_HALF_WIDTH: f32 = 0.2;
const SHIMMER_DURATION: Duration = Duration::from_millis(2800);
const RAINBOW_DURATION: Duration = Duration::from_millis(4000);
const RAINBOW_STOPS: [&str; 7] = [
    "#ff4d4d", "#ffb84d", "#fff34d", "#4dff88", "#4dc3ff", "#b84dff", "#ff4d4d",
];
const GLOW_DEVIATIONS: [f32; 2] = [2.0, 6.0];
const NEON_DEVIATIONS: [f32; 3] = [2.0, 6.0, 14.0];
const NEON_STAGE_OPACITY: [f32; 3] = [0.94, 0.94, 0.65];
const RING_DIRECTIONS: [(f32, f32); 8] = [
    (1.0, 0.0),
    (DIAGONAL, DIAGONAL),
    (0.0, 1.0),
    (-DIAGONAL, DIAGONAL),
    (-1.0, 0.0),
    (-DIAGONAL, -DIAGONAL),
    (0.0, -1.0),
    (DIAGONAL, -DIAGONAL),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEffectKind {
    Glow,
    Neon,
    Shadow,
    Outline,
    Shimmer,
    Rainbow,
}

impl TextEffectKind {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "glow" => Self::Glow,
            "neon" => Self::Neon,
            "shadow" => Self::Shadow,
            "outline" => Self::Outline,
            "shimmer" => Self::Shimmer,
            "rainbow" => Self::Rainbow,
            _ => return None,
        })
    }

    pub fn is_animated(self) -> bool {
        matches!(self, Self::Shimmer | Self::Rainbow)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EffectPaint {
    pub kind: TextEffectKind,
    pub effect_color: Hsla,
    pub base_text_color: Hsla,
    pub reduced_motion: bool,
    pub hovered_since: Option<Instant>,
}

fn animation_fraction(started: Option<Instant>, duration: Duration) -> Option<f32> {
    let started = started?;
    let duration = duration.as_secs_f32();
    Some((started.elapsed().as_secs_f32() % duration) / duration)
}

fn mix(from: Hsla, to: Hsla, amount: f32) -> Hsla {
    let from = from.to_rgb();
    let to = to.to_rgb();
    let lerp = |start: f32, end: f32| start + (end - start) * amount;
    Hsla::from(gpui::Rgba {
        r: lerp(from.r, to.r),
        g: lerp(from.g, to.g),
        b: lerp(from.b, to.b),
        a: lerp(from.a, to.a),
    })
}

pub fn rainbow_color(position: f32) -> Hsla {
    let wrapped = position.rem_euclid(1.0);
    let segments = (RAINBOW_STOPS.len() - 1) as f32;
    let scaled = wrapped * segments;
    let index = (scaled.floor() as usize).min(RAINBOW_STOPS.len() - 2);
    mix(
        hex(RAINBOW_STOPS[index]),
        hex(RAINBOW_STOPS[index + 1]),
        scaled - index as f32,
    )
}

pub fn shine_intensity(position: f32, offset: f32) -> f32 {
    let distance = (position - (offset + 1.0)).abs();
    (SHINE_PEAK_ALPHA * (1.0 - distance / SHINE_HALF_WIDTH)).max(0.0)
}

impl EffectPaint {
    fn animating(&self) -> Option<Instant> {
        if self.reduced_motion {
            None
        } else {
            self.hovered_since
        }
    }

    pub fn needs_frames(&self) -> bool {
        self.kind.is_animated() && self.animating().is_some()
    }

    pub fn character_color(&self, position: f32) -> Option<Hsla> {
        match self.kind {
            TextEffectKind::Rainbow => {
                let slide = animation_fraction(self.animating(), RAINBOW_DURATION)
                    .map_or(0.0, |fraction| fraction * 2.0);
                Some(rainbow_color((position + slide) / 2.0))
            }
            TextEffectKind::Shimmer => {
                if self.reduced_motion {
                    return Some(self.base_text_color);
                }
                let offset = animation_fraction(self.animating(), SHIMMER_DURATION)
                    .map_or(0.0, |fraction| -2.0 + 3.0 * fraction);
                let intensity = shine_intensity(position, offset);
                Some(mix(self.base_text_color, self.shine_color(), intensity))
            }
            _ => None,
        }
    }

    pub fn shine_color(&self) -> Hsla {
        let effect = self.effect_color.to_rgb();
        let base = self.base_text_color.to_rgb();
        let channel_distance =
            (effect.r - base.r).abs() + (effect.g - base.g).abs() + (effect.b - base.b).abs();
        if channel_distance < SAME_COLOR_DISTANCE {
            hsla(0.0, 0.0, 1.0, 1.0)
        } else {
            self.effect_color
        }
    }

    pub fn outline_layers(&self) -> Vec<(f32, f32, Hsla)> {
        RING_DIRECTIONS
            .iter()
            .map(|(x, y)| {
                (
                    (x * OUTLINE_WIDTH).round(),
                    (y * OUTLINE_WIDTH).round(),
                    self.effect_color,
                )
            })
            .collect()
    }

    pub fn text_shadows(&self) -> Vec<TextShadow> {
        match self.kind {
            TextEffectKind::Shadow => vec![drop_shadow(
                SHADOW_OFFSET,
                0.0,
                with_alpha(self.effect_color, SHADOW_ALPHA),
            )],
            TextEffectKind::Glow => chained_deviations(&GLOW_DEVIATIONS)
                .into_iter()
                .map(|(deviation, stage)| {
                    drop_shadow(
                        0.0,
                        deviation,
                        self.effect_color.opacity(NEON_STAGE_OPACITY[stage]),
                    )
                })
                .collect(),
            TextEffectKind::Neon => chained_deviations(&NEON_DEVIATIONS)
                .into_iter()
                .map(|(deviation, stage)| {
                    drop_shadow(
                        0.0,
                        deviation,
                        self.effect_color.opacity(NEON_STAGE_OPACITY[stage]),
                    )
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn paint_piece(
        &self,
        styled: impl Fn() -> Div,
        text: &str,
        first_character: usize,
        total_characters: usize,
    ) -> AnyElement {
        match self.kind {
            TextEffectKind::Rainbow | TextEffectKind::Shimmer => {
                let total = total_characters.max(1) as f32;
                let highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = text
                    .char_indices()
                    .enumerate()
                    .filter_map(|(position, (byte_index, character))| {
                        let fraction = (first_character + position) as f32 / total + 0.5 / total;
                        self.character_color(fraction).map(|color| {
                            (
                                byte_index..byte_index + character.len_utf8(),
                                HighlightStyle {
                                    color: Some(color),
                                    ..HighlightStyle::default()
                                },
                            )
                        })
                    })
                    .collect();
                styled()
                    .child(StyledText::new(text.to_owned()).with_highlights(highlights))
                    .into_any_element()
            }
            TextEffectKind::Outline => layered(&styled, text, self.outline_layers()),
            TextEffectKind::Glow | TextEffectKind::Neon | TextEffectKind::Shadow => styled()
                .text_shadows(self.text_shadows())
                .child(text.to_owned())
                .into_any_element(),
        }
    }
}

fn drop_shadow(offset: f32, standard_deviation: f32, color: Hsla) -> TextShadow {
    TextShadow {
        offset_x: px(offset),
        offset_y: px(offset),
        blur: px(standard_deviation * 2.0),
        color,
    }
}

fn chained_deviations(deviations: &[f32]) -> Vec<(f32, usize)> {
    let mut chained: Vec<(f32, usize)> = Vec::new();
    for (stage_index, deviation) in deviations.iter().enumerate() {
        let mut stage = vec![(*deviation, stage_index)];
        stage.extend(chained.iter().map(|(previous, _stage)| {
            (
                (previous * previous + deviation * deviation).sqrt(),
                stage_index,
            )
        }));
        chained.extend(stage);
    }
    chained
}

fn layered(styled: &impl Fn() -> Div, text: &str, layers: Vec<(f32, f32, Hsla)>) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .children(layers.into_iter().map(|(offset_x, offset_y, color)| {
            styled()
                .absolute()
                .left(px(offset_x))
                .top(px(offset_y))
                .user_select_none()
                .text_color(color)
                .child(text.to_owned())
        }))
        .child(styled().relative().child(text.to_owned()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_names_match_electron() {
        assert_eq!(
            TextEffectKind::from_name("Rainbow"),
            Some(TextEffectKind::Rainbow)
        );
        assert_eq!(TextEffectKind::from_name("sparkle"), None);
    }

    #[test]
    fn shine_rests_at_the_end_of_the_text() {
        assert!(shine_intensity(1.0, 0.0) > 0.8);
        assert_eq!(shine_intensity(0.2, 0.0), 0.0);
    }

    #[test]
    fn neon_chain_matches_three_css_drop_shadows() {
        let chained = chained_deviations(&NEON_DEVIATIONS);
        let expected = [
            2.0,
            6.0,
            40f32.sqrt(),
            14.0,
            200f32.sqrt(),
            232f32.sqrt(),
            236f32.sqrt(),
        ];
        assert_eq!(chained.len(), expected.len());
        for ((actual, _stage), wanted) in chained.iter().zip(expected) {
            assert!((actual - wanted).abs() < 0.001, "{actual} vs {wanted}");
        }
        let stages: Vec<usize> = chained.iter().map(|(_deviation, stage)| *stage).collect();
        assert_eq!(stages, [0, 1, 1, 2, 2, 2, 2]);
        assert_eq!(
            drop_shadow(0.0, 14.0, hsla(0.0, 0.0, 1.0, 1.0)).blur,
            px(28.0)
        );
    }

    #[test]
    fn shine_uses_the_effect_color_unless_it_matches_the_text() {
        let white = hsla(0.0, 0.0, 1.0, 1.0);
        let primary = hex("#7c5cff");
        let paint = |effect_color, base_text_color| EffectPaint {
            kind: TextEffectKind::Shimmer,
            effect_color,
            base_text_color,
            reduced_motion: false,
            hovered_since: None,
        };
        assert_eq!(paint(primary, white).shine_color(), primary);
        assert_eq!(paint(primary, primary).shine_color(), white);
    }

    #[test]
    fn glow_is_two_chained_drop_shadows() {
        let paint = EffectPaint {
            kind: TextEffectKind::Glow,
            effect_color: hex("#7c5cff"),
            base_text_color: hsla(0.0, 0.0, 1.0, 1.0),
            reduced_motion: false,
            hovered_since: None,
        };
        let blurs: Vec<f32> = paint
            .text_shadows()
            .iter()
            .map(|shadow| f32::from(shadow.blur))
            .collect();
        assert_eq!(blurs.len(), 3);
        assert!((blurs[2] - 2.0 * 40f32.sqrt()).abs() < 0.01);
    }

    #[test]
    fn rainbow_wraps_back_to_red() {
        let start = rainbow_color(0.0);
        let end = rainbow_color(0.999);
        assert!((start.h - end.h).abs() < 0.05 || (start.h - end.h).abs() > 0.95);
    }
}
