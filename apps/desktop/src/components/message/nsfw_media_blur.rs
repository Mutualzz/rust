use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const BLUR_RADIUS: f32 = 40.0;
const PILL_RADIUS: f32 = 6.0;
pub const DEFAULT_BLUR_RADIUS: f32 = 8.0;

pub struct NsfwBlurProps {
    pub key: String,
    pub label: Option<SharedString>,
    pub label_color: Color,
    pub border_radius: f32,
    pub fill: bool,
}

impl NsfwBlurProps {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: None,
            label_color: Color::Danger,
            border_radius: DEFAULT_BLUR_RADIUS,
            fill: false,
        }
    }
}

fn state_id(key: &str) -> SharedString {
    SharedString::from(format!("nsfw-blur-{key}"))
}

pub fn nsfw_blur_revealed(key: &str, window: &mut Window, cx: &mut App) -> bool {
    *window
        .use_keyed_state(state_id(key), cx, |_window, _cx| false)
        .read(cx)
}

pub fn nsfw_media_blur(
    props: NsfwBlurProps,
    child: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let NsfwBlurProps {
        key,
        label,
        label_color,
        border_radius,
        fill,
    } = props;
    let revealed_state = window.use_keyed_state(state_id(&key), cx, |_window, _cx| false);
    if *revealed_state.read(cx) {
        return child;
    }
    let label = label.unwrap_or_else(|| t("chat:nsfwMedia.label").into());
    let key_revealed_state = revealed_state.clone();
    div()
        .id(SharedString::from(format!("nsfw-blur-cover-{key}")))
        .role(gpui::accesskit::Role::Button)
        .aria_label(t("chat:nsfwMedia.reveal"))
        .relative()
        .flex()
        .flex_none()
        .overflow_hidden()
        .rounded(px(border_radius))
        .cursor_pointer()
        .user_select_none()
        .when(fill, |cover| cover.size_full())
        .child(
            div()
                .when(fill, |blurred| blurred.flex().size_full())
                .filter_blur(px(BLUR_RADIUS))
                .child(child),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(theme_spacing(1.0))
                .child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Solid,
                            color: ColorValue::Theme(label_color),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .rounded(px(PILL_RADIUS))
                    .px(theme_spacing(1.5))
                    .py(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .child(label),
                    ),
                )
                .child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Soft,
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .rounded(px(PILL_RADIUS))
                    .px(theme_spacing(1.5))
                    .py(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .child(t("chat:nsfwMedia.reveal")),
                    ),
                ),
        )
        .child(
            mutualzz_ui::KeyTarget::new(SharedString::from(format!("nsfw-blur-key-{key}")))
                .radius(px(border_radius))
                .on_click(move |_event, _window, cx| {
                    key_revealed_state.update(cx, |revealed, cx| {
                        *revealed = true;
                        cx.notify();
                    });
                }),
        )
        .on_click(move |_event, _window, cx| {
            revealed_state.update(cx, |revealed, cx| {
                *revealed = true;
                cx.notify();
            });
        })
        .into_any_element()
}
