use gpui::{App, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip};
use mutualzz_ui_core::{SizeValue, TypographyLevel, theme_spacing};

use crate::components::dm_channel::dm_channel_item::{
    DmChannelEntry, DmClickHandler, dm_channel_item,
};
use crate::components::icon_button;

const NEW_MESSAGE_ICON_SIZE: f32 = 12.0;

pub fn dm_channel_list(
    entries: Vec<DmChannelEntry>,
    rest: &RestClient,
    on_open: DmClickHandler,
    on_new_message: mutualzz_ui::ModalCloseHandler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let secondary = cx.theme().typography.colors.secondary;
    let is_empty = entries.is_empty();
    let mut items = Vec::new();
    for entry in entries {
        items.push(dm_channel_item(entry, rest, on_open.clone(), window, cx).into_any_element());
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(theme_spacing(2.5))
                .pt(theme_spacing(1.5))
                .pb(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .child(t("chat:dm.title")),
                )
                .child(
                    Tooltip::new(
                        "dm-new-message-tooltip",
                        crate::components::tooltip::props(t("chat:dm.newMessage")),
                    )
                    .child(
                        IconButton::new(
                            "dm-new-message",
                            Icon::new(IconName::Plus),
                            IconButtonProps {
                                size: SizeValue::Pixels(NEW_MESSAGE_ICON_SIZE),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(move |_event, window, cx| on_new_message(window, cx)),
                    ),
                ),
        )
        .child(
            div()
                .id("dm-channel-list")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(theme_spacing(0.5))
                .px(theme_spacing(1.5))
                .pb(theme_spacing(2.0))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .when(is_empty, |list| {
                    list.child(
                        div()
                            .mt(theme_spacing(2.0))
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .text_center()
                            .child(t("chat:dm.empty")),
                    )
                })
                .children(items),
        )
}
