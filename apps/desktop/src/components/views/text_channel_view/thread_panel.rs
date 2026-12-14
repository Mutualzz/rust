use gpui::{AnyElement, App, Context, FontWeight, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::threads::{MessageThreadAction, message_thread_action, thread_label_key};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, IconButton, IconButtonProps, StyledTypography, Tooltip, icon_slot,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use super::MessagePane;
use crate::components::icon_button;

const HEADER_ICON_SIZE: f32 = 18.0;
const BADGE_ICON_SIZE: f32 = 16.0;
const BADGE_OPACITY: f32 = 0.7;

impl MessagePane {
    pub(crate) fn set_thread_panel(&mut self, in_thread_panel: bool) {
        self.in_thread_panel = in_thread_panel;
    }

    pub(super) fn message_thread_action(
        &self,
        message_id: &str,
        cx: &App,
    ) -> Option<MessageThreadAction> {
        let message = self
            .messages
            .messages()
            .iter()
            .find(|message| message.id == message_id)?;
        message_thread_action(self.client_state.read(cx), message)
    }

    pub(crate) fn run_thread_action(
        &mut self,
        message_id: &str,
        action: &MessageThreadAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            MessageThreadAction::Open(thread_id) => {
                crate::routes::authenticated::open_thread_panel(thread_id.clone(), window, cx);
            }
            MessageThreadAction::Create { parent_id } => {
                let content = self
                    .messages
                    .messages()
                    .iter()
                    .find(|message| message.id == message_id)
                    .and_then(|message| message.content.clone());
                crate::routes::authenticated::open_create_thread(
                    parent_id.clone(),
                    Some((message_id.to_owned(), content)),
                    window,
                    cx,
                );
            }
        }
    }

    pub(super) fn thread_panel_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.client_state.read(cx);
        let thread = state.channels.get(&self.channel_id);
        let is_private = thread.is_some_and(|thread| thread.is_private_thread());
        let locked = thread.is_some_and(|thread| thread.thread_locked());
        let archived = thread.is_some_and(|thread| thread.thread_archived());
        let joined = thread.is_some_and(|thread| thread.thread_joined());
        let has_space = thread.is_some_and(|thread| thread.space_id.is_some());
        let name = thread
            .and_then(|thread| thread.name.clone())
            .unwrap_or_default();
        let is_forum_post = state.is_forum_post(&self.channel_id);
        let is_pinned_post = thread.is_some_and(|thread| thread.is_pinned_post());
        let applied_tag_ids: Vec<String> = thread
            .map(|thread| thread.applied_tag_ids().to_vec())
            .unwrap_or_default();
        let parent_id = thread.and_then(|thread| thread.parent_id.clone());
        let label = |key: &str| t(&thread_label_key(is_forum_post, key));
        let tag_row = parent_id
            .filter(|_parent_id| is_forum_post && !applied_tag_ids.is_empty())
            .and_then(|parent_id| crate::stores::forum_queries::forum(&parent_id, cx))
            .and_then(|forum| {
                crate::components::forum::forum_tags::forum_applied_tags(
                    "thread-panel",
                    &forum.tags,
                    &applied_tag_ids,
                    state,
                    &self.rest,
                    cx,
                )
            });
        let joining = crate::routes::authenticated::thread_action_pending(&self.channel_id, cx);
        let thread_id = self.channel_id.clone();
        let small_icon_button = || IconButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..icon_button::default_props(cx)
        };
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .gap(theme_spacing(1.25))
            .px(theme_spacing(2.5))
            .py(theme_spacing(1.75))
            .child(icon_slot(
                HEADER_ICON_SIZE,
                Icon::new(if is_private {
                    IconName::LockKey
                } else if is_pinned_post {
                    IconName::PushPin
                } else if is_forum_post {
                    IconName::ChatTeardropText
                } else {
                    IconName::ChatsCircle
                })
                .weight(Weight::Fill),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typography(TypographyLevel::LabelSm)
                    .font_weight(FontWeight::BOLD)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(name),
            )
            .when(locked, |header| {
                header.child(
                    Tooltip::new(
                        "thread-panel-locked",
                        crate::components::tooltip::props(t("chat:threads.lockedBadge")),
                    )
                    .child(div().opacity(BADGE_OPACITY).child(icon_slot(
                        BADGE_ICON_SIZE,
                        Icon::new(IconName::LockSimple).weight(Weight::Fill),
                    ))),
                )
            })
            .when(archived, |header| {
                header.child(
                    Tooltip::new(
                        "thread-panel-archived",
                        crate::components::tooltip::props(t("chat:threads.archived")),
                    )
                    .child(div().opacity(BADGE_OPACITY).child(icon_slot(
                        BADGE_ICON_SIZE,
                        Icon::new(IconName::Archive).weight(Weight::Fill),
                    ))),
                )
            })
            .when(!joined && !is_private, |header| {
                let join_thread_id = thread_id.clone();
                header.child(
                    Button::new(
                        "thread-panel-join",
                        t("chat:threads.join"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            loading: joining,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        crate::routes::authenticated::join_thread(join_thread_id.clone(), cx);
                    }),
                )
            })
            .child({
                let menu_thread_id = thread_id.clone();
                Tooltip::new(
                    "thread-panel-menu-tooltip",
                    crate::components::tooltip::props(label("settings")),
                )
                .child(
                    IconButton::new(
                        "thread-panel-menu",
                        Icon::new(IconName::DotsThree).weight(Weight::Bold),
                        small_icon_button(),
                    )
                    .aria_label(label("settings"))
                    .on_click(move |event, window, cx| {
                        crate::routes::authenticated::open_thread_menu(
                            menu_thread_id.clone(),
                            event.position(),
                            window,
                            cx,
                        );
                    }),
                )
            })
            .when(has_space, |header| {
                let full_thread_id = thread_id.clone();
                header.child(
                    Tooltip::new(
                        "thread-panel-full-view-tooltip",
                        crate::components::tooltip::props(t("chat:threads.openFullView")),
                    )
                    .child(
                        IconButton::new(
                            "thread-panel-full-view",
                            Icon::new(IconName::ArrowsOutSimple).weight(Weight::Bold),
                            small_icon_button(),
                        )
                        .aria_label(t("chat:threads.openFullView"))
                        .on_click(move |_event, window, cx| {
                            crate::routes::authenticated::open_thread_full_view(
                                full_thread_id.clone(),
                                window,
                                cx,
                            );
                        }),
                    ),
                )
            })
            .child(
                Tooltip::new(
                    "thread-panel-close-tooltip",
                    crate::components::tooltip::props(label("close")),
                )
                .child(
                    IconButton::new(
                        "thread-panel-close",
                        Icon::new(IconName::X).weight(Weight::Bold),
                        small_icon_button(),
                    )
                    .aria_label(label("close"))
                    .on_click(|_event, _window, cx| {
                        crate::routes::authenticated::close_thread_panel(cx);
                    }),
                ),
            );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(header)
            .when_some(tag_row, |column, tags| {
                column.child(
                    div()
                        .flex_none()
                        .px(theme_spacing(2.5))
                        .pb(theme_spacing(1.5))
                        .child(tags),
                )
            })
            .into_any_element()
    }
}
