use std::time::{Duration, Instant};

use gpui::{Div, div, prelude::*, px};

pub const MAX_ANIMATED_LETTERS: usize = 120;
const TRANSFORM_ORIGIN_BELOW_CENTER_EM: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnimationKind {
    Wave,
    Bounce,
    Shake,
    Jelly,
    Pulse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LetterTransform {
    pub translate_x_em: f32,
    pub translate_y_em: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl LetterTransform {
    const IDENTITY: Self = Self {
        translate_x_em: 0.0,
        translate_y_em: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    };

    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }
}

#[derive(Clone, Copy)]
enum Easing {
    Linear,
    EaseInOut,
    Bounce,
}

impl Easing {
    fn apply(self, progress: f32) -> f32 {
        match self {
            Self::Linear => progress,
            Self::EaseInOut => mutualzz_ui::css_ease_in_out(progress),
            Self::Bounce => gpui::cubic_bezier(0.3, 0.0, 0.3, 1.0)(progress),
        }
    }
}

struct Keyframes {
    stops: &'static [f32],
    translate_x_em: Option<&'static [f32]>,
    translate_y_em: Option<&'static [f32]>,
    scale_x: Option<&'static [f32]>,
    scale_y: Option<&'static [f32]>,
    easing: Easing,
}

const WAVE: Keyframes = Keyframes {
    stops: &[0.0, 0.5, 1.0],
    translate_x_em: None,
    translate_y_em: Some(&[0.0, -0.2, 0.0]),
    scale_x: None,
    scale_y: None,
    easing: Easing::EaseInOut,
};

const BOUNCE: Keyframes = Keyframes {
    stops: &[0.0, 0.3, 0.6, 1.0],
    translate_x_em: None,
    translate_y_em: Some(&[0.0, -0.14, 0.0, 0.0]),
    scale_x: None,
    scale_y: None,
    easing: Easing::Bounce,
};

const SHAKE: Keyframes = Keyframes {
    stops: &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0],
    translate_x_em: Some(&[0.0, -0.06, 0.05, -0.04, 0.06, 0.0]),
    translate_y_em: Some(&[0.0, 0.04, -0.05, -0.03, 0.05, 0.0]),
    scale_x: None,
    scale_y: None,
    easing: Easing::Linear,
};

const JELLY: Keyframes = Keyframes {
    stops: &[0.0, 0.3, 0.5, 0.7, 1.0],
    translate_x_em: None,
    translate_y_em: None,
    scale_x: Some(&[1.0, 1.1, 0.94, 1.02, 1.0]),
    scale_y: Some(&[1.0, 0.9, 1.06, 0.98, 1.0]),
    easing: Easing::EaseInOut,
};

const PULSE_SCALE: &[f32] = &[1.0, 1.1, 1.0, 1.1, 1.0, 1.0];

const PULSE: Keyframes = Keyframes {
    stops: &[0.0, 0.14, 0.28, 0.42, 0.7, 1.0],
    translate_x_em: None,
    translate_y_em: None,
    scale_x: Some(PULSE_SCALE),
    scale_y: Some(PULSE_SCALE),
    easing: Easing::EaseInOut,
};

impl Keyframes {
    fn sample(&self, phase: f32, values: Option<&'static [f32]>, rest: f32) -> f32 {
        let Some(values) = values else {
            return rest;
        };
        let segment = self
            .stops
            .windows(2)
            .position(|pair| phase <= pair[1])
            .unwrap_or(self.stops.len() - 2);
        let start = self.stops[segment];
        let end = self.stops[segment + 1];
        let local = if end > start {
            (phase - start) / (end - start)
        } else {
            0.0
        };
        let eased = self.easing.apply(local.clamp(0.0, 1.0));
        values[segment] + (values[segment + 1] - values[segment]) * eased
    }
}

impl TextAnimationKind {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "wave" => Self::Wave,
            "bounce" => Self::Bounce,
            "shake" => Self::Shake,
            "jelly" => Self::Jelly,
            "pulse" => Self::Pulse,
            _ => return None,
        })
    }

    fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Wave => 1200,
            Self::Bounce => 1000,
            Self::Shake => 300,
            Self::Jelly => 1000,
            Self::Pulse => 1300,
        })
    }

    fn step_ms(self) -> f32 {
        match self {
            Self::Wave => 80.0,
            Self::Bounce => 60.0,
            Self::Shake => -70.0,
            Self::Jelly => 50.0,
            Self::Pulse => 0.0,
        }
    }

    fn keyframes(self) -> &'static Keyframes {
        match self {
            Self::Wave => &WAVE,
            Self::Bounce => &BOUNCE,
            Self::Shake => &SHAKE,
            Self::Jelly => &JELLY,
            Self::Pulse => &PULSE,
        }
    }

    pub fn transform_at(self, elapsed: Duration, letter_index: usize) -> LetterTransform {
        let duration_ms = self.duration().as_secs_f32() * 1000.0;
        let local_ms = elapsed.as_secs_f32() * 1000.0 - letter_index as f32 * self.step_ms();
        if local_ms < 0.0 {
            return LetterTransform::IDENTITY;
        }
        let phase = (local_ms / duration_ms).fract();
        let keyframes = self.keyframes();
        LetterTransform {
            translate_x_em: keyframes.sample(phase, keyframes.translate_x_em, 0.0),
            translate_y_em: keyframes.sample(phase, keyframes.translate_y_em, 0.0),
            scale_x: keyframes.sample(phase, keyframes.scale_x, 1.0),
            scale_y: keyframes.sample(phase, keyframes.scale_y, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AnimationPaint {
    pub kind: TextAnimationKind,
    pub reduced_motion: bool,
    pub hovered_since: Option<Instant>,
}

impl AnimationPaint {
    pub fn needs_frames(&self) -> bool {
        !self.reduced_motion && self.hovered_since.is_some()
    }

    pub fn letter(&self, letter: Div, letter_index: usize, font_size: f32) -> Div {
        let Some(since) = self.hovered_since.filter(|_| !self.reduced_motion) else {
            return letter;
        };
        let transform = self.kind.transform_at(since.elapsed(), letter_index);
        if transform.is_identity() {
            return letter;
        }
        let origin_shift = TRANSFORM_ORIGIN_BELOW_CENTER_EM * font_size * (1.0 - transform.scale_y);
        letter
            .scale_xy(transform.scale_x, transform.scale_y)
            .translate(
                px(transform.translate_x_em * font_size),
                px(transform.translate_y_em * font_size + origin_shift),
            )
    }
}

pub fn animated_label(paint: AnimationPaint, text: &str, font_size: f32) -> gpui::AnyElement {
    div()
        .flex()
        .flex_row()
        .whitespace_nowrap()
        .children(
            split_letters(text)
                .into_iter()
                .enumerate()
                .map(|(letter_index, letter)| {
                    paint
                        .letter(div().flex_none(), letter_index, font_size)
                        .child(letter.to_owned())
                }),
        )
        .into_any_element()
}

pub fn split_letters(text: &str) -> Vec<&str> {
    let mut letters: Vec<&str> = Vec::new();
    let mut letter_start = 0;
    let mut join_next = false;
    for (byte_index, character) in text.char_indices() {
        let joins = matches!(
            character,
            '\u{0300}'..='\u{036f}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}'
        );
        if byte_index > 0 && !joins && !join_next {
            letters.push(&text[letter_start..byte_index]);
            letter_start = byte_index;
        }
        join_next = character == '\u{200d}';
    }
    if letter_start < text.len() {
        letters.push(&text[letter_start..]);
    }
    letters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() < 1e-4
    }

    #[test]
    fn animation_names_match_electron() {
        assert_eq!(
            TextAnimationKind::from_name(" Wave "),
            Some(TextAnimationKind::Wave)
        );
        assert_eq!(
            TextAnimationKind::from_name("jelly"),
            Some(TextAnimationKind::Jelly)
        );
        assert_eq!(TextAnimationKind::from_name("spin"), None);
    }

    #[test]
    fn wave_peaks_halfway_and_staggers_letters() {
        let kind = TextAnimationKind::Wave;
        let peak = kind.transform_at(Duration::from_millis(600), 0);
        assert!(close(peak.translate_y_em, -0.2));
        let delayed = kind.transform_at(Duration::from_millis(680), 1);
        assert!(close(delayed.translate_y_em, -0.2));
        assert!(
            kind.transform_at(Duration::from_millis(40), 1)
                .is_identity()
        );
    }

    #[test]
    fn jelly_squashes_each_axis_separately() {
        let squash = TextAnimationKind::Jelly.transform_at(Duration::from_millis(300), 0);
        assert!(close(squash.scale_x, 1.1));
        assert!(close(squash.scale_y, 0.9));
    }

    #[test]
    fn pulse_beats_twice_with_every_letter_together() {
        let kind = TextAnimationKind::Pulse;
        let first = kind.transform_at(Duration::from_millis(182), 0);
        let other_letter = kind.transform_at(Duration::from_millis(182), 7);
        assert!(close(first.scale_x, 1.1));
        assert_eq!(first, other_letter);
        let second = kind.transform_at(Duration::from_millis(546), 0);
        assert!(close(second.scale_x, 1.1));
    }

    #[test]
    fn shake_starts_mid_cycle_for_later_letters() {
        let later = TextAnimationKind::Shake.transform_at(Duration::ZERO, 1);
        assert!(!later.is_identity());
    }

    #[test]
    fn letters_keep_combining_marks_and_joined_emoji_together() {
        assert_eq!(split_letters("hi"), vec!["h", "i"]);
        assert_eq!(split_letters("e\u{301}x"), vec!["e\u{301}", "x"]);
        assert_eq!(
            split_letters("a\u{1f469}\u{200d}\u{1f4bb}b"),
            vec!["a", "\u{1f469}\u{200d}\u{1f4bb}", "b"]
        );
    }
}
