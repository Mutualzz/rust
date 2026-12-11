use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Hsla, ImageDropShadow, Img, ObjectFit, SharedString,
    StyledImage, Transformation, div, hsla, img, point, prelude::*, px, radians, size,
};
use mutualzz_client::RestClient;
use mutualzz_protocol::{TypingEmoji, TypingEmojis};

use crate::components::message::message_reaction_emoji::twemoji_url;
use crate::utils::typing_emojis::mark_typing_emoji_failed;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    offset: f32,
    translate_y: f32,
    scale_x: f32,
    scale_y: f32,
    rotate_degrees: f32,
    opacity: f32,
    brightness: f32,
    glow: f32,
}

const GLOW_STD_DEVIATION: f32 = 4.0;
const GLOW_OPACITY: f32 = 0.9;

const REST: Frame = Frame {
    offset: 0.0,
    translate_y: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
    rotate_degrees: 0.0,
    opacity: 1.0,
    brightness: 1.0,
    glow: 0.0,
};

const fn at(offset: f32) -> Frame {
    Frame { offset, ..REST }
}

const fn lifted(offset: f32, translate_y: f32, opacity: f32) -> Frame {
    Frame {
        offset,
        translate_y,
        opacity,
        ..REST
    }
}

const fn scaled(offset: f32, scale_x: f32, scale_y: f32) -> Frame {
    Frame {
        offset,
        scale_x,
        scale_y,
        ..REST
    }
}

const fn rotated(offset: f32, rotate_degrees: f32) -> Frame {
    Frame {
        offset,
        rotate_degrees,
        ..REST
    }
}

const fn glowing(offset: f32, brightness: f32, glow: f32) -> Frame {
    Frame {
        offset,
        brightness,
        glow,
        ..REST
    }
}

struct TypingAnimation {
    frames: &'static [Frame],
    duration: f32,
    stagger: f32,
}

static BOUNCE: TypingAnimation = TypingAnimation {
    frames: &[
        lifted(0.0, 0.0, 0.6),
        lifted(0.3, -3.0, 1.0),
        lifted(0.6, 0.0, 0.6),
        lifted(1.0, 0.0, 0.6),
    ],
    duration: 1.2,
    stagger: 0.2,
};

static SHIMMER: TypingAnimation = TypingAnimation {
    frames: &[
        glowing(0.0, 1.0, 0.0),
        glowing(0.3, 1.6, 1.0),
        glowing(0.6, 1.0, 0.0),
        glowing(1.0, 1.0, 0.0),
    ],
    duration: 1.5,
    stagger: 0.25,
};

static WAVE: TypingAnimation = TypingAnimation {
    frames: &[
        lifted(0.0, 0.0, 1.0),
        lifted(0.25, -6.0, 1.0),
        lifted(0.5, 0.0, 1.0),
        lifted(1.0, 0.0, 1.0),
    ],
    duration: 1.2,
    stagger: 0.15,
};

static PULSE: TypingAnimation = TypingAnimation {
    frames: &[at(0.0), scaled(0.3, 1.3, 1.3), at(0.6), at(1.0)],
    duration: 1.2,
    stagger: 0.2,
};

static SPIN: TypingAnimation = TypingAnimation {
    frames: &[rotated(0.0, 0.0), rotated(0.5, 360.0), rotated(1.0, 360.0)],
    duration: 1.8,
    stagger: 0.3,
};

static JELLY: TypingAnimation = TypingAnimation {
    frames: &[
        at(0.0),
        scaled(0.15, 1.25, 0.75),
        scaled(0.3, 0.8, 1.2),
        scaled(0.45, 1.1, 0.9),
        at(0.6),
        at(1.0),
    ],
    duration: 1.4,
    stagger: 0.2,
};

fn typing_animation(name: &str) -> &'static TypingAnimation {
    match name {
        "shimmer" => &SHIMMER,
        "wave" => &WAVE,
        "pulse" => &PULSE,
        "spin" => &SPIN,
        "jelly" => &JELLY,
        _ => &BOUNCE,
    }
}

fn sample(frames: &[Frame], progress: f32) -> Frame {
    let mut previous = frames[0];
    for next in &frames[1..] {
        if progress <= next.offset {
            let span = next.offset - previous.offset;
            let local = if span > 0.0 {
                (progress - previous.offset) / span
            } else {
                1.0
            };
            let eased = mutualzz_ui::css_ease_in_out(local.clamp(0.0, 1.0));
            let mix = |from: f32, to: f32| from + (to - from) * eased;
            return Frame {
                offset: progress,
                translate_y: mix(previous.translate_y, next.translate_y),
                scale_x: mix(previous.scale_x, next.scale_x),
                scale_y: mix(previous.scale_y, next.scale_y),
                rotate_degrees: mix(previous.rotate_degrees, next.rotate_degrees),
                opacity: mix(previous.opacity, next.opacity),
                brightness: mix(previous.brightness, next.brightness),
                glow: mix(previous.glow, next.glow),
            };
        }
        previous = *next;
    }
    previous
}

fn phase(index: usize, animation: &TypingAnimation) -> f32 {
    index as f32 * animation.stagger / animation.duration
}

fn repeating(animation: &TypingAnimation) -> Animation {
    Animation::new(Duration::from_secs_f32(animation.duration)).repeat()
}

fn animated_dot(dot: gpui::Div, id: SharedString, index: usize) -> AnyElement {
    if mutualzz_ui::reduced_motion() {
        return dot.into_any_element();
    }
    let phase = phase(index, &BOUNCE);
    dot.with_animation(
        SharedString::from(format!("{id}-{index}")),
        repeating(&BOUNCE),
        move |dot, delta| {
            let current = sample(BOUNCE.frames, (delta - phase).rem_euclid(1.0));
            dot.translate(px(0.0), px(current.translate_y))
                .opacity(current.opacity)
        },
    )
    .into_any_element()
}

fn animated_emoji(
    image: Img,
    id: SharedString,
    index: usize,
    animation: &'static TypingAnimation,
) -> AnyElement {
    if mutualzz_ui::reduced_motion() {
        return image.into_any_element();
    }
    let phase = phase(index, animation);
    image
        .with_animation(
            SharedString::from(format!("{id}-{index}")),
            repeating(animation),
            move |image, delta| {
                let current = sample(animation.frames, (delta - phase).rem_euclid(1.0));
                let image = if current.glow > 0.0 {
                    image.drop_shadow(ImageDropShadow {
                        offset: point(px(0.0), px(0.0)),
                        std_deviation: px(GLOW_STD_DEVIATION * current.glow),
                        color: hsla(0.0, 0.0, 1.0, GLOW_OPACITY * current.glow),
                    })
                } else {
                    image
                };
                image
                    .with_transformation(
                        Transformation::scale(size(current.scale_x, current.scale_y))
                            .with_translation(point(px(0.0), px(current.translate_y)))
                            .with_rotation(radians(current.rotate_degrees.to_radians())),
                    )
                    .brightness(current.brightness)
                    .opacity(current.opacity)
            },
        )
        .into_any_element()
}

pub struct TypingTrioProps<'a> {
    pub id: SharedString,
    pub emojis: Option<&'a TypingEmojis>,
    pub animation: &'a str,
    pub emoji_size: f32,
    pub dot_size: f32,
    pub dot_color: Hsla,
}

pub fn typing_trio(props: TypingTrioProps<'_>, rest: &RestClient) -> Vec<AnyElement> {
    let Some(emojis) = props.emojis else {
        return (0..3)
            .map(|index| {
                let dot = div()
                    .flex_none()
                    .size(px(props.dot_size))
                    .rounded_full()
                    .bg(props.dot_color);
                animated_dot(dot, props.id.clone(), index)
            })
            .collect();
    };
    let animation = typing_animation(props.animation);
    emojis
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let image = match slot {
                TypingEmoji::Unicode { value } => {
                    let glyph = value.clone();
                    let glyph_size = props.emoji_size;
                    img(twemoji_url(value)).with_fallback(move || {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(glyph_size))
                            .text_size(px(glyph_size))
                            .line_height(px(glyph_size))
                            .child(glyph.clone())
                            .into_any_element()
                    })
                }
                TypingEmoji::Expression {
                    id,
                    animated,
                    asset_hash,
                    ..
                } => {
                    let expression_id = id.clone();
                    img(rest.typing_emoji_url(id, *animated, asset_hash)).with_fallback(move || {
                        mark_typing_emoji_failed(&expression_id);
                        div().into_any_element()
                    })
                }
            }
            .flex_none()
            .size(px(props.emoji_size))
            .object_fit(ObjectFit::Contain);
            animated_emoji(image, props.id.clone(), index, animation)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounce_peaks_at_thirty_percent_and_rests_after_sixty() {
        let peak = sample(BOUNCE.frames, 0.3);
        assert!((peak.translate_y + 3.0).abs() < 0.001);
        assert!((peak.opacity - 1.0).abs() < 0.001);
        let resting = sample(BOUNCE.frames, 0.8);
        assert!(resting.translate_y.abs() < 0.001);
        assert!((resting.opacity - 0.6).abs() < 0.001);
    }

    #[test]
    fn spin_turns_once_in_the_first_half_then_holds() {
        assert!((sample(SPIN.frames, 0.25).rotate_degrees - 180.0).abs() < 0.001);
        assert!((sample(SPIN.frames, 0.75).rotate_degrees - 360.0).abs() < 0.001);
    }

    #[test]
    fn jelly_squashes_each_axis_separately() {
        let squashed = sample(JELLY.frames, 0.15);
        assert!((squashed.scale_x - 1.25).abs() < 0.001);
        assert!((squashed.scale_y - 0.75).abs() < 0.001);
    }

    #[test]
    fn shimmer_glows_with_the_brightness_peak_and_rests_without_it() {
        let peak = sample(SHIMMER.frames, 0.3);
        assert!((peak.brightness - 1.6).abs() < 0.001);
        assert!((peak.glow - 1.0).abs() < 0.001);
        assert!(sample(SHIMMER.frames, 0.8).glow.abs() < 0.001);
    }

    #[test]
    fn unknown_animation_names_fall_back_to_bounce() {
        assert!(std::ptr::eq(typing_animation("sparkle"), &BOUNCE));
    }
}
