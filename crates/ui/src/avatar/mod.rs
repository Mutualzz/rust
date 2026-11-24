use std::time::Duration;

use gpui::{
    App, BoxShadow, ElementId, Hsla, ObjectFit, SharedString, TransitionProperty, Window, div,
    hsla, img, point, prelude::*, px,
};
use mutualzz_ui_core::{
    Color, ColorValue, PaperVariant, Shape, ShapeValue, Size, SizeValue, Theme, dynamic_elevation,
    is_light, negate, resolve_color, resolve_shape_value, resolve_size, with_alpha,
};

use crate::use_theme::ActiveTheme;

const SMALL_SIZE: f32 = 28.0;
const MEDIUM_SIZE: f32 = 36.0;
const LARGE_SIZE: f32 = 48.0;
const TEXT_PADDING_RATIO: f32 = 6.0;
const TEXT_FONT_RATIO: f32 = 2.2;
const SOFT_ALPHA: u8 = 15;
const TRANSITION: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvatarProps {
    pub color: ColorValue,
    pub variant: PaperVariant,
    pub shape: ShapeValue,
    pub size: SizeValue,
    pub elevation: u8,
}

impl Default for AvatarProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Neutral),
            variant: PaperVariant::Plain,
            shape: ShapeValue::Shape(Shape::Circle),
            size: SizeValue::Size(Size::Md),
            elevation: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvatarStyles {
    pub background: Option<Hsla>,
    pub text_color: Option<Hsla>,
    pub border_color: Option<Hsla>,
    pub shadow: Option<BoxShadow>,
    pub backdrop_blur: Option<f32>,
}

pub fn avatar_initials(text: &str) -> String {
    text.split(' ')
        .filter(|word| !word.is_empty())
        .take(2)
        .filter_map(|word| word.chars().next())
        .collect::<String>()
        .to_uppercase()
}

pub fn resolve_avatar_styles(theme: &Theme, props: &AvatarProps, has_text: bool) -> AvatarStyles {
    let base = resolve_color(props.color, theme);
    let none = AvatarStyles {
        background: None,
        text_color: None,
        border_color: None,
        shadow: None,
        backdrop_blur: None,
    };
    match props.variant {
        PaperVariant::Solid if has_text => {
            let primary = theme.typography.colors.primary;
            AvatarStyles {
                background: Some(base),
                text_color: Some(if is_light(base) {
                    negate(primary)
                } else {
                    primary
                }),
                ..none
            }
        }
        PaperVariant::Plain if has_text => AvatarStyles {
            text_color: Some(base),
            ..none
        },
        PaperVariant::Soft if has_text => AvatarStyles {
            background: Some(with_alpha(base, SOFT_ALPHA)),
            text_color: Some(base),
            ..none
        },
        PaperVariant::Elevation => {
            let elevation = props.elevation as f32;
            AvatarStyles {
                background: Some(dynamic_elevation(
                    theme.colors.surface.solid(),
                    props.elevation,
                )),
                shadow: Some(BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, 0.1 + elevation * 0.05),
                    offset: point(px(0.0), px(2.0 + elevation)),
                    blur_radius: px(8.0 + elevation * 2.0),
                    spread_radius: px(0.0),
                    inset: false,
                }),
                backdrop_blur: Some(6.0 + elevation * 2.0),
                ..none
            }
        }
        PaperVariant::Outlined => AvatarStyles {
            border_color: Some(base),
            text_color: Some(base),
            ..none
        },
        _ => none,
    }
}

#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    props: AvatarProps,
    src: Option<SharedString>,
    alt: Option<SharedString>,
    content: Option<SharedString>,
}

impl Avatar {
    pub fn new(id: impl Into<ElementId>, props: AvatarProps) -> Self {
        Self {
            id: id.into(),
            props,
            src: None,
            alt: None,
            content: None,
        }
    }

    pub fn src(mut self, src: Option<impl Into<SharedString>>) -> Self {
        self.src = src.map(Into::into);
        self
    }

    pub fn alt(mut self, alt: impl Into<SharedString>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    pub fn content(mut self, content: impl Into<SharedString>) -> Self {
        self.content = Some(content.into());
        self
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let fallback = self
            .content
            .clone()
            .or_else(|| self.alt.as_ref().map(|alt| avatar_initials(alt).into()))
            .filter(|text| !text.is_empty());
        let show_image = self.src.is_some();
        let has_text = !show_image && fallback.is_some();
        let styles = resolve_avatar_styles(cx.theme(), &props, has_text);
        let size = resolve_size(props.size, SMALL_SIZE, MEDIUM_SIZE, LARGE_SIZE);
        let radius = px(resolve_shape_value(props.shape).min(size / 2.0));
        let text_color = styles.text_color;
        let fallback_text = fallback.clone();
        div()
            .id(self.id)
            .transition_properties(
                &[
                    TransitionProperty::Background,
                    TransitionProperty::BoxShadow,
                    TransitionProperty::TextColor,
                ],
                TRANSITION,
                gpui::css_ease,
            )
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .size(px(size))
            .rounded(radius)
            .when(has_text, |avatar| {
                avatar
                    .p(px(size / TEXT_PADDING_RATIO))
                    .text_size(px(size / TEXT_FONT_RATIO))
            })
            .when_some(styles.background, |avatar, background| {
                avatar.bg(background)
            })
            .when_some(text_color, |avatar, color| avatar.text_color(color))
            .when_some(styles.border_color, |avatar, border_color| {
                avatar.border_1().border_color(border_color)
            })
            .when_some(styles.shadow, |avatar, shadow| avatar.shadow(vec![shadow]))
            .when_some(styles.backdrop_blur, |avatar, blur| {
                avatar.backdrop_blur(px(blur))
            })
            .map(|avatar| match self.src {
                Some(src) => avatar.child(
                    img(src)
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .rounded(radius)
                        .with_fallback(move || {
                            div()
                                .when_some(fallback_text.clone(), |text, fallback| {
                                    text.child(fallback)
                                })
                                .into_any_element()
                        }),
                ),
                None => avatar.children(fallback),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_the_first_letter_of_two_words() {
        assert_eq!(avatar_initials("ada lovelace byron"), "AL");
        assert_eq!(avatar_initials("  solo "), "S");
        assert_eq!(avatar_initials(""), "");
    }
}
