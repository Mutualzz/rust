use gpui::{App, Entity, Task};
use mutualzz_client::ClientState;
use mutualzz_protocol::{InboxNotification, MessageReminder, Opcode, ScheduledMessage};
use serde_json::{Value, json};

use crate::components::toast;
use crate::stores::gateway_requests;

pub const MENTION_FILTERS_FILE: &str = "inbox_mention_filters.json";

fn error_message(message: String, fallback: &str) -> String {
    if message.is_empty() {
        fallback.to_owned()
    } else {
        message
    }
}

fn field<T: serde::de::DeserializeOwned>(ack: &Value, name: &str) -> Option<T> {
    ack.get(name)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

pub fn toggle_bookmark(state: &Entity<ClientState>, message_id: &str, cx: &mut App) -> Task<bool> {
    let was_bookmarked = state.read(cx).inbox.bookmarks.has(message_id);
    state.update(cx, |state, cx| {
        if was_bookmarked {
            state.inbox.bookmarks.mark_removed(message_id);
        } else {
            state.inbox.bookmarks.mark_added(message_id);
        }
        cx.notify();
    });
    let opcode = if was_bookmarked {
        Opcode::BookmarkRemove
    } else {
        Opcode::BookmarkAdd
    };
    let task = gateway_requests::request(opcode, json!({ "messageId": message_id }), cx);
    let state = state.clone();
    let message_id = message_id.to_owned();
    cx.spawn(async move |cx| {
        let Err(message) = task.await else {
            return true;
        };
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                if was_bookmarked {
                    state.inbox.bookmarks.mark_added(&message_id);
                } else {
                    state.inbox.bookmarks.mark_removed(&message_id);
                }
                cx.notify();
            });
            toast::show_error(error_message(message, "Couldn't update bookmark"), cx);
        });
        false
    })
}

pub fn schedule_reminder(
    state: &Entity<ClientState>,
    message_id: &str,
    remind_at: String,
    cx: &mut App,
) -> Task<bool> {
    let task = gateway_requests::request(
        Opcode::ReminderSet,
        json!({ "messageId": message_id, "remindAt": remind_at }),
        cx,
    );
    let state = state.clone();
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(ack) => {
                if let Some(reminder) = field::<MessageReminder>(&ack, "reminder") {
                    state.update(cx, |state, cx| {
                        state.inbox.reminders.upsert(reminder);
                        cx.notify();
                    });
                }
                true
            }
            Err(message) => {
                toast::show_error(error_message(message, "Couldn't set reminder"), cx);
                false
            }
        })
    })
}

pub fn complete_reminder(state: &Entity<ClientState>, message_id: &str, cx: &mut App) {
    let previous = state.update(cx, |state, cx| {
        cx.notify();
        state.inbox.reminders.remove(message_id)
    });
    let task = gateway_requests::request(
        Opcode::ReminderDelete,
        json!({ "messageId": message_id }),
        cx,
    );
    let state = state.clone();
    cx.spawn(async move |cx| {
        let Err(message) = task.await else {
            return;
        };
        cx.update(|cx| {
            if let Some(previous) = previous {
                state.update(cx, |state, cx| {
                    state.inbox.reminders.upsert(previous);
                    cx.notify();
                });
            }
            toast::show_error(error_message(message, "Couldn't remove reminder"), cx);
        });
    })
    .detach();
}

fn load_notification_page(state: &Entity<ClientState>, before: Option<String>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.inbox.notifications.loading = true;
        cx.notify();
    });
    let fields = match before {
        Some(before) => json!({ "before": before }),
        None => json!({}),
    };
    let task = gateway_requests::request(Opcode::NotificationList, fields, cx);
    let state = state.clone();
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.inbox.notifications.loading = false;
                if let Ok(ack) = result {
                    let notifications: Vec<InboxNotification> =
                        field(&ack, "notifications").unwrap_or_default();
                    let has_more = field::<bool>(&ack, "hasMore").unwrap_or(false);
                    state.inbox.notifications.add_page(notifications, has_more);
                }
                cx.notify();
            });
        });
    })
    .detach();
}

pub fn load_notifications(state: &Entity<ClientState>, cx: &mut App) {
    if state.read(cx).inbox.notifications.loading {
        return;
    }
    load_notification_page(state, None, cx);
}

pub fn load_more_notifications(state: &Entity<ClientState>, cx: &mut App) {
    let notifications = &state.read(cx).inbox.notifications;
    if notifications.loading || !notifications.has_more {
        return;
    }
    let Some(oldest) = notifications.oldest_id() else {
        return;
    };
    load_notification_page(state, Some(oldest), cx);
}

pub fn mark_all_notifications_read(state: &Entity<ClientState>, cx: &mut App) {
    if state.read(cx).inbox.notifications.unread_count == 0 {
        return;
    }
    gateway_requests::request(Opcode::NotificationMarkRead, json!({ "all": true }), cx).detach();
}

pub fn dismiss_notification(state: &Entity<ClientState>, id: &str, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.inbox.notifications.handle_delete(id);
        cx.notify();
    });
    gateway_requests::request(Opcode::NotificationDelete, json!({ "id": id }), cx).detach();
}

pub fn edit_scheduled_message(
    state: &Entity<ClientState>,
    id: &str,
    content: Option<String>,
    scheduled_for: Option<String>,
    cx: &mut App,
) -> Task<bool> {
    let mut fields = json!({ "id": id });
    if let Some(content) = content {
        fields["content"] = Value::String(content);
    }
    if let Some(scheduled_for) = scheduled_for {
        fields["scheduledFor"] = Value::String(scheduled_for);
    }
    let task = gateway_requests::request(Opcode::ScheduledMessageEdit, fields, cx);
    let state = state.clone();
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| match result {
            Ok(ack) => {
                if let Some(scheduled) = field::<ScheduledMessage>(&ack, "scheduledMessage") {
                    state.update(cx, |state, cx| {
                        state.inbox.scheduled_messages.upsert(scheduled);
                        cx.notify();
                    });
                }
                true
            }
            Err(message) => {
                toast::show_error(
                    error_message(message, "Couldn't update scheduled message"),
                    cx,
                );
                false
            }
        })
    })
}

pub fn send_scheduled_now(state: &Entity<ClientState>, id: &str, cx: &mut App) {
    let now = mutualzz_client::datetime_local::iso_string(chrono::Utc::now());
    edit_scheduled_message(state, id, None, Some(now), cx).detach();
}

pub fn cancel_scheduled_message(state: &Entity<ClientState>, id: &str, cx: &mut App) {
    let previous = state.update(cx, |state, cx| {
        cx.notify();
        state.inbox.scheduled_messages.remove(id)
    });
    let task = gateway_requests::request(Opcode::ScheduledMessageDelete, json!({ "id": id }), cx);
    let state = state.clone();
    cx.spawn(async move |cx| {
        let Err(message) = task.await else {
            return;
        };
        cx.update(|cx| {
            if let Some(previous) = previous {
                state.update(cx, |state, cx| {
                    state.inbox.scheduled_messages.upsert(previous);
                    cx.notify();
                });
            }
            toast::show_error(
                error_message(message, "Couldn't cancel scheduled message"),
                cx,
            );
        });
    })
    .detach();
}
