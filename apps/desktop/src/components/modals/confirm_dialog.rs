use gpui::{App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::modals::logout_other_sessions_confirm::ConfirmHandler;
use crate::components::paper::{self, paper};

const CONFIRM_WIDTH: f32 = 420.0;
const CONFIRM_MAX_WIDTH_FRACTION: f32 = 0.9;
const CONFIRM_RADIUS: f32 = 12.0;
const CONFIRM_ELEVATION: i8 = 1;
const CONFIRM_ELEVATION_EMBOSSED: i8 = 5;

pub struct ConfirmDialogProps {
    pub id: &'static str,
    pub title: SharedString,
    pub body: SharedString,
    pub confirm_label: SharedString,
    pub cancel_label: SharedString,
    pub pending: bool,
    pub body_opacity: f32,
    pub confirm_color: Color,
    pub confirm_loading: bool,
    pub on_close: ModalCloseHandler,
    pub on_confirm: ConfirmHandler,
}

pub fn confirm_dialog(props: ConfirmDialogProps, window: &Window, cx: &App) -> Modal {
    let ConfirmDialogProps {
        id,
        title,
        body,
        confirm_label,
        cancel_label,
        pending,
        body_opacity,
        confirm_color,
        confirm_loading,
        on_close,
        on_confirm,
    } = props;
    let width =
        CONFIRM_WIDTH.min(f32::from(window.viewport_size().width) * CONFIRM_MAX_WIDTH_FRACTION);
    let cancel = on_close.clone();
    Modal::new(
        id,
        on_close,
        paper(
            PaperProps {
                elevation: paper::embossed(CONFIRM_ELEVATION_EMBOSSED, CONFIRM_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(CONFIRM_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(title),
        )
        .child(
            div()
                .mb(theme_spacing(2.5))
                .opacity(body_opacity)
                .child(body),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        SharedString::from(format!("{id}-cancel")),
                        cancel_label,
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("{id}-confirm")),
                        confirm_label,
                        ButtonProps {
                            color: confirm_color.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending && !confirm_loading,
                            loading: confirm_loading && pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| on_confirm(window, cx)),
                ),
        ),
    )
    .show_close_button(false)
}
