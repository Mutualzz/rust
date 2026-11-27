use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_WIDTH_FRACTION: f32 = 0.25;

pub type ConfirmAction = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpaceConfirmAction {
    Leave,
    Delete,
}

pub struct SpaceActionProps {
    pub action: SpaceConfirmAction,
    pub space_name: String,
    pub pending: bool,
    pub on_confirm: ConfirmAction,
    pub on_close: ModalCloseHandler,
}

pub fn space_action_confirm(
    props: SpaceActionProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let width = f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION;
    let cancel = props.on_close.clone();
    let confirm = props.on_confirm.clone();
    let button = |id: &'static str, label: &str, color: Color, disabled: bool| {
        Button::new(
            SharedString::from(id),
            label,
            ButtonProps {
                color: color.into(),
                size: SizeValue::Size(Size::Lg),
                expand: true,
                disabled,
                ..ButtonProps::default()
            },
        )
    };
    Modal::new(
        if props.action == SpaceConfirmAction::Delete {
            "delete-space-confirm"
        } else {
            "leave-space-confirm"
        },
        props.on_close.clone(),
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(match props.action {
                    SpaceConfirmAction::Leave => t_args(
                        "space:confirm.leaveSpaceTitle",
                        &[("name", &props.space_name)],
                    ),
                    SpaceConfirmAction::Delete => t_args(
                        "space:confirm.deleteSpaceTitle",
                        &[("name", &props.space_name)],
                    ),
                }),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .mb(theme_spacing(2.5))
                .child(match props.action {
                    SpaceConfirmAction::Leave => t_args(
                        "space:confirm.leaveSpaceBody",
                        &[("name", &props.space_name)],
                    ),
                    SpaceConfirmAction::Delete => t_args(
                        "space:confirm.deleteSpaceBody",
                        &[("name", &props.space_name)],
                    ),
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(5.0))
                .child(
                    button(
                        "leave-space-cancel",
                        &t("common:cancel"),
                        Color::Neutral,
                        false,
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    button(
                        "leave-space-confirm-button",
                        &if props.action == SpaceConfirmAction::Delete {
                            t("space:actions.deleteSpace")
                        } else {
                            t("space:actions.leaveSpace")
                        },
                        Color::Danger,
                        props.pending,
                    )
                    .on_click(move |_event, window, cx| confirm(window, cx)),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
