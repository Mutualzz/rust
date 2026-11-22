use std::time::{Duration, Instant};

use gpui::{AnyElement, Div, HighlightStyle, Hsla, StyledText, div, hsla, prelude::*, px};
use mutualzz_ui_core::{hex, with_alpha};

const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
const GLOW_ALPHA: u8 = 80;
const SHADOW_ALPHA: u8 = 70;
const SHADOW_OFFSET: f32 = 2.0;
const OUTLINE_WIDTH: f32 = 1.0;
const SHINE_PEAK_ALPHA: f32 = 0.85;
const SHINE_HALF_WIDTH: f32 = 0.2;
const SHIMMER_DURATION: Duration = Duration::from_millis(2800);
const RAINBOW_DURATION: Duration = Duration::from_millis(4000);
const RAINBOW_STOPS: [&str; 7] = [
    "#ff4d4d", "#ffb84d", "#fff34d", "#4dff88", "#4dc3ff", "#b84dff", "#ff4d4d",
];
const GLOW_RINGS: [(f32, f32); 3] = [(1.0, 0.25), (2.0, 0.15), (3.0, 0.08)];
const NEON_RINGS: [(f32, f32); 6] = [
    (1.0, 0.35),
    (2.0, 0.2),
    (4.0, 0.12),
    (6.0, 0.08),
    (9.0, 0.05),
    (12.0, 0.03),
];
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

    fn character_color(&self, position: f32) -> Option<Hsla> {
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
                Some(mix(
                    self.base_text_color,
                    hsla(0.0, 0.0, 1.0, 1.0),
                    intensity,
                ))
            }
            _ => None,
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
            TextEffectKind::Shadow => layered(
                &styled,
                text,
                vec![(
                    SHADOW_OFFSET,
                    SHADOW_OFFSET,
                    with_alpha(self.effect_color, SHADOW_ALPHA),
                )],
            ),
            TextEffectKind::Outline => layered(
                &styled,
                text,
                RING_DIRECTIONS
                    .iter()
                    .map(|(x, y)| {
                        (
                            (x * OUTLINE_WIDTH).round(),
                            (y * OUTLINE_WIDTH).round(),
                            self.effect_color,
                        )
                    })
                    .collect(),
            ),
            TextEffectKind::Glow => layered(
                &styled,
                text,
                rings(&GLOW_RINGS, with_alpha(self.effect_color, GLOW_ALPHA)),
            ),
            TextEffectKind::Neon => layered(&styled, text, rings(&NEON_RINGS, self.effect_color)),
        }
    }
}

fn rings(rings: &[(f32, f32)], color: Hsla) -> Vec<(f32, f32, Hsla)> {
    rings
        .iter()
        .flat_map(|(radius, alpha)| {
            RING_DIRECTIONS.iter().map(move |(x, y)| {
                (
                    x * radius,
                    y * radius,
                    Hsla {
                        a: color.a * alpha,
                        ..color
                    },
                )
            })
        })
        .collect()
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
    fn rainbow_wraps_back_to_red() {
        let start = rainbow_color(0.0);
        let end = rainbow_color(0.999);
        assert!((start.h - end.h).abs() < 0.05 || (start.h - end.h).abs() > 0.95);
    }
}
