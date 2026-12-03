use gpui::{App, Global};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::stores::app_store::AppStore;

#[cfg(not(any(windows, target_os = "macos")))]
mod freedesktop;

#[cfg(windows)]
pub const APP_USER_MODEL_ID: &str = "com.mutualzz.app";

pub struct DesktopNotification {
    pub title: String,
    pub body: String,
    pub channel_id: Option<String>,
    pub message_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NotificationClick {
    pub channel_id: Option<String>,
    pub message_id: Option<String>,
    pub activation_token: Option<String>,
}

pub struct DesktopNotificationStore {
    clicks: UnboundedSender<NotificationClick>,
}

impl Global for DesktopNotificationStore {}

pub fn install(cx: &mut App) -> UnboundedReceiver<NotificationClick> {
    let (clicks, receiver) = unbounded_channel();
    cx.set_global(DesktopNotificationStore { clicks });
    receiver
}

pub fn strip_mention_tokens(content: &str) -> String {
    let mut stripped = String::with_capacity(content.len());
    let mut remaining = content;
    while let Some(start) = remaining.find("<@") {
        stripped.push_str(&remaining[..start]);
        let after = &remaining[start + 2..];
        let digits_start = after
            .strip_prefix('!')
            .or_else(|| after.strip_prefix('&'))
            .unwrap_or(after);
        let digit_count = digits_start
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        let token_end = after.len() - digits_start.len() + digit_count;
        if digit_count > 0 && after[token_end..].starts_with('>') {
            remaining = &after[token_end + 1..];
        } else {
            stripped.push_str("<@");
            remaining = after;
        }
    }
    stripped.push_str(remaining);
    stripped.trim().to_owned()
}

pub fn show(notification: DesktopNotification, window_active: bool, cx: &App) {
    if !cx.global::<AppStore>().desktop_notifications_enabled || window_active {
        return;
    }
    let Some(store) = cx.try_global::<DesktopNotificationStore>() else {
        return;
    };
    let clicks = store.clicks.clone();
    if let Err(error) = show_native(notification, clicks) {
        eprintln!("failed to show desktop notification: {error:#}");
    }
}

#[cfg(windows)]
fn show_native(
    notification: DesktopNotification,
    clicks: UnboundedSender<NotificationClick>,
) -> anyhow::Result<()> {
    use tauri_winrt_notification::Toast;

    let click = NotificationClick {
        channel_id: notification.channel_id,
        message_id: notification.message_id,
        activation_token: None,
    };
    Toast::new(APP_USER_MODEL_ID)
        .title(&notification.title)
        .text1(&notification.body)
        .sound(None)
        .on_activated(move |_action| {
            let _ = clicks.send(click.clone());
            Ok(())
        })
        .show()?;
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn show_native(
    notification: DesktopNotification,
    clicks: UnboundedSender<NotificationClick>,
) -> anyhow::Result<()> {
    freedesktop::show(notification, clicks);
    Ok(())
}

#[cfg(target_os = "macos")]
fn show_native(
    notification: DesktopNotification,
    _clicks: UnboundedSender<NotificationClick>,
) -> anyhow::Result<()> {
    notify_rust::Notification::new()
        .summary(&notification.title)
        .body(&notification.body)
        .show()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mention_tokens_are_removed_like_electron() {
        assert_eq!(strip_mention_tokens("<@123> hi <@!45> <@&67>"), "hi");
        assert_eq!(strip_mention_tokens("a <@x> b"), "a <@x> b");
        assert_eq!(strip_mention_tokens("<@123>"), "");
    }
}
