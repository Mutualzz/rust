use super::*;
use crate::components::channel::channel_name::channel_name_plain;
use crate::overlay::types::OverlayToast;
use mutualzz_i18n::t;

const OVERLAY_TOAST_MAX_CHARS: usize = 400;

fn notification_plain_content(notification: &MessageNotification, state: &ClientState) -> String {
    mutualzz_client::message_preview::plain_message_preview(
        &desktop_notification_store::strip_mention_tokens(&notification.content),
        state,
    )
    .trim()
    .to_owned()
}

impl ChatView {
    pub(super) fn show_notifications(
        &mut self,
        new_notifications: Vec<MessageNotification>,
        cx: &mut Context<Self>,
    ) {
        let window_active = cx.active_window().is_some();
        for notification in new_notifications {
            if self.visible_channel_id() == Some(notification.channel_id.as_str()) {
                continue;
            }
            sound_store::play(AppSound::Message, cx);
            let desktop = self.desktop_notification_for(&notification, cx);
            desktop_notification_store::show(desktop, window_active, cx);
            if let Some(toast) = self.game_overlay_toast_for(&notification, cx) {
                crate::main_process::overlay::push_toast(toast, cx);
            }
            self.toast_host
                .update(cx, |host, cx| host.show_message(notification, cx));
        }
    }

    pub(super) fn desktop_notification_for(
        &self,
        notification: &MessageNotification,
        cx: &App,
    ) -> DesktopNotification {
        let state = self.state.read(cx);
        let author_name = notification.author.as_ref().map_or_else(
            || t("chat:unknownUser"),
            |user| user.display_name().to_owned(),
        );
        let location = state
            .channels
            .get(&notification.channel_id)
            .and_then(|channel| {
                let name = channel.name.as_deref().filter(|name| !name.is_empty());
                if channel.is_direct_message() {
                    return name.map(str::to_owned);
                }
                let plain_name = name.map(channel_name_plain);
                let name = plain_name.as_deref();
                let space_name = channel.space_id.as_deref().and_then(|space_id| {
                    state
                        .spaces
                        .iter()
                        .find(|space| space.id == space_id)
                        .map(|space| space.name.clone())
                });
                Some(match space_name {
                    Some(space_name) => format!("#{}, {space_name}", name.unwrap_or_default()),
                    None => format!("#{}", name.unwrap_or_default()),
                })
            });
        let plain_content = notification_plain_content(notification, state);
        DesktopNotification {
            title: match location {
                Some(location) => format!("{author_name} ({location})"),
                None => author_name,
            },
            body: if plain_content.is_empty() {
                t("common:notifications.sentAttachment").to_owned()
            } else {
                plain_content
            },
            channel_id: Some(notification.channel_id.clone()),
            message_id: Some(notification.message_id.clone()),
        }
    }

    fn game_overlay_toast_for(
        &self,
        notification: &MessageNotification,
        cx: &App,
    ) -> Option<OverlayToast> {
        let state = self.state.read(cx);
        let channel = state.channels.get(&notification.channel_id);
        let is_direct = channel.is_some_and(|channel| channel.is_direct_message());
        if !cx
            .global::<crate::stores::app_store::AppStore>()
            .overlay_settings
            .toasts
            .allows(is_direct)
        {
            return None;
        }
        let space_id = channel.and_then(|channel| channel.space_id.as_deref());
        let author_id = notification
            .author
            .as_ref()
            .map(|author| author.id.as_str());
        let member_name = space_id
            .zip(author_id)
            .and_then(|(space_id, author_id)| state.known_member_nickname(space_id, author_id))
            .filter(|nickname| !nickname.is_empty());
        let author_name = member_name
            .map(str::to_owned)
            .or_else(|| {
                notification
                    .author
                    .as_ref()
                    .map(|author| author.display_name().to_owned())
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or_else(|| t("chat:unknownUser"));
        let member_avatar = space_id
            .zip(author_id)
            .and_then(|(space_id, author_id)| state.known_member_avatar(space_id, author_id))
            .map(str::to_owned);
        let plain_content = notification_plain_content(notification, state);
        let body = if plain_content.is_empty() {
            t("chat:toast.onlyMentioned")
        } else if plain_content.chars().count() > OVERLAY_TOAST_MAX_CHARS {
            let mut preview: String = plain_content
                .chars()
                .take(OVERLAY_TOAST_MAX_CHARS)
                .collect();
            preview.push('…');
            preview
        } else {
            plain_content
        };
        let location = space_id.and_then(|space_id| {
            let channel_name = channel_name_plain(channel?.name.as_deref().unwrap_or_default());
            let space_name = state
                .spaces
                .iter()
                .find(|space| space.id == space_id)
                .map(|space| space.name.clone());
            Some(match space_name {
                Some(space_name) => format!("#{channel_name}, {space_name}"),
                None => format!("#{channel_name}"),
            })
        });
        Some(OverlayToast {
            id: notification.message_id.clone(),
            author: notification.author.clone(),
            member_avatar,
            author_name,
            location,
            body,
            channel_id: notification.channel_id.clone(),
            message_id: Some(notification.message_id.clone()),
            leaving: false,
        })
    }

    pub(super) fn mark_open_channel_read(&mut self, cx: &mut Context<Self>) {
        if self.channel_covered {
            return;
        }
        self.mark_open_thread_read(cx);
        let Some(channel_id) = self.selected_channel_id.clone() else {
            return;
        };
        self.mark_channel_read(channel_id, cx);
    }

    pub(super) fn mark_channel_read(&mut self, channel_id: String, cx: &mut Context<Self>) {
        let acked_message_id = self.state.update(cx, |state, cx| {
            let acked_message_id = state.mark_read(&channel_id);
            if acked_message_id.is_some() {
                cx.notify();
            }
            acked_message_id
        });
        let Some(message_id) = acked_message_id else {
            return;
        };
        let rest = self.rest.clone();
        Tokio::spawn(cx, async move {
            if let Err(error) = rest.ack_message(&channel_id, &message_id).await {
                eprintln!("failed to mark {channel_id} as read: {error:#}");
            }
        })
        .detach();
    }
}
