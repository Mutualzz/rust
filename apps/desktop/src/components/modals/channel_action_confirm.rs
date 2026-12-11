use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::channel::channel_name::{ChannelNameInTextLook, channel_name_in_text};
use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_WIDTH_FRACTION: f32 = 0.25;
const CATEGORY_PADDING: f32 = 16.0;

pub type DeleteAction = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub struct ChannelDeleteProps {
    pub channel_name: String,
    pub pending: bool,
    pub on_delete: DeleteAction,
    pub on_close: ModalCloseHandler,
}

fn card(window: &Window, cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded(px(MODAL_RADIUS))
    .w(px(
        f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION
    ))
}

pub fn channel_action_confirm(
    props: ChannelDeleteProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let cancel = props.on_close.clone();
    let delete = props.on_delete.clone();
    let primary = cx.theme().typography.colors.primary;
    let body = channel_name_in_text(
        "delete-channel-confirm-body",
        |name| t_args("space:channels.delete.body", &[("name", &name)]),
        &props.channel_name,
        ChannelNameInTextLook {
            level: Some(TypographyLevel::BodyMd),
            text_color: primary,
            bold: false,
        },
        window,
        cx,
    );
    let lg = |id: &'static str, label: &str, color: Color, disabled: bool| {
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
        "delete-channel-confirm",
        props.on_close.clone(),
        card(window, cx)
            .p(theme_spacing(5.0))
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .mb(theme_spacing(2.0))
                    .child(t("space:channels.delete.title")),
            )
            .child(div().mb(theme_spacing(2.5)).child(body))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .child(
                        lg(
                            "delete-channel-cancel",
                            &t("common:cancel"),
                            Color::Neutral,
                            false,
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                    .child(
                        lg(
                            "delete-channel-confirm-button",
                            &t("space:channels.delete.title"),
                            Color::Danger,
                            props.pending,
                        )
                        .on_click(move |_event, window, cx| delete(false, window, cx)),
                    ),
            ),
    )
    .show_close_button(false)
    .into_any_element()
}

pub fn category_delete_modal(
    props: ChannelDeleteProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let cancel = props.on_close.clone();
    let primary = cx.theme().typography.colors.primary;
    let title = channel_name_in_text(
        "delete-category-confirm-title",
        |name| t_args("space:channels.deleteCategory.title", &[("name", &name)]),
        &props.channel_name,
        ChannelNameInTextLook {
            level: Some(TypographyLevel::H6),
            text_color: primary,
            bold: false,
        },
        window,
        cx,
    );
    let delete_parent = props.on_delete.clone();
    let delete_all = props.on_delete.clone();
    let button = |id: &'static str, label: &str, variant: Variant, color: Color| {
        Button::new(
            SharedString::from(id),
            label,
            ButtonProps {
                variant,
                color: color.into(),
                disabled: props.pending,
                ..ButtonProps::default()
            },
        )
    };
    Modal::new(
        "delete-category-confirm",
        props.on_close.clone(),
        card(window, cx)
            .items_center()
            .justify_center()
            .gap(theme_spacing(5.0))
            .p(px(CATEGORY_PADDING))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .mt(theme_spacing(10.0))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .gap(theme_spacing(2.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(theme_spacing(2.5))
                            .child(
                                button(
                                    "delete-category-only",
                                    &t("space:channels.deleteCategory.categoryOnly"),
                                    Variant::Solid,
                                    Color::Danger,
                                )
                                .on_click(
                                    move |_event, window, cx| delete_parent(true, window, cx),
                                ),
                            )
                            .child(
                                button(
                                    "delete-category-all",
                                    &t("space:channels.deleteCategory.categoryAndChannels"),
                                    Variant::Soft,
                                    Color::Danger,
                                )
                                .on_click(move |_event, window, cx| delete_all(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new(
                            "delete-category-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                variant: Variant::Solid,
                                color: Color::Success.into(),
                                full_width: true,
                                disabled: props.pending,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    ),
            ),
    )
    .show_close_button(false)
    .into_any_element()
}
