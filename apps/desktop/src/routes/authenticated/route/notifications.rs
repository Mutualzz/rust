use super::*;
use mutualzz_i18n::t;

impl ChatView {
    pub(super) fn show_notifications(
        &mut self,
        new_notifications: Vec<MessageNotification>,
        cx: &mut Context<Self>,
    ) {
        let window_active = cx.active_window().is_some();
        for notification in new_notifications {
            if self.selected_channel_id.as_deref() == Some(notification.channel_id.as_str()) {
                continue;
            }
            sound_store::play(AppSound::Message, cx);
            let desktop = self.desktop_notification_for(&notification, cx);
            desktop_notification_store::show(desktop, window_active, cx);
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
        let plain_content = mutualzz_client::message_preview::plain_message_preview(
            &desktop_notification_store::strip_mention_tokens(&notification.content),
            state,
        )
        .trim()
        .to_owned();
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

    pub(super) fn mark_open_channel_read(&mut self, cx: &mut Context<Self>) {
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
