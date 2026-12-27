use mutualzz_i18n::{t, t_args, t_count};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, FontWeight, Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{ActiveTheme, DividerProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::ChatView;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name, channel_name_plain};
use crate::components::notification_center::channel_inbox_items::{
    InboxChannelEntry, InboxChannelIcon, inbox_channel_item,
};
use crate::components::notification_center::for_you_tab::{
    ForYouData, ForYouHandlers, NotificationLeading, NotificationRow, for_you_tab,
};
use crate::components::notification_center::inbox_parts::{
    INBOX_WIDTH, InboxAction, InboxTab, inbox_empty_state, inbox_tab_button, mark_as_read_button,
    popover_surface,
};
use crate::stores::inbox_store;

const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_VIEWPORT_MARGIN: f32 = 16.0;
const POPOVER_MAX_HEIGHT: f32 = 760.0;
const POPOVER_MAX_HEIGHT_FRACTION: f32 = 0.8;
const POPOVER_RADIUS: f32 = 12.0;
const POPOVER_PRIORITY: usize = 3;
const HEADER_ICON_SIZE: f32 = 22.0;
const CARD_ICON_SIZE: f32 = 32.0;
const GROUP_AVATAR_SIZE: f32 = 36.0;
const DIVIDER_OPACITY: f32 = 0.5;
const REOPEN_GUARD: Duration = Duration::from_millis(250);
pub(super) const BOOKMARKS_QUERY: &str = "bookmarks";
const UNREAD_DOT_SIZE: f32 = 8.0;
const FILTER_ICON_SIZE: f32 = 14.0;
const FILTER_PADDING: f32 = 6.0;
const FILTER_MENU_OFFSET: f32 = 6.0;
const FILTER_MENU_PRIORITY: usize = 4;

const SCHEDULED_PREVIEW_MAX_UNITS: usize = 280;

#[derive(Clone)]
pub(super) enum InboxModal {
    Reschedule(String),
    EditScheduled(String),
}

struct InboxOpener(gpui::WeakEntity<ChatView>);

impl gpui::Global for InboxOpener {}

pub(super) fn install_inbox_opener(chat: gpui::WeakEntity<ChatView>, cx: &mut gpui::App) {
    cx.set_global(InboxOpener(chat));
}

pub fn open_inbox(tab: InboxTab, window: &mut Window, cx: &mut gpui::App) {
    let Some(chat) = cx
        .try_global::<InboxOpener>()
        .and_then(|opener| opener.0.upgrade())
    else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.inbox_open = true;
        window.focus(&chat.inbox_focus, cx);
        chat.select_inbox_tab(tab, cx);
    });
}

fn truncate_preview(content: &str) -> String {
    if content.encode_utf16().count() <= SCHEDULED_PREVIEW_MAX_UNITS {
        return content.to_owned();
    }
    let mut units = 0;
    let cut: String = content
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= SCHEDULED_PREVIEW_MAX_UNITS
        })
        .collect();
    format!("{cut}…")
}

fn snowflake_number(id: &str) -> u64 {
    id.parse().unwrap_or_default()
}
pub(super) const REMINDERS_QUERY: &str = "reminders";
const LIST_STALE_TIME: Duration = Duration::from_secs(30);
const MAX_BOOKMARKS: usize = 25;
const MAX_REMINDERS: usize = 25;

fn list_query<T>(
    opcode: mutualzz_protocol::Opcode,
    field: &'static str,
    fallback: String,
    cx: &mut gpui::App,
) -> gpui::Task<anyhow::Result<T>>
where
    T: serde::de::DeserializeOwned + Send + 'static,
{
    let request = crate::stores::gateway_requests::request(opcode, serde_json::json!({}), cx);
    cx.spawn(async move |_cx| {
        let ack = request.await.map_err(|message| {
            anyhow::anyhow!(if message.is_empty() {
                fallback
            } else {
                message
            })
        })?;
        Ok(serde_json::from_value(
            ack.get(field).cloned().unwrap_or_default(),
        )?)
    })
}

fn group_dm_title(recipients: &[User]) -> String {
    let names: Vec<&str> = recipients
        .iter()
        .map(User::display_name)
        .filter(|name| !name.is_empty())
        .collect();
    match names.len() {
        0 => t("common:notifications.groupDmChannel").to_owned(),
        1 | 2 => names.join(", "),
        count => format!("{}, +{}", names[..2].join(", "), count - 2),
    }
}

impl ChatView {
    pub(crate) fn inbox_tab_counts(&self, cx: &gpui::App) -> (usize, usize) {
        let state = self.state.read(cx);
        let for_you =
            state.incoming_requests().len() + state.inbox.notifications.unread_count as usize;
        let unreads = state.unread_direct_message_count() + state.mentioned_channel_count();
        (for_you, unreads)
    }

    pub(crate) fn toggle_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inbox_open {
            self.close_inbox(cx);
            return;
        }
        if self
            .inbox_closed_at
            .is_some_and(|closed_at| closed_at.elapsed() < REOPEN_GUARD)
        {
            return;
        }
        self.inbox_open = true;
        window.focus(&self.inbox_focus, cx);
        self.select_inbox_tab(self.inbox_tab, cx);
    }

    fn close_inbox(&mut self, cx: &mut Context<Self>) {
        if !self.inbox_open {
            return;
        }
        self.inbox_open = false;
        self.inbox_closed_at = Some(Instant::now());
        cx.notify();
    }

    fn select_inbox_tab(&mut self, tab: InboxTab, cx: &mut Context<Self>) {
        self.inbox_tab = tab;
        self.ensure_inbox_query(cx);
        if tab == InboxTab::ForYou {
            let notifications = &self.state.read(cx).inbox.notifications;
            self.inbox_new_notification_ids = notifications
                .all()
                .into_iter()
                .filter(|notification| notification.read_at.is_none())
                .map(|notification| notification.id.clone())
                .collect();
            if !notifications.loaded {
                inbox_store::load_notifications(&self.state, cx);
            }
            inbox_store::mark_all_notifications_read(&self.state, cx);
        }
        cx.notify();
    }

    pub(crate) fn ensure_inbox_query(&self, cx: &mut Context<Self>) {
        if !self.inbox_open {
            return;
        }
        let options = mutualzz_client::query::QueryOptions {
            stale_time: LIST_STALE_TIME,
            ..mutualzz_client::query::QueryOptions::default()
        };
        let inbox = &self.state.read(cx).inbox;
        match self.inbox_tab {
            InboxTab::Mentions => {
                let key = self.mentions_key();
                let should_load = self
                    .state
                    .update(cx, |state, _cx| state.mention_inbox.begin_first_page(&key));
                if should_load {
                    self.request_mentions(key, None, cx);
                }
            }
            InboxTab::Scheduled => {
                let rest = self.rest.clone();
                crate::stores::post_store::ensure_scheduled_posts(&rest, cx);
            }
            InboxTab::Bookmarks if inbox.bookmarks.size() > 0 => {
                crate::stores::query_client::ensure_task(
                    &mutualzz_client::query::QueryKey::new([BOOKMARKS_QUERY]),
                    options,
                    |cx| {
                        list_query::<Vec<mutualzz_protocol::BookmarkWithMessage>>(
                            mutualzz_protocol::Opcode::BookmarkList,
                            "bookmarks",
                            t("common:notifications.loadBookmarksFailed"),
                            cx,
                        )
                    },
                    cx,
                );
            }
            InboxTab::Reminders if inbox.reminders.size() > 0 => {
                crate::stores::query_client::ensure_task(
                    &mutualzz_client::query::QueryKey::new([REMINDERS_QUERY]),
                    options,
                    |cx| {
                        list_query::<Vec<mutualzz_protocol::ReminderWithMessage>>(
                            mutualzz_protocol::Opcode::ReminderList,
                            "reminders",
                            t("common:notifications.loadRemindersFailed"),
                            cx,
                        )
                    },
                    cx,
                );
            }
            _ => {}
        }
    }

    fn mentions_key(&self) -> mutualzz_client::inbox_mentions::MentionsKey {
        let active_space_id = match &self.selected_section {
            super::Section::Space(space_id) => Some(space_id.as_str()),
            super::Section::DirectMessages | super::Section::SpacesList => None,
        };
        mutualzz_client::inbox_mentions::MentionsKey::new(&self.mention_filters, active_space_id)
    }

    fn request_mentions(
        &self,
        key: mutualzz_client::inbox_mentions::MentionsKey,
        before: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let mut fields = serde_json::json!({
            "includeEveryone": key.include_everyone,
            "includeRoles": key.include_roles,
        });
        if let Some(before) = before {
            fields["before"] = serde_json::Value::String(before);
        }
        if let Some(space_id) = &key.space_id {
            fields["spaceId"] = serde_json::Value::String(space_id.clone());
        }
        let state = self.state.clone();
        cx.spawn(async move |_chat, cx| {
            let mut failed_attempts = 0;
            let result = loop {
                let request = cx.update(|cx| {
                    crate::stores::gateway_requests::request(
                        mutualzz_protocol::Opcode::MentionList,
                        fields.clone(),
                        cx,
                    )
                });
                let result = request.await;
                if result.is_ok()
                    || failed_attempts >= mutualzz_client::query::QueryOptions::default().retry
                {
                    break result;
                }
                failed_attempts += 1;
                cx.background_executor()
                    .timer(mutualzz_client::query::retry_delay(failed_attempts))
                    .await;
            };
            cx.update(|cx| {
                state.update(cx, |state, cx| {
                    let page =
                        result
                            .ok()
                            .map(|ack| mutualzz_client::inbox_mentions::MentionsPage {
                                messages: ack
                                    .get("messages")
                                    .cloned()
                                    .and_then(|messages| serde_json::from_value(messages).ok())
                                    .unwrap_or_default(),
                                has_more: ack
                                    .get("hasMore")
                                    .and_then(serde_json::Value::as_bool)
                                    .unwrap_or(false),
                                next_before: ack
                                    .get("nextBefore")
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::to_owned),
                            });
                    state.mention_inbox.finish_page(&key, page);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn load_next_mentions(&mut self, cx: &mut Context<Self>) {
        let key = self.mentions_key();
        let before = self
            .state
            .update(cx, |state, _cx| state.mention_inbox.begin_next_page(&key));
        if let Some(before) = before {
            self.request_mentions(key, Some(before), cx);
        }
    }

    fn dismiss_mention(&mut self, message_id: String, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.mention_inbox.remove(&message_id);
            cx.notify();
        });
        crate::stores::gateway_requests::request(
            mutualzz_protocol::Opcode::MentionDismiss,
            serde_json::json!({ "messageId": message_id }),
            cx,
        )
        .detach();
    }

    fn clear_all_mentions(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.mention_inbox.clear_all();
            cx.notify();
        });
        crate::stores::gateway_requests::request(
            mutualzz_protocol::Opcode::MentionClearAll,
            serde_json::json!({}),
            cx,
        )
        .detach();
    }

    fn update_mention_filters(
        &mut self,
        change: impl FnOnce(&mut mutualzz_client::inbox_mentions::MentionFilters),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.mention_filters);
        crate::stores::persisted::save(
            crate::stores::inbox_store::MENTION_FILTERS_FILE,
            &self.mention_filters,
        );
        self.ensure_inbox_query(cx);
        cx.notify();
    }

    fn mention_filter_button(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let highlighted = self.mention_filters_open || !self.mention_filters.is_default();
        let anchor = self.mention_filter_anchor.clone();
        let toggle = self.inbox_action(cx, |chat, _window, cx| {
            chat.mention_filters_open = !chat.mention_filters_open;
            cx.notify();
        });
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                anchor.set(children_bounds.first().copied());
            })
            .child(
                mutualzz_ui::Tooltip::new(
                    "inbox-mention-filter-tooltip",
                    crate::components::tooltip::props(t("common:notifications.filterTitle")),
                )
                .child(
                    mutualzz_ui::IconButton::new(
                        "inbox-mention-filter",
                        Icon::new(IconName::SlidersHorizontal).weight(Weight::Bold),
                        mutualzz_ui::IconButtonProps {
                            variant: if highlighted {
                                mutualzz_ui_core::Variant::Solid
                            } else {
                                mutualzz_ui_core::Variant::Soft
                            },
                            color: mutualzz_ui::ButtonColor::from(if highlighted {
                                mutualzz_ui_core::Color::Primary
                            } else {
                                mutualzz_ui_core::Color::Neutral
                            }),
                            size: mutualzz_ui_core::SizeValue::Pixels(FILTER_ICON_SIZE),
                            padding: px(FILTER_PADDING),
                            ..crate::components::icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        cx.stop_propagation();
                        toggle(window, cx);
                    }),
                ),
            )
            .into_any_element()
    }

    fn mention_filter_menu_element(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::components::notification_center::mention_filter_menu::{
            MENU_WIDTH, MentionFilterRow, mention_filter_menu,
        };
        if !self.mention_filters_open || self.inbox_tab != InboxTab::Mentions {
            return None;
        }
        let anchor = self.mention_filter_anchor.get()?;
        let filters = self.mention_filters;
        let active_space_name = match &self.selected_section {
            super::Section::Space(space_id) => self
                .state
                .read(cx)
                .spaces
                .iter()
                .find(|space| &space.id == space_id)
                .map(|space| space.name.clone()),
            super::Section::DirectMessages | super::Section::SpacesList => None,
        };
        let mut rows = vec![
            MentionFilterRow {
                key: "everyone",
                label: t("common:notifications.filterEveryone").to_owned(),
                checked: filters.include_everyone,
                on_toggle: self.inbox_action(cx, |chat, _window, cx| {
                    chat.update_mention_filters(
                        |filters| filters.include_everyone = !filters.include_everyone,
                        cx,
                    )
                }),
            },
            MentionFilterRow {
                key: "roles",
                label: t("common:notifications.filterRoles").to_owned(),
                checked: filters.include_roles,
                on_toggle: self.inbox_action(cx, |chat, _window, cx| {
                    chat.update_mention_filters(
                        |filters| filters.include_roles = !filters.include_roles,
                        cx,
                    )
                }),
            },
        ];
        if let Some(space_name) = active_space_name {
            rows.push(MentionFilterRow {
                key: "space",
                label: t_args(
                    "common:notifications.filterThisSpace",
                    &[("space", &space_name)],
                ),
                checked: !filters.all_spaces,
                on_toggle: self.inbox_action(cx, |chat, _window, cx| {
                    chat.update_mention_filters(
                        |filters| filters.all_spaces = !filters.all_spaces,
                        cx,
                    )
                }),
            });
        }
        let close_chat = cx.weak_entity();
        let anchor_cell = self.mention_filter_anchor.clone();
        let menu = mention_filter_menu(
            rows,
            Rc::new(move |position, _window, cx| {
                if anchor_cell
                    .get()
                    .is_some_and(|bounds| bounds.contains(&position))
                {
                    return;
                }
                let _ = close_chat.update(cx, |chat, cx| {
                    chat.mention_filters_open = false;
                    cx.notify();
                });
            }),
            cx,
        );
        Some(
            deferred(
                anchored()
                    .position(point(
                        anchor.right() - px(MENU_WIDTH),
                        anchor.bottom() + px(FILTER_MENU_OFFSET),
                    ))
                    .snap_to_window()
                    .child(menu),
            )
            .with_priority(FILTER_MENU_PRIORITY)
            .into_any_element(),
        )
    }

    fn mentions_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let key = self.mentions_key();
        let feed = self.state.read(cx).mention_inbox.feed(&key).cloned();
        let Some(feed) = feed.filter(|feed| !feed.loading) else {
            return crate::components::skeletons::inbox_skeleton::inbox_list_skeleton(
                mutualzz_i18n::t("common:notifications.loading"),
                cx,
            );
        };
        let messages: Vec<mutualzz_protocol::Message> = feed.messages().cloned().collect();
        if messages.is_empty() && feed.next_before().is_none() {
            return inbox_empty_state(
                IconName::At,
                &t("common:notifications.emptyMentionsTitle"),
                &t("common:notifications.emptyMentionsDescription"),
                cx,
            );
        }
        let message_refs: Vec<&mutualzz_protocol::Message> = messages.iter().collect();
        let handlers = self.preview_handlers(&message_refs, cx);
        let primary = cx.theme().colors.primary;
        let mut cards = Vec::new();
        for message in &messages {
            let (icon, title, subtitle) = self.channel_card_header(&message.channel_id, cx);
            let title_node = self.channel_card_title_node(&message.channel_id, window, cx);
            let card_key = format!("inbox-mention-{}", message.id);
            let is_read = self
                .state
                .read(cx)
                .read_states
                .get(&message.channel_id)
                .and_then(|read_state| read_state.last_acked_id.as_deref())
                .is_some_and(|acked| snowflake_number(acked) >= snowflake_number(&message.id));
            let body = self.pinned_card(
                &card_key,
                &message.channel_id,
                message,
                &handlers,
                window,
                cx,
            );
            let dismiss_id = message.id.clone();
            let dismiss = mark_as_read_button(
                format!("{card_key}-dismiss"),
                Some(&t("common:notifications.removeMention")),
                false,
                self.inbox_action(cx, move |chat, _window, cx| {
                    chat.dismiss_mention(dismiss_id.clone(), cx)
                }),
                cx,
            );
            let mut actions = Vec::new();
            if !is_read {
                actions.push(
                    div()
                        .flex_none()
                        .size(px(UNREAD_DOT_SIZE))
                        .rounded_full()
                        .bg(primary)
                        .into_any_element(),
                );
            }
            actions.push(dismiss);
            cards.push(
                crate::components::notification_center::inbox_parts::inbox_card(
                    crate::components::notification_center::inbox_parts::InboxCardProps {
                        id: gpui::SharedString::from(card_key),
                        icon,
                        title,
                        title_node,
                        subtitle,
                        actions,
                        on_open: None,
                        body: Some(body),
                        flush: true,
                    },
                    cx,
                ),
            );
        }
        let sentinel = feed.next_before().is_some().then(|| {
            let load_chat = cx.weak_entity();
            div()
                .relative()
                .child(crate::components::skeletons::inbox_skeleton::inbox_card_skeleton(1, cx))
                .child(
                    gpui::canvas(
                        move |bounds, window, cx| {
                            if window.content_mask().bounds.intersects(&bounds) {
                                let load_chat = load_chat.clone();
                                cx.defer(move |cx| {
                                    let _ = load_chat
                                        .update(cx, |chat, cx| chat.load_next_mentions(cx));
                                });
                            }
                        },
                        |_bounds, _state, _window, _cx| {},
                    )
                    .absolute()
                    .inset_0(),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .children(cards)
            .children(sentinel)
            .into_any_element()
    }

    pub(super) fn inbox_modal_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.inbox_modal.clone()?;
        let close_chat = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_chat.update(cx, |chat, cx| {
                chat.inbox_modal = None;
                cx.notify();
            });
        });
        let done_chat = cx.weak_entity();
        let on_done: crate::components::modals::modal_form::FormDone = Rc::new(move |cx| {
            let _ = done_chat.update(cx, |chat, cx| {
                chat.inbox_modal = None;
                cx.notify();
            });
        });
        let state = self.state.clone();
        Some(match modal {
            InboxModal::Reschedule(id) => {
                let initial = self
                    .state
                    .read(cx)
                    .inbox
                    .scheduled_messages
                    .get(&id)
                    .and_then(|scheduled| {
                        chrono::DateTime::parse_from_rfc3339(&scheduled.scheduled_for).ok()
                    })
                    .map(|time| time.with_timezone(&chrono::Local));
                let edit_id = id.clone();
                crate::components::modals::pick_time_modal::pick_time_modal(
                    crate::components::modals::pick_time_modal::PickTimeModalProps {
                        id: gpui::SharedString::from(format!("reschedule-{id}")),
                        title: t("chat:scheduledMessages.rescheduleTitle").into(),
                        confirm_label: t("chat:scheduledMessages.reschedule").into(),
                        initial,
                        show_presets: true,
                        on_confirm: Rc::new(move |time, cx| {
                            inbox_store::edit_scheduled_message(
                                &state,
                                &edit_id,
                                None,
                                Some(mutualzz_client::datetime_local::iso_string(
                                    time.with_timezone(&chrono::Utc),
                                )),
                                cx,
                            )
                        }),
                        on_close,
                        on_done,
                    },
                    window,
                    cx,
                )
            }
            InboxModal::EditScheduled(id) => {
                let content = self
                    .state
                    .read(cx)
                    .inbox
                    .scheduled_messages
                    .get(&id)
                    .map(|scheduled| scheduled.content.clone().unwrap_or_default());
                let edit_id = id.clone();
                crate::components::modals::edit_scheduled_message_modal::edit_scheduled_message_modal(
                    crate::components::modals::edit_scheduled_message_modal::EditScheduledMessageProps {
                        id: gpui::SharedString::from(format!("edit-scheduled-{id}")),
                        content,
                        on_save: Rc::new(move |content, cx| {
                            inbox_store::edit_scheduled_message(
                                &state,
                                &edit_id,
                                Some(content),
                                None,
                                cx,
                            )
                        }),
                        on_close,
                        on_done,
                    },
                    window,
                    cx,
                )
            }
        })
    }

    fn scheduled_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scheduled: Vec<mutualzz_protocol::ScheduledMessage> = self
            .state
            .read(cx)
            .inbox
            .scheduled_messages
            .all()
            .into_iter()
            .cloned()
            .collect();
        let posts = crate::stores::post_store::scheduled_posts(cx);
        let has_nothing = scheduled.is_empty() && posts.is_empty();
        if has_nothing && crate::stores::post_store::scheduled_posts_loading(cx) {
            return crate::components::skeletons::inbox_skeleton::inbox_list_skeleton(
                mutualzz_i18n::t("common:notifications.loading"),
                cx,
            );
        }
        if has_nothing {
            return inbox_empty_state(
                IconName::PaperPlaneTilt,
                &t("common:notifications.emptyScheduledTitle"),
                &t("common:notifications.emptyScheduledDescription"),
                cx,
            );
        }
        let muted = cx.theme().typography.colors.muted;
        let section_label = |text: &str| {
            div()
                .typography(TypographyLevel::LabelXs)
                .text_color(muted)
                .font_weight(FontWeight::BOLD)
                .letter_spacing(gpui::px(0.4))
                .child(text.to_uppercase())
        };
        let mut message_cards = Vec::new();
        for scheduled_message in &scheduled {
            message_cards.push(self.scheduled_message_card(scheduled_message, window, cx));
        }
        let handlers = self.preview_handlers(&[], cx);
        let rest = self.rest.clone();
        let post_cards: Vec<AnyElement> = posts
            .iter()
            .map(|post| {
                crate::components::post::scheduled_post_card::scheduled_post_card(
                    post, &handlers, &rest, window, cx,
                )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .when(!message_cards.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(section_label(&t("chat:scheduledMessages.messages")))
                        .children(message_cards),
                )
            })
            .when(!post_cards.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(section_label(&t("chat:scheduledMessages.posts")))
                        .children(post_cards),
                )
            })
            .into_any_element()
    }

    fn scheduled_message_card(
        &self,
        scheduled: &mutualzz_protocol::ScheduledMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use mutualzz_protocol::ScheduledMessageStatus;
        let (icon, title, space_name) = self.channel_card_header(&scheduled.channel_id, cx);
        let title_node = self.channel_card_title_node(&scheduled.channel_id, window, cx);
        let is_failed = scheduled.status == ScheduledMessageStatus::Failed;
        let is_sending = scheduled.status == ScheduledMessageStatus::Sending;
        let status = if is_sending {
            t("chat:scheduledMessages.sending").to_owned()
        } else {
            let time = chrono::DateTime::parse_from_rfc3339(&scheduled.scheduled_for)
                .map(|time| {
                    mutualzz_client::date_format::format_date(
                        "ddd, MMM D · h:mm A",
                        &time.with_timezone(&chrono::Local),
                    )
                })
                .unwrap_or_default();
            t_args("chat:scheduledMessages.sendsAt", &[("time", &time)])
        };
        let subtitle = match space_name {
            Some(space_name) => format!("{space_name} · {status}"),
            None => status,
        };
        let muted = cx.theme().typography.colors.muted;
        let preview = scheduled
            .content
            .as_deref()
            .map(|content| {
                mutualzz_client::message_preview::plain_message_preview(
                    content,
                    self.state.read(cx),
                )
            })
            .filter(|content| !content.is_empty())
            .map(|content| truncate_preview(&content));
        let attachment_count = scheduled.attachments.len();
        let id = scheduled.id.clone();
        let action = |label: &str,
                      variant: mutualzz_ui_core::Variant,
                      color: mutualzz_ui_core::Color,
                      handler: InboxAction| {
            mutualzz_ui::Button::new(
                gpui::SharedString::from(format!("scheduled-{id}-{label}")),
                label,
                mutualzz_ui::ButtonProps {
                    size: mutualzz_ui_core::SizeValue::Size(mutualzz_ui_core::Size::Sm),
                    variant,
                    color: color.into(),
                    ..mutualzz_ui::ButtonProps::default()
                },
            )
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                handler(window, cx);
            })
        };
        let actions = (!is_sending).then(|| {
            let send_state = self.state.clone();
            let send_id = id.clone();
            let cancel_state = self.state.clone();
            let cancel_id = id.clone();
            let reschedule_id = id.clone();
            let edit_id = id.clone();
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.0))
                .pt(theme_spacing(0.5))
                .child(action(
                    &if is_failed {
                        t("chat:scheduledMessages.retry")
                    } else {
                        t("chat:scheduledMessages.sendNow")
                    },
                    mutualzz_ui_core::Variant::Soft,
                    mutualzz_ui_core::Color::Primary,
                    Rc::new(move |_window, cx| {
                        inbox_store::send_scheduled_now(&send_state, &send_id, cx)
                    }),
                ))
                .child(action(
                    &t("chat:scheduledMessages.reschedule"),
                    mutualzz_ui_core::Variant::Plain,
                    mutualzz_ui_core::Color::Primary,
                    self.inbox_action(cx, move |chat, _window, cx| {
                        chat.inbox_modal = Some(InboxModal::Reschedule(reschedule_id.clone()));
                        cx.notify();
                    }),
                ))
                .child(action(
                    &t("chat:scheduledMessages.editText"),
                    mutualzz_ui_core::Variant::Plain,
                    mutualzz_ui_core::Color::Primary,
                    self.inbox_action(cx, move |chat, _window, cx| {
                        chat.inbox_modal = Some(InboxModal::EditScheduled(edit_id.clone()));
                        cx.notify();
                    }),
                ))
                .child(action(
                    &t("common:cancel"),
                    mutualzz_ui_core::Variant::Plain,
                    mutualzz_ui_core::Color::Danger,
                    Rc::new(move |_window, cx| {
                        inbox_store::cancel_scheduled_message(&cancel_state, &cancel_id, cx)
                    }),
                ))
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .children(
                preview.map(|preview| div().typography(TypographyLevel::BodySm).child(preview)),
            )
            .when(attachment_count > 0, |body| {
                body.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(if attachment_count == 1 {
                            "1 attachment".to_owned()
                        } else {
                            t_count(
                                "chat:scheduledMessages.attachmentCount",
                                (attachment_count) as i64,
                                &[],
                            )
                        }),
                )
            })
            .when(is_failed, |body| {
                body.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::BOLD)
                        .child(t_args(
                            "chat:scheduledMessages.failed",
                            &[(
                                "reason",
                                &(scheduled.failure_reason.clone().unwrap_or_default()),
                            )],
                        )),
                )
            })
            .children(actions)
            .into_any_element();
        crate::components::notification_center::inbox_parts::inbox_card(
            crate::components::notification_center::inbox_parts::InboxCardProps {
                id: gpui::SharedString::from(format!("inbox-scheduled-{}", scheduled.id)),
                icon,
                title,
                title_node,
                subtitle: Some(subtitle),
                actions: Vec::new(),
                on_open: None,
                body: Some(body),
                flush: false,
            },
            cx,
        )
    }

    pub(super) fn inbox_image_viewer_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let attachment = self.inbox_image_viewer.as_ref()?;
        let close = cx.weak_entity();
        Some(
            crate::components::message::message_attachment::image_viewer(
                attachment,
                Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| {
                        chat.inbox_image_viewer = None;
                        cx.notify();
                    });
                }),
                window,
                cx,
            )
            .into_any_element(),
        )
    }

    pub(super) fn preview_handlers(
        &self,
        messages: &[&mutualzz_protocol::Message],
        cx: &mut Context<Self>,
    ) -> crate::components::message::message_preview_content::PreviewHandlers {
        use crate::components::message::message_attachment::AttachmentHandlers;
        use crate::components::message::message_preview_content::PreviewHandlers;
        use crate::components::space::coded_link_preview::CodedLinkProps;
        let state = self.state.read(cx);
        let users = messages
            .iter()
            .flat_map(|message| message.mentions.iter())
            .filter(|mention| mention.mention_type == "user")
            .filter_map(|mention| mention.id.as_ref())
            .filter_map(|user_id| {
                state
                    .users
                    .get(user_id)
                    .cloned()
                    .map(|user| (user_id.clone(), user))
            })
            .collect();
        let roles = state
            .spaces
            .iter()
            .flat_map(|space| space.roles.iter().flatten().cloned())
            .collect();
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let reveal_chat = cx.weak_entity();
        let attachment_reveal_chat = cx.weak_entity();
        let image_chat = cx.weak_entity();
        let favorite_chat = cx.weak_entity();
        let post_chat = cx.weak_entity();
        let link_chat = cx.weak_entity();
        let link_state = self.state.clone();
        let adding = self.inbox_adding_friend_codes.clone();
        PreviewHandlers {
            attachments: AttachmentHandlers {
                on_reveal: Rc::new(move |attachment, _window, cx| {
                    let attachment_id = attachment.id.clone();
                    let _ = attachment_reveal_chat.update(cx, |chat, cx| {
                        chat.inbox_revealed.insert(attachment_id);
                        cx.notify();
                    });
                }),
                on_open_image: Rc::new(move |attachment, _window, cx| {
                    let attachment = attachment.clone();
                    let _ = image_chat.update(cx, |chat, cx| {
                        chat.inbox_image_viewer = Some(attachment);
                        cx.notify();
                    });
                }),
            },
            revealed: self.inbox_revealed.clone(),
            on_reveal: Rc::new(move |key, cx| {
                let _ = reveal_chat.update(cx, |chat, cx| {
                    chat.inbox_revealed.insert(key);
                    cx.notify();
                });
            }),
            on_toggle_favorite: Rc::new(move |entry, _window, cx| {
                let current = crate::stores::account_settings_store::messages(cx)
                    .favorite_gifs
                    .clone();
                let next = mutualzz_client::toggle_favorite_gif(&current, &entry);
                let _ = favorite_chat.update(cx, |chat, cx| {
                    chat.handle_messages_action(
                        super::MessagesAction::Patch(mutualzz_protocol::MessagePreferencesPatch {
                            favorite_gifs: Some(next),
                            ..mutualzz_protocol::MessagePreferencesPatch::default()
                        }),
                        cx,
                    );
                });
            }),
            coded_link_props: Rc::new(move |link, cx| {
                let target_user_id = link
                    .user
                    .as_ref()
                    .or(link.inviter.as_ref())
                    .map(|user| user.id.clone());
                let relationship_type = target_user_id
                    .as_deref()
                    .and_then(|user_id| link_state.read(cx).relationship_type_with(user_id));
                let add_code = link.code.clone();
                let add_chat = link_chat.clone();
                let open_code = link.code.clone();
                let open_chat = link_chat.clone();
                CodedLinkProps {
                    current_user_id: current_user_id.clone(),
                    relationship_type,
                    adding_friend: adding.contains(&link.code),
                    on_add_friend: Rc::new(move |_window, cx| {
                        let code = add_code.clone();
                        let done_chat = add_chat.clone();
                        let done_code = code.clone();
                        let _ = add_chat.update(cx, |chat, cx| {
                            chat.inbox_adding_friend_codes.insert(code.clone());
                            cx.notify();
                            chat.accept_friend_invite(
                                code,
                                Box::new(move |_succeeded, cx| {
                                    let _ = done_chat.update(cx, |chat, cx| {
                                        chat.inbox_adding_friend_codes.remove(&done_code);
                                        cx.notify();
                                    });
                                }),
                                cx,
                            );
                        });
                    }),
                    on_open: Rc::new(move |_window, cx| {
                        let _ = open_chat.update(cx, |chat, cx| {
                            chat.open_invite(open_code.clone(), cx);
                        });
                    }),
                }
            }),
            on_open_post: Rc::new(move |post_id, window, cx| {
                let _ = post_chat.update(cx, |chat, cx| {
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::FeedPost(post_id),
                        window,
                        cx,
                    )
                });
            }),
            users,
            roles,
        }
    }

    fn channel_card_title_node(
        &self,
        channel_id: &str,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<AnyElement> {
        let name = {
            let state = self.state.read(cx);
            let channel = state.channels.get(channel_id)?;
            channel.space_id.as_ref()?;
            channel.name.clone()?
        };
        let primary_text = cx.theme().typography.colors.primary;
        Some(channel_name(
            &format!("inbox-card-title-{channel_id}"),
            &name,
            ChannelNameLook {
                level: Some(TypographyLevel::LabelSm),
                text_color: primary_text,
                hash: true,
            },
            window,
            cx,
        ))
    }

    fn channel_card_header(
        &self,
        channel_id: &str,
        cx: &gpui::App,
    ) -> (AnyElement, String, Option<String>) {
        let state = self.state.read(cx);
        let rest = &self.rest;
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let Some(channel) = state.channels.get(channel_id) else {
            return (div().into_any_element(), t("chat:unknown").to_owned(), None);
        };
        if let Some(space) = channel
            .space_id
            .as_ref()
            .and_then(|space_id| state.spaces.iter().find(|space| &space.id == space_id))
        {
            return (
                crate::components::space::space_icon::space_icon(
                    gpui::SharedString::from(format!("inbox-card-space-{channel_id}")),
                    &space.name,
                    rest.space_icon_url(space),
                    false,
                    CARD_ICON_SIZE,
                    cx,
                )
                .into_any_element(),
                format!(
                    "#{}",
                    channel_name_plain(channel.name.as_deref().unwrap_or_default())
                ),
                Some(space.name.clone()),
            );
        }
        let recipients: Vec<User> = channel
            .recipients
            .iter()
            .flatten()
            .filter(|user| Some(&user.id) != current_user_id.as_ref())
            .cloned()
            .collect();
        let icon = if channel.channel_type == ChannelType::Dm {
            crate::components::user::user_avatar::user_avatar(
                recipients.first(),
                rest,
                CARD_ICON_SIZE,
                false,
                cx,
            )
            .into_any_element()
        } else {
            crate::components::dm_channel::dm_group_avatar::dm_group_avatar(
                &recipients,
                GROUP_AVATAR_SIZE,
                rest,
                cx,
            )
        };
        (icon, self.channel_location_label(channel_id, cx), None)
    }

    pub(super) fn pinned_card(
        &self,
        key: &str,
        channel_id: &str,
        message: &mutualzz_protocol::Message,
        handlers: &crate::components::message::message_preview_content::PreviewHandlers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card_id = gpui::SharedString::from(format!("{key}-pin"));
        if let Some(on_show) = self.blocked_reveal(&card_id, message, window, cx) {
            return crate::components::channel::pinned_message_card::blocked_pinned_card(
                card_id, on_show,
            );
        }
        let state = self.state.read(cx);
        let space = state.channels.get(channel_id).and_then(|channel| {
            channel
                .space_id
                .as_ref()
                .and_then(|space_id| state.spaces.iter().find(|space| &space.id == space_id))
        });
        let author = message.author.clone();
        let member = author.as_ref().and_then(|author| {
            space
                .and_then(|space| space.members.as_ref())
                .and_then(|members| members.iter().find(|member| member.user_id == author.id))
        });
        let display_name = match author.as_ref() {
            Some(author) => member
                .and_then(|member| member.nickname.clone())
                .filter(|nickname| !nickname.is_empty())
                .or_else(|| author.global_name.clone().filter(|name| !name.is_empty()))
                .unwrap_or_else(|| author.username.clone()),
            None => t("chat:unknownUser").to_owned(),
        };
        let show_role_colors =
            crate::stores::account_settings_store::messages(cx).show_role_colors_in_messages;
        let role_color = space.and_then(|space| {
            let role_ids = member.map(|member| member.role_ids()).unwrap_or_default();
            mutualzz_client::highest_role(space, role_ids.iter().map(String::as_str))
                .and_then(|role| role.color.clone())
        });
        let accent = author.as_ref().and_then(|author| {
            state
                .users
                .get(&author.id)
                .and_then(|user| user.accent_color.clone())
                .or_else(|| author.accent_color.clone())
        });
        let author_color = author.as_ref().map(|_| {
            mutualzz_client::message_author_color(
                show_role_colors,
                role_color.as_deref(),
                accent.as_deref(),
            )
            .and_then(|color| mutualzz_ui_core::parse_color(&color))
            .unwrap_or(cx.theme().typography.colors.primary)
        });
        let created_label = chrono::DateTime::parse_from_rfc3339(&message.created_at)
            .map(|time| {
                mutualzz_client::date_format::format_date(
                    "M/D/YYYY h:mm A",
                    &time.with_timezone(&chrono::Local),
                )
            })
            .unwrap_or_default();
        let rest = self.rest.clone();
        let content = crate::components::message::message_preview_content::message_preview_content(
            key, message, handlers, &rest, window, cx,
        );
        let jump_channel = channel_id.to_owned();
        let jump_message = message.id.clone();
        let on_jump = self.inbox_action(cx, move |chat, window, cx| {
            chat.jump_to_message(&jump_channel, Some(jump_message.clone()), window, cx);
        });
        crate::components::channel::pinned_message_card::pinned_message_card(
            crate::components::channel::pinned_message_card::PinnedMessageCardProps {
                id: card_id,
                author,
                display_name,
                author_color,
                created_label,
                content,
                on_jump,
            },
            &rest,
            cx,
        )
    }

    fn bookmarks_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let size = self.state.read(cx).inbox.bookmarks.size();
        if size == 0 {
            return inbox_empty_state(
                IconName::BookmarkSimple,
                &t("common:notifications.emptyBookmarksTitle"),
                &t("common:notifications.emptyBookmarksDescription"),
                cx,
            );
        }
        let key = mutualzz_client::query::QueryKey::new([BOOKMARKS_QUERY]);
        let Some(data) = crate::stores::query_client::data::<
            Vec<mutualzz_protocol::BookmarkWithMessage>,
        >(&key, cx)
        .cloned() else {
            return crate::components::skeletons::inbox_skeleton::inbox_list_skeleton(
                mutualzz_i18n::t("common:notifications.loading"),
                cx,
            );
        };
        let bookmarks: Vec<mutualzz_protocol::BookmarkWithMessage> = {
            let inbox = &self.state.read(cx).inbox;
            data.into_iter()
                .filter(|bookmark| inbox.bookmarks.has(&bookmark.message_id))
                .collect()
        };
        let messages: Vec<&mutualzz_protocol::Message> =
            bookmarks.iter().map(|bookmark| &bookmark.message).collect();
        let handlers = self.preview_handlers(&messages, cx);
        let muted = cx.theme().typography.colors.muted;
        let mut cards = Vec::new();
        for bookmark in &bookmarks {
            let (icon, title, subtitle) = self.channel_card_header(&bookmark.channel_id, cx);
            let title_node = self.channel_card_title_node(&bookmark.channel_id, window, cx);
            let card_key = format!("inbox-bookmark-{}", bookmark.message_id);
            let body = self.pinned_card(
                &card_key,
                &bookmark.channel_id,
                &bookmark.message,
                &handlers,
                window,
                cx,
            );
            let toggle_state = self.state.clone();
            let toggle_id = bookmark.message_id.clone();
            let remove = crate::components::notification_center::inbox_parts::inbox_icon_action(
                format!("{card_key}-remove"),
                IconName::X,
                t("common:notifications.removeBookmark"),
                false,
                Rc::new(move |_window, cx| {
                    inbox_store::toggle_bookmark(&toggle_state, &toggle_id, cx).detach()
                }),
                cx,
            );
            cards.push(
                crate::components::notification_center::inbox_parts::inbox_card(
                    crate::components::notification_center::inbox_parts::InboxCardProps {
                        id: gpui::SharedString::from(card_key),
                        icon,
                        title,
                        title_node,
                        subtitle,
                        actions: vec![remove],
                        on_open: None,
                        body: Some(body),
                        flush: true,
                    },
                    cx,
                ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(muted)
                    .child(t_args(
                        "common:notifications.bookmarkCount",
                        &[("count", &size), ("max", &MAX_BOOKMARKS)],
                    )),
            )
            .children(cards)
            .into_any_element()
    }

    fn reminders_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let size = self.state.read(cx).inbox.reminders.size();
        if size == 0 {
            return inbox_empty_state(
                IconName::Alarm,
                &t("common:notifications.emptyRemindersTitle"),
                &t("common:notifications.emptyRemindersDescription"),
                cx,
            );
        }
        let key = mutualzz_client::query::QueryKey::new([REMINDERS_QUERY]);
        let Some(data) = crate::stores::query_client::data::<
            Vec<mutualzz_protocol::ReminderWithMessage>,
        >(&key, cx)
        .cloned() else {
            return crate::components::skeletons::inbox_skeleton::inbox_list_skeleton(
                mutualzz_i18n::t("common:notifications.loading"),
                cx,
            );
        };
        let messages_by_id: std::collections::HashMap<String, mutualzz_protocol::Message> = data
            .into_iter()
            .map(|reminder| (reminder.message_id, reminder.message))
            .collect();
        let reminders: Vec<mutualzz_protocol::MessageReminder> = self
            .state
            .read(cx)
            .inbox
            .reminders
            .all()
            .into_iter()
            .filter(|reminder| messages_by_id.contains_key(&reminder.message_id))
            .cloned()
            .collect();
        let messages: Vec<&mutualzz_protocol::Message> = messages_by_id.values().collect();
        let handlers = self.preview_handlers(&messages, cx);
        let muted = cx.theme().typography.colors.muted;
        let mut cards = Vec::new();
        for reminder in &reminders {
            let Some(message) = messages_by_id.get(&reminder.message_id) else {
                continue;
            };
            let (icon, title, _subtitle) = self.channel_card_header(&reminder.channel_id, cx);
            let title_node = self.channel_card_title_node(&reminder.channel_id, window, cx);
            let card_key = format!("inbox-reminder-{}", reminder.message_id);
            let subtitle = if reminder.fired_at.is_some() {
                t("common:notifications.reminderDueNow").to_owned()
            } else {
                let time = chrono::DateTime::parse_from_rfc3339(&reminder.remind_at)
                    .map(|time| {
                        mutualzz_client::date_format::format_date(
                            "ddd, MMM D · h:mm A",
                            &time.with_timezone(&chrono::Local),
                        )
                    })
                    .unwrap_or_default();
                t_args("common:notifications.reminderAt", &[("time", &time)])
            };
            let body = self.pinned_card(
                &card_key,
                &reminder.channel_id,
                message,
                &handlers,
                window,
                cx,
            );
            let complete_state = self.state.clone();
            let complete_id = reminder.message_id.clone();
            let done = mark_as_read_button(
                format!("{card_key}-done"),
                Some(&t("common:notifications.markReminderDone")),
                false,
                Rc::new(move |_window, cx| {
                    inbox_store::complete_reminder(&complete_state, &complete_id, cx)
                }),
                cx,
            );
            cards.push(
                crate::components::notification_center::inbox_parts::inbox_card(
                    crate::components::notification_center::inbox_parts::InboxCardProps {
                        id: gpui::SharedString::from(card_key),
                        icon,
                        title,
                        title_node,
                        subtitle: Some(subtitle),
                        actions: vec![done],
                        on_open: None,
                        body: Some(body),
                        flush: true,
                    },
                    cx,
                ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(muted)
                    .child(t_args(
                        "common:notifications.reminderCount",
                        &[("count", &size), ("max", &MAX_REMINDERS)],
                    )),
            )
            .children(cards)
            .into_any_element()
    }

    pub(crate) fn note_inbox_notification(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.inbox_open || self.inbox_tab != InboxTab::ForYou {
            return;
        }
        self.inbox_new_notification_ids.insert(id);
        inbox_store::mark_all_notifications_read(&self.state, cx);
        cx.notify();
    }

    pub(crate) fn jump_to_message(
        &mut self,
        channel_id: &str,
        message_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_channel_by_id(channel_id, window, cx);
        if let (Some(message_id), Some(pane)) = (message_id, &self.message_pane) {
            pane.update(cx, |pane, cx| pane.jump_to_message(message_id, cx));
        }
    }

    fn inbox_action(
        &self,
        cx: &mut Context<Self>,
        action: impl Fn(&mut ChatView, &mut Window, &mut Context<ChatView>) + 'static,
    ) -> InboxAction {
        let chat = cx.weak_entity();
        Rc::new(move |window, cx| {
            let _ = chat.update(cx, |chat, cx| action(chat, window, cx));
        })
    }

    fn mark_inbox_channels_read(&mut self, channel_ids: Vec<String>, cx: &mut Context<Self>) {
        let read_states = self.state.update(cx, |state, cx| {
            let read_states = state.mark_channels_read(&channel_ids);
            cx.notify();
            read_states
        });
        if read_states.is_empty() {
            return;
        }
        let rest = self.rest.clone();
        Tokio::spawn(cx, async move {
            if let Err(error) = rest.ack_bulk(&read_states).await {
                eprintln!("failed to mark channels as read: {error:#}");
            }
        })
        .detach();
    }

    fn unread_entries(&self, cx: &Context<Self>) -> Vec<InboxChannelEntry> {
        let state = self.state.read(cx);
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let now = chrono::Local::now();
        let time_of = |message: &mutualzz_protocol::Message| {
            chrono::DateTime::parse_from_rfc3339(&message.created_at)
                .ok()
                .map(|time| {
                    mutualzz_client::inbox::format_inbox_time(
                        time.with_timezone(&chrono::Local),
                        now,
                    )
                })
        };
        let direct = state
            .unread_direct_message_channels()
            .into_iter()
            .map(|channel| {
                let recipients: Vec<User> = channel
                    .recipients
                    .iter()
                    .flatten()
                    .filter(|user| Some(&user.id) != current_user_id.as_ref())
                    .cloned()
                    .collect();
                let is_direct = channel.channel_type == ChannelType::Dm;
                let recipient = recipients.first().cloned();
                let title = if is_direct {
                    recipient
                        .as_ref()
                        .map(|user| user.display_name().to_owned())
                        .unwrap_or_else(|| t("chat:deletedUser").to_owned())
                } else if let Some(name) = channel.name.clone().filter(|name| !name.is_empty()) {
                    name
                } else {
                    group_dm_title(&recipients)
                };
                let icon = if is_direct {
                    InboxChannelIcon::Direct {
                        status: recipient
                            .as_ref()
                            .map(|user| state.presence_status_for_user(&user.id).to_owned())
                            .unwrap_or_else(|| "offline".to_owned()),
                        recipient: recipient.map(Box::new),
                    }
                } else if let Some(url) = self.rest.channel_icon_url(channel) {
                    InboxChannelIcon::GroupIcon {
                        url,
                        rounded: channel.has_rounded_icon(),
                    }
                } else {
                    InboxChannelIcon::Group { recipients }
                };
                let unread = state.channel_unread(channel);
                let message = state.channel_last_messages.get(&channel.id).cloned();
                InboxChannelEntry {
                    channel_id: channel.id.clone(),
                    icon,
                    title,
                    subtitle: if is_direct {
                        t("common:notifications.directMessage").to_owned()
                    } else {
                        t("common:notifications.groupDmChannel").to_owned()
                    },
                    mention_count: unread.mention_count as usize,
                    mark_disabled: !unread.is_unread,
                    time: message.as_ref().and_then(time_of),
                    message,
                }
            });
        let mentioned = state
            .mentioned_channels()
            .into_iter()
            .filter_map(|channel| {
                let space = state
                    .spaces
                    .iter()
                    .find(|space| Some(&space.id) == channel.space_id.as_ref())?;
                let unread = state.channel_unread(channel);
                let message = state.last_mention_messages.get(&channel.id).cloned();
                Some(InboxChannelEntry {
                    channel_id: channel.id.clone(),
                    icon: InboxChannelIcon::Space {
                        space_id: space.id.clone(),
                        name: space.name.clone(),
                        icon_url: self.rest.space_icon_url(space),
                    },
                    title: format!(
                        "#{}",
                        channel_name_plain(channel.name.as_deref().unwrap_or_default())
                    ),
                    subtitle: space.name.clone(),
                    mention_count: unread.mention_count as usize,
                    mark_disabled: unread.mention_count == 0,
                    time: message.as_ref().and_then(time_of),
                    message,
                })
            });
        direct.chain(mentioned).collect()
    }

    fn notification_rows(&self, cx: &mut Context<Self>) -> Vec<NotificationRow> {
        let state = self.state.read(cx);
        let now = chrono::Local::now();
        let start_of_today = now.date_naive();
        let rows: Vec<(mutualzz_protocol::InboxNotification, Option<User>, String)> = state
            .inbox
            .notifications
            .all()
            .into_iter()
            .map(|notification| {
                let actor = notification
                    .actor_id
                    .as_deref()
                    .and_then(|actor_id| state.users.get(actor_id).cloned());
                let location = notification
                    .channel_id
                    .as_deref()
                    .map(|channel_id| self.channel_location_label(channel_id, cx))
                    .unwrap_or_default();
                (notification.clone(), actor, location)
            })
            .collect();
        rows.into_iter()
            .filter_map(|(notification, actor, location)| {
                let created = chrono::DateTime::parse_from_rfc3339(&notification.created_at)
                    .ok()?
                    .with_timezone(&chrono::Local);
                let jump_channel = notification.channel_id.clone();
                let jump_message = notification.message_id.clone();
                let jump = |chat: &ChatView, cx: &mut Context<ChatView>| -> Option<InboxAction> {
                    let channel_id = jump_channel.clone()?;
                    let message_id = jump_message.clone();
                    Some(chat.inbox_action(cx, move |chat, window, cx| {
                        chat.jump_to_message(&channel_id, message_id.clone(), window, cx)
                    }))
                };
                let (leading, text, on_open) = match notification.notification_type.as_str() {
                    "friend_accepted" => {
                        let actor = actor?;
                        let text = t_args(
                            "common:notifications.acceptedFriend",
                            &[("name", &actor.display_name())],
                        );
                        (NotificationLeading::Actor(Box::new(actor)), text, None)
                    }
                    "reminder" => (
                        NotificationLeading::Icon(IconName::Alarm),
                        t_args(
                            "common:notifications.reminderEntry",
                            &[("location", &location)],
                        ),
                        jump(self, cx),
                    ),
                    "scheduled_sent" => (
                        NotificationLeading::Icon(IconName::PaperPlaneTilt),
                        t_args(
                            "common:notifications.scheduledSentEntry",
                            &[("location", &location)],
                        ),
                        jump(self, cx),
                    ),
                    "scheduled_failed" => (
                        NotificationLeading::Icon(IconName::WarningCircle),
                        t_args(
                            "common:notifications.scheduledFailedEntry",
                            &[
                                ("location", &location),
                                (
                                    "reason",
                                    &(notification.data.get("reason").cloned().unwrap_or_default()),
                                ),
                            ],
                        ),
                        Some(self.inbox_action(cx, |chat, _window, cx| {
                            chat.select_inbox_tab(InboxTab::Scheduled, cx)
                        })),
                    ),
                    "space_flag_granted"
                    | "space_flag_revoked"
                    | "space_vanity_changed"
                    | "space_partner_rejected"
                    | "space_discovery_approved"
                    | "space_discovery_rejected"
                    | "space_discovery_delisted" => {
                        let space_id = notification
                            .data
                            .get("spaceId")
                            .filter(|space_id| {
                                self.state
                                    .read(cx)
                                    .spaces
                                    .iter()
                                    .any(|space| &space.id == *space_id)
                            })
                            .cloned();
                        (
                            NotificationLeading::Icon(IconName::Planet),
                            mutualzz_client::inbox::space_notification_text(&notification),
                            space_id.map(|space_id| {
                                self.inbox_action(cx, move |chat, window, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::SpaceHome(
                                            space_id.clone(),
                                        ),
                                        window,
                                        cx,
                                    )
                                })
                            }),
                        )
                    }
                    "space_discovery_application" => (
                        NotificationLeading::Icon(IconName::Compass),
                        mutualzz_client::inbox::space_notification_text(&notification),
                        Some(self.inbox_action(cx, |chat, window, cx| {
                            chat.navigate(
                                mutualzz_client::navigation::AppRoute::Staff(
                                    mutualzz_client::staff::StaffPage::Discovery,
                                ),
                                window,
                                cx,
                            )
                        })),
                    ),
                    "theme_font_removed" => (
                        NotificationLeading::Icon(IconName::TextAa),
                        mutualzz_client::inbox::theme_font_removed_text(&notification),
                        None,
                    ),
                    "cosmetic_removed" => (
                        NotificationLeading::Icon(IconName::Sparkle),
                        mutualzz_client::inbox::cosmetic_removed_text(&notification),
                        None,
                    ),
                    "space_event_started" => {
                        let space_id = notification
                            .data
                            .get("spaceId")
                            .filter(|space_id| {
                                self.state
                                    .read(cx)
                                    .spaces
                                    .iter()
                                    .any(|space| &space.id == *space_id)
                            })
                            .cloned();
                        let event_id = notification.data.get("eventId").cloned();
                        (
                            NotificationLeading::Icon(IconName::CalendarStar),
                            mutualzz_client::inbox::space_event_started_text(&notification),
                            space_id.map(|space_id| {
                                self.inbox_action(cx, move |chat, window, cx| {
                                    chat.navigate(
                                        mutualzz_client::navigation::AppRoute::SpaceHome(
                                            space_id.clone(),
                                        ),
                                        window,
                                        cx,
                                    );
                                    chat.show_space_events(
                                        space_id.clone(),
                                        event_id.clone(),
                                        window,
                                        cx,
                                    );
                                })
                            }),
                        )
                    }
                    notification_type
                        if mutualzz_client::inbox::is_safety_notification(notification_type) =>
                    {
                        let on_open = if notification_type == "safety_staff_alert" {
                            Some(self.inbox_action(cx, move |chat, window, cx| {
                                chat.navigate(
                                    mutualzz_client::navigation::AppRoute::Staff(
                                        mutualzz_client::staff::StaffPage::SafetyReview,
                                    ),
                                    window,
                                    cx,
                                )
                            }))
                        } else {
                            jump(self, cx)
                        };
                        (
                            NotificationLeading::Icon(IconName::ShieldWarning),
                            mutualzz_client::inbox::safety_notification_text(&notification),
                            on_open,
                        )
                    }
                    "child_safety_alert" => {
                        let page = mutualzz_client::inbox::child_safety_alert_page(&notification);
                        (
                            NotificationLeading::Icon(IconName::ShieldWarning),
                            mutualzz_client::inbox::child_safety_alert_text(&notification),
                            Some(self.inbox_action(cx, move |chat, window, cx| {
                                chat.navigate(
                                    mutualzz_client::navigation::AppRoute::Staff(page.clone()),
                                    window,
                                    cx,
                                )
                            })),
                        )
                    }
                    _ => return None,
                };
                Some(NotificationRow {
                    is_new: self.inbox_new_notification_ids.contains(&notification.id),
                    today: created.date_naive() >= start_of_today,
                    time: mutualzz_client::inbox::format_inbox_time(created, now),
                    id: notification.id,
                    leading,
                    text,
                    on_open,
                })
            })
            .collect()
    }

    pub(super) fn inbox_desktop_notification(
        &self,
        notification: &mutualzz_protocol::InboxNotification,
        cx: &gpui::App,
    ) -> Option<crate::stores::desktop_notification_store::DesktopNotification> {
        if self.state.read(cx).is_do_not_disturb() {
            return None;
        }
        let location = notification
            .channel_id
            .as_deref()
            .map(|channel_id| self.channel_location_label(channel_id, cx))
            .unwrap_or_default();
        let for_you = || t("common:notifications.forYou");
        let (title, body) = match notification.notification_type.as_str() {
            "reminder" => (
                t("common:notifications.reminders"),
                t_args(
                    "common:notifications.reminderEntry",
                    &[("location", &location)],
                ),
            ),
            "scheduled_failed" => (
                t("common:notifications.scheduled"),
                t_args(
                    "common:notifications.scheduledFailedEntry",
                    &[
                        ("location", &location),
                        (
                            "reason",
                            &notification.data.get("reason").cloned().unwrap_or_default(),
                        ),
                    ],
                ),
            ),
            "friend_accepted" => {
                let actor = notification
                    .actor_id
                    .as_deref()
                    .and_then(|actor_id| self.state.read(cx).users.get(actor_id).cloned())?;
                (
                    for_you(),
                    t_args(
                        "common:notifications.acceptedFriend",
                        &[("name", &actor.display_name())],
                    ),
                )
            }
            "space_flag_granted"
            | "space_flag_revoked"
            | "space_vanity_changed"
            | "space_partner_rejected"
            | "space_discovery_approved"
            | "space_discovery_rejected"
            | "space_discovery_delisted"
            | "space_discovery_application" => (
                for_you(),
                mutualzz_client::inbox::space_notification_text(notification),
            ),
            "theme_font_removed" => (
                for_you(),
                mutualzz_client::inbox::theme_font_removed_text(notification),
            ),
            "cosmetic_removed" => (
                for_you(),
                mutualzz_client::inbox::cosmetic_removed_text(notification),
            ),
            "space_event_started" => (
                notification
                    .data
                    .get("eventName")
                    .cloned()
                    .unwrap_or_else(for_you),
                mutualzz_client::inbox::space_event_started_text(notification),
            ),
            "child_safety_alert" => (
                for_you(),
                mutualzz_client::inbox::child_safety_alert_text(notification),
            ),
            notification_type
                if mutualzz_client::inbox::is_safety_notification(notification_type) =>
            {
                (
                    for_you(),
                    mutualzz_client::inbox::safety_notification_text(notification),
                )
            }
            _ => return None,
        };
        Some(
            crate::stores::desktop_notification_store::DesktopNotification {
                title,
                body,
                channel_id: notification.channel_id.clone(),
                message_id: notification.message_id.clone(),
            },
        )
    }

    fn channel_location_label(&self, channel_id: &str, cx: &gpui::App) -> String {
        let state = self.state.read(cx);
        let Some(channel) = state.channels.get(channel_id) else {
            return t("chat:unknown").to_owned();
        };
        if let Some(space) = channel
            .space_id
            .as_ref()
            .and_then(|space_id| state.spaces.iter().find(|space| &space.id == space_id))
        {
            return format!(
                "{} · #{}",
                space.name,
                channel_name_plain(channel.name.as_deref().unwrap_or_default())
            );
        }
        let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
        let recipients: Vec<&User> = channel
            .recipients
            .iter()
            .flatten()
            .filter(|user| Some(user.id.as_str()) != current_user_id)
            .collect();
        if channel.channel_type == ChannelType::Dm {
            return recipients
                .first()
                .map(|user| user.display_name().to_owned())
                .unwrap_or_else(|| t("chat:deletedUser").to_owned());
        }
        if let Some(name) = channel.name.clone().filter(|name| !name.is_empty()) {
            return name;
        }
        recipients
            .iter()
            .map(|user| user.display_name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn inbox_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.inbox_tab {
            InboxTab::ForYou => {
                let notifications = self.notification_rows(cx);
                let state = self.state.read(cx);
                let data = ForYouData {
                    incoming: self.friends_data(cx).incoming,
                    notifications,
                    loaded: state.inbox.notifications.loaded,
                    loading: state.inbox.notifications.loading,
                    has_more: state.inbox.notifications.has_more,
                };
                let action_chat = cx.weak_entity();
                let dismiss_state = self.state.clone();
                let load_state = self.state.clone();
                let handlers = ForYouHandlers {
                    on_friend_action: Rc::new(move |action, user_id, window, cx| {
                        let user_id = user_id.to_owned();
                        let _ = action_chat.update(cx, |chat, cx| {
                            chat.handle_friend_action(action, user_id, window, cx);
                        });
                    }),
                    on_dismiss: Rc::new(move |id, cx| {
                        inbox_store::dismiss_notification(&dismiss_state, &id, cx)
                    }),
                    on_load_more: Rc::new(move |_window, cx| {
                        inbox_store::load_more_notifications(&load_state, cx)
                    }),
                };
                let rest = self.rest.clone();
                for_you_tab(data, handlers, &rest, window, cx)
            }
            InboxTab::Mentions => self.mentions_body(window, cx),
            InboxTab::Bookmarks => self.bookmarks_body(window, cx),
            InboxTab::Scheduled => self.scheduled_body(window, cx),
            InboxTab::Reminders => self.reminders_body(window, cx),
            InboxTab::Unreads => {
                let entries = self.unread_entries(cx);
                if entries.is_empty() {
                    return inbox_empty_state(
                        IconName::Tray,
                        &t("common:notifications.emptyUnreadsTitle"),
                        &t("common:notifications.emptyUnreadsDescription"),
                        cx,
                    );
                }
                let rest = self.rest.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .children(entries.into_iter().map(|entry| {
                        let open_channel = entry.channel_id.clone();
                        let jump_message = match entry.icon {
                            InboxChannelIcon::Space { .. } => {
                                entry.message.as_ref().map(|message| message.id.clone())
                            }
                            _ => None,
                        };
                        let mark_channel = entry.channel_id.clone();
                        let on_open = self.inbox_action(cx, move |chat, window, cx| {
                            chat.jump_to_message(&open_channel, jump_message.clone(), window, cx)
                        });
                        let on_mark = self.inbox_action(cx, move |chat, _window, cx| {
                            chat.mark_channel_read(mark_channel.clone(), cx)
                        });
                        let title_node =
                            self.channel_card_title_node(&entry.channel_id, window, cx);
                        inbox_channel_item(entry, &rest, on_open, on_mark, title_node, cx)
                    }))
                    .into_any_element()
            }
        }
    }

    pub(crate) fn inbox_popover(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.inbox_open {
            return None;
        }
        let trigger = self.inbox_trigger_bounds.get()?;
        let viewport = window.viewport_size();
        let width = INBOX_WIDTH.min(f32::from(viewport.width) - POPOVER_VIEWPORT_MARGIN);
        let max_height =
            (f32::from(viewport.height) * POPOVER_MAX_HEIGHT_FRACTION).min(POPOVER_MAX_HEIGHT);
        let (for_you_count, unreads_count) = self.inbox_tab_counts(cx);
        let reminders_due = self.state.read(cx).inbox.reminders.due_count();
        let tab = self.inbox_tab;
        let tabs = [
            (
                InboxTab::ForYou,
                t("common:notifications.forYou"),
                for_you_count,
            ),
            (
                InboxTab::Unreads,
                t("common:notifications.unreads"),
                unreads_count,
            ),
            (InboxTab::Mentions, t("common:notifications.mentions"), 0),
            (InboxTab::Bookmarks, t("common:notifications.bookmarks"), 0),
            (
                InboxTab::Reminders,
                t("common:notifications.reminders"),
                reminders_due,
            ),
            (
                InboxTab::Scheduled,
                t("common:notifications.scheduled"),
                self.state.read(cx).inbox.scheduled_messages.failed_count(),
            ),
        ];
        let tab_buttons: Vec<AnyElement> = tabs
            .into_iter()
            .map(|(entry, label, count)| {
                let on_select = self.inbox_action(cx, move |chat, _window, cx| {
                    chat.select_inbox_tab(entry, cx)
                });
                inbox_tab_button(entry, &label, count, entry == tab, on_select, cx)
            })
            .collect();
        let filter_button = (tab == InboxTab::Mentions).then(|| self.mention_filter_button(cx));
        let filter_menu = self.mention_filter_menu_element(cx);
        let clear_mentions = (tab == InboxTab::Mentions).then(|| {
            mark_as_read_button(
                "inbox-clear-mentions",
                Some(&t("common:notifications.clearAllMentions")),
                false,
                self.inbox_action(cx, |chat, _window, cx| chat.clear_all_mentions(cx)),
                cx,
            )
        });
        let mark_all = (tab == InboxTab::Unreads).then(|| {
            let channel_ids: Vec<String> = {
                let state = self.state.read(cx);
                state
                    .unread_direct_message_channels()
                    .into_iter()
                    .chain(state.mentioned_channels())
                    .map(|channel| channel.id.clone())
                    .collect()
            };
            let disabled = channel_ids.is_empty();
            let on_click = self.inbox_action(cx, move |chat, _window, cx| {
                chat.mark_inbox_channels_read(channel_ids.clone(), cx)
            });
            mark_as_read_button(
                "inbox-mark-all",
                Some(&t("common:notifications.markAllAsRead")),
                disabled,
                on_click,
                cx,
            )
        });
        let body = self.inbox_body(window, cx);
        let close_outside = cx.weak_entity();
        let close_click = cx.weak_entity();
        let content = popover_surface(cx)
            .id("inbox-popover")
            .track_focus(&self.inbox_focus)
            .on_key_down(
                cx.listener(|chat, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        chat.close_inbox(cx);
                    }
                }),
            )
            .occlude()
            .flex_col()
            .w(px(width))
            .max_h(px(max_height))
            .rounded(px(POPOVER_RADIUS))
            .overflow_hidden()
            .on_mouse_down_out(move |_event, _window, cx| {
                let _ = close_outside.update(cx, |chat, cx| chat.close_inbox(cx));
            })
            .on_click(move |_event, _window, cx| {
                let _ = close_click.update(cx, |chat, cx| chat.close_inbox(cx));
            })
            .child(mutualzz_ui::occluder())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .gap(theme_spacing(1.0))
                            .px(theme_spacing(3.0))
                            .pt(theme_spacing(2.5))
                            .pb(theme_spacing(1.5))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme_spacing(1.25))
                                    .child(
                                        Icon::new(IconName::Tray)
                                            .weight(Weight::Fill)
                                            .size(px(HEADER_ICON_SIZE)),
                                    )
                                    .child(
                                        div()
                                            .typography(TypographyLevel::H6)
                                            .font_weight(FontWeight::BOLD)
                                            .child(t("common:notifications.inbox")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme_spacing(0.75))
                                    .children(filter_button)
                                    .children(clear_mentions)
                                    .children(mark_all),
                            ),
                    )
                    .child(
                        div()
                            .id("inbox-tabs")
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(0.5))
                            .px(theme_spacing(2.0))
                            .pb(theme_spacing(1.25))
                            .overflow_x_scroll()
                            .children(tab_buttons),
                    )
                    .child(
                        mutualzz_ui::divider(DividerProps::default(), cx)
                            .flex_none()
                            .opacity(DIVIDER_OPACITY),
                    )
                    .child(
                        div()
                            .id("inbox-body")
                            .flex()
                            .flex_col()
                            .w_full()
                            .px(theme_spacing(2.5))
                            .py(theme_spacing(2.0))
                            .gap(theme_spacing(1.25))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(body),
                    ),
            );
        Some(
            div()
                .child(
                    deferred(
                        anchored()
                            .position(point(
                                trigger.right() - px(width),
                                trigger.bottom() + px(POPOVER_OFFSET),
                            ))
                            .snap_to_window()
                            .child(content),
                    )
                    .with_priority(POPOVER_PRIORITY),
                )
                .children(filter_menu)
                .into_any_element(),
        )
    }
}
