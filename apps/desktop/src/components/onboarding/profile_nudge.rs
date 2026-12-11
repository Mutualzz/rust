use gpui::{App, FontWeight, Window, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

pub const PROFILE_NUDGE_MODAL_ID: &str = "onboarding-profile-nudge";
const NUDGE_WIDTH: f32 = 420.0;
const NUDGE_MAX_WIDTH_FRACTION: f32 = 0.9;
const NUDGE_RADIUS: f32 = 12.0;
const NUDGE_ELEVATION: i8 = 1;
const NUDGE_ELEVATION_EMBOSSED: i8 = 5;

pub struct ProfileNudgeProps {
    pub on_close: ModalCloseHandler,
    pub on_customize: ModalCloseHandler,
}

pub fn profile_nudge(props: ProfileNudgeProps, window: &Window, cx: &App) -> Modal {
    let ProfileNudgeProps {
        on_close,
        on_customize,
    } = props;
    let width = NUDGE_WIDTH.min(f32::from(window.viewport_size().width) * NUDGE_MAX_WIDTH_FRACTION);
    let not_now = on_close.clone();
    Modal::new(
        PROFILE_NUDGE_MODAL_ID,
        on_close,
        paper(
            PaperProps {
                elevation: paper::embossed(NUDGE_ELEVATION_EMBOSSED, NUDGE_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(NUDGE_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(t("settings:onboarding.profileNudge.title")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .mb(theme_spacing(2.5))
                .child(t("settings:onboarding.profileNudge.description")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "profile-nudge-not-now",
                        t("settings:onboarding.profileNudge.notNow"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| not_now(window, cx)),
                )
                .child(
                    Button::new(
                        "profile-nudge-customize",
                        t("settings:onboarding.profileNudge.customize"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| on_customize(window, cx)),
                ),
        ),
    )
    .show_close_button(false)
}
