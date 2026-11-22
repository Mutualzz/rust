use gpui::{App, Entity, Window, div, prelude::*, px, white};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

use crate::components::icon_button;
use crate::routes::authenticated::ChatView;

const BADGE_OFFSET: f32 = -4.0;
const BADGE_SIZE: f32 = 16.0;
const BADGE_PADDING_INLINE: f32 = 4.0;
const BADGE_FONT_SIZE: f32 = 10.0;
const BADGE_LIMIT: usize = 99;

#[derive(IntoElement)]
pub struct NotificationCenterButton {
    chat_view: Entity<ChatView>,
}

impl NotificationCenterButton {
    pub fn new(chat_view: Entity<ChatView>) -> Self {
        Self { chat_view }
    }
}

impl RenderOnce for NotificationCenterButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let total_count = self.chat_view.read(cx).inbox_count(cx);
        let danger = cx.theme().colors.danger;
        let bounds_cell = self.chat_view.read(cx).inbox_trigger_bounds.clone();
        let popover = self
            .chat_view
            .update(cx, |chat, cx| chat.inbox_popover(window, cx));
        let toggle_chat = self.chat_view.downgrade();

        div()
            .occlude()
            .relative()
            .flex()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                bounds_cell.set(children_bounds.first().copied());
            })
            .child(
                IconButton::new(
                    "notification-center",
                    Icon::new(IconName::Tray).weight(if total_count > 0 {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    }),
                    IconButtonProps {
                        padding: px(4.0),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(move |_event, window, cx| {
                    let _ = toggle_chat.update(cx, |chat, cx| chat.toggle_inbox(window, cx));
                }),
            )
            .children(popover)
            .when(total_count > 0, |trigger| {
                trigger.child(
                    div()
                        .absolute()
                        .top(px(BADGE_OFFSET))
                        .right(px(BADGE_OFFSET))
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(px(BADGE_SIZE))
                        .h(px(BADGE_SIZE))
                        .px(px(BADGE_PADDING_INLINE))
                        .rounded_full()
                        .bg(danger)
                        .child(
                            div()
                                .typography(TypographyLevel::LabelXs)
                                .text_size(px(BADGE_FONT_SIZE))
                                .text_color(white())
                                .child(if total_count > BADGE_LIMIT {
                                    "99+".to_owned()
                                } else {
                                    total_count.to_string()
                                }),
                        ),
                )
            })
    }
}
