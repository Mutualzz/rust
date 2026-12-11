use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use super::space_action_confirm::ConfirmAction;
use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_WIDTH: f32 = 400.0;

pub struct RoleDeleteProps {
    pub role_name: String,
    pub pending: bool,
    pub on_confirm: ConfirmAction,
    pub on_close: ModalCloseHandler,
}

pub fn role_action_confirm(
    props: RoleDeleteProps,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let RoleDeleteProps {
        role_name,
        pending,
        on_confirm,
        on_close,
    } = props;
    let role_name = mutualzz_client::role_name_plain(&role_name);
    let cancel = on_close.clone();
    Modal::new(
        "delete-role",
        on_close,
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(MODAL_WIDTH))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(t("space:actions.deleteRole")),
        )
        .child(div().mb(theme_spacing(2.5)).child(t_args(
            "space:roles.delete.confirm",
            &[("name", &role_name)],
        )))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "delete-role-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        "delete-role-confirm",
                        t("space:actions.deleteRole"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| on_confirm(window, cx)),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
