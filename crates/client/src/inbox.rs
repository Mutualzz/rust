use std::collections::{HashMap, HashSet};

use mutualzz_i18n::t_args;
use mutualzz_protocol::{
    InboxNotification, MessageReminder, ScheduledMessage, ScheduledMessageStatus,
};

fn timestamp_millis(value: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|date| date.timestamp_millis())
        .unwrap_or(0)
}

fn snowflake(value: &str) -> u64 {
    value.parse().unwrap_or(0)
}

#[derive(Debug, Clone, Default)]
pub struct Bookmarks {
    message_ids: HashSet<String>,
}

impl Bookmarks {
    pub fn size(&self) -> usize {
        self.message_ids.len()
    }

    pub fn replace_all(&mut self, message_ids: Vec<String>) {
        self.message_ids = message_ids.into_iter().collect();
    }

    pub fn has(&self, message_id: &str) -> bool {
        self.message_ids.contains(message_id)
    }

    pub fn mark_added(&mut self, message_id: &str) {
        self.message_ids.insert(message_id.to_owned());
    }

    pub fn mark_removed(&mut self, message_id: &str) {
        self.message_ids.remove(message_id);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Reminders {
    by_message: HashMap<String, MessageReminder>,
}

impl Reminders {
    pub fn size(&self) -> usize {
        self.by_message.len()
    }

    pub fn all(&self) -> Vec<&MessageReminder> {
        let mut reminders: Vec<&MessageReminder> = self.by_message.values().collect();
        reminders.sort_by_key(|reminder| timestamp_millis(&reminder.remind_at));
        reminders
    }

    pub fn due_count(&self) -> usize {
        self.by_message
            .values()
            .filter(|reminder| reminder.fired_at.is_some())
            .count()
    }

    pub fn replace_all(&mut self, reminders: Vec<MessageReminder>) {
        self.by_message = reminders
            .into_iter()
            .map(|reminder| (reminder.message_id.clone(), reminder))
            .collect();
    }

    pub fn get(&self, message_id: &str) -> Option<&MessageReminder> {
        self.by_message.get(message_id)
    }

    pub fn has(&self, message_id: &str) -> bool {
        self.by_message.contains_key(message_id)
    }

    pub fn upsert(&mut self, reminder: MessageReminder) -> bool {
        let was_fired = self
            .by_message
            .get(&reminder.message_id)
            .is_some_and(|previous| previous.fired_at.is_some());
        let just_fired = reminder.fired_at.is_some() && !was_fired;
        self.by_message
            .insert(reminder.message_id.clone(), reminder);
        just_fired
    }

    pub fn remove(&mut self, message_id: &str) -> Option<MessageReminder> {
        self.by_message.remove(message_id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScheduledMessages {
    by_id: HashMap<String, ScheduledMessage>,
}

impl ScheduledMessages {
    pub fn all(&self) -> Vec<&ScheduledMessage> {
        let mut scheduled: Vec<&ScheduledMessage> = self.by_id.values().collect();
        scheduled.sort_by_key(|scheduled| timestamp_millis(&scheduled.scheduled_for));
        scheduled
    }

    pub fn failed_count(&self) -> usize {
        self.by_id
            .values()
            .filter(|scheduled| scheduled.status == ScheduledMessageStatus::Failed)
            .count()
    }

    pub fn for_channel(&self, channel_id: &str) -> Vec<&ScheduledMessage> {
        self.all()
            .into_iter()
            .filter(|scheduled| scheduled.channel_id == channel_id)
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<&ScheduledMessage> {
        self.by_id.get(id)
    }

    pub fn replace_all(&mut self, scheduled_messages: Vec<ScheduledMessage>) {
        self.by_id = scheduled_messages
            .into_iter()
            .map(|scheduled| (scheduled.id.clone(), scheduled))
            .collect();
    }

    pub fn upsert(&mut self, scheduled: ScheduledMessage) -> bool {
        let was_failed = self
            .by_id
            .get(&scheduled.id)
            .is_some_and(|previous| previous.status == ScheduledMessageStatus::Failed);
        let just_failed = scheduled.status == ScheduledMessageStatus::Failed && !was_failed;
        self.by_id.insert(scheduled.id.clone(), scheduled);
        just_failed
    }

    pub fn remove(&mut self, id: &str) -> Option<ScheduledMessage> {
        self.by_id.remove(id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Notifications {
    by_id: HashMap<String, InboxNotification>,
    pub unread_count: u32,
    pub has_more: bool,
    pub loaded: bool,
    pub loading: bool,
}

impl Notifications {
    pub fn all(&self) -> Vec<&InboxNotification> {
        let mut notifications: Vec<&InboxNotification> = self.by_id.values().collect();
        notifications.sort_by_key(|notification| std::cmp::Reverse(snowflake(&notification.id)));
        notifications
    }

    pub fn oldest_id(&self) -> Option<String> {
        self.all()
            .last()
            .map(|notification| notification.id.clone())
    }

    pub fn reset_from_ready(&mut self, unread_count: u32) {
        self.by_id.clear();
        self.unread_count = unread_count;
        self.has_more = false;
        self.loaded = false;
    }

    pub fn add_page(&mut self, notifications: Vec<InboxNotification>, has_more: bool) {
        for notification in notifications {
            self.by_id.insert(notification.id.clone(), notification);
        }
        self.has_more = has_more;
        self.loaded = true;
    }

    pub fn handle_create(&mut self, notification: InboxNotification) {
        if notification.read_at.is_none() {
            self.unread_count += 1;
        }
        self.by_id.insert(notification.id.clone(), notification);
    }

    pub fn handle_read(&mut self, ids: &[String], read_at: &str) {
        for id in ids {
            if let Some(existing) = self.by_id.get_mut(id) {
                existing.read_at = Some(read_at.to_owned());
            }
        }
        self.unread_count = self.unread_count.saturating_sub(ids.len() as u32);
    }

    pub fn handle_delete(&mut self, id: &str) {
        if let Some(existing) = self.by_id.remove(id)
            && existing.read_at.is_none()
        {
            self.unread_count = self.unread_count.saturating_sub(1);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxAlert {
    BookmarksChanged,
    RemindersChanged,
    ReminderDue,
    ScheduledFailed(String),
    Notification(InboxNotification),
}

#[derive(Debug, Clone, Default)]
pub struct Inbox {
    pub bookmarks: Bookmarks,
    pub reminders: Reminders,
    pub scheduled_messages: ScheduledMessages,
    pub notifications: Notifications,
}

const PREVIEW_MAX_CHARS: usize = 280;
const MENTION_KEYWORDS: [&str; 2] = ["@everyone", "@here"];

fn mention_token_length(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("<@")?;
    let (prefix_length, digits) = if let Some(after) = body.strip_prefix('!') {
        (3, after)
    } else if let Some(after) = body.strip_prefix('&') {
        (3, after)
    } else {
        (2, body)
    };
    let digit_count = digits.chars().take_while(char::is_ascii_digit).count();
    if digit_count == 0 || !digits[digit_count..].starts_with('>') {
        return None;
    }
    Some(prefix_length + digit_count + 1)
}

pub fn inbox_preview_text(content: &str, state: &crate::ClientState) -> Option<String> {
    let mut stripped = String::with_capacity(content.len());
    let mut index = 0;
    while index < content.len() {
        let rest = &content[index..];
        if let Some(length) = mention_token_length(rest) {
            index += length;
            continue;
        }
        if let Some(keyword) = MENTION_KEYWORDS
            .iter()
            .find(|keyword| rest.starts_with(**keyword))
        {
            index += keyword.len();
            continue;
        }
        let character = rest.chars().next().unwrap_or_default();
        stripped.push(character);
        index += character.len_utf8();
    }
    let plain = crate::message_preview::plain_message_preview(&stripped, state);
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.encode_utf16().count() > PREVIEW_MAX_CHARS {
        let mut units = 0;
        let cut: String = trimmed
            .chars()
            .take_while(|character| {
                units += character.len_utf16();
                units <= PREVIEW_MAX_CHARS
            })
            .collect();
        return Some(format!("{cut}…"));
    }
    Some(trimmed.to_owned())
}

pub fn format_inbox_time(
    time: chrono::DateTime<chrono::Local>,
    now: chrono::DateTime<chrono::Local>,
) -> String {
    if time.date_naive() == now.date_naive() {
        return crate::date_format::format_date("h:mm A", &time);
    }
    if time > now - chrono::Duration::days(6) {
        return crate::date_format::format_date("ddd", &time);
    }
    crate::date_format::format_date("MMM D", &time)
}

pub fn theme_font_removed_text(notification: &InboxNotification) -> String {
    let field = |name: &str| notification.data.get(name).cloned().unwrap_or_default();
    t_args(
        "common:notifications.themeFontRemoved",
        &[("font", &field("fontName")), ("theme", &field("themeName"))],
    )
}

pub fn cosmetic_removed_text(notification: &InboxNotification) -> String {
    let name = notification
        .data
        .get("cosmeticName")
        .cloned()
        .unwrap_or_default();
    t_args("common:notifications.cosmeticRemoved", &[("name", &name)])
}

pub fn space_event_started_text(notification: &InboxNotification) -> String {
    let field = |name: &str| notification.data.get(name).cloned().unwrap_or_default();
    t_args(
        "common:notifications.spaceEventStarted",
        &[
            ("event", &field("eventName")),
            ("space", &field("spaceName")),
        ],
    )
}

pub fn child_safety_alert_text(notification: &InboxNotification) -> String {
    let kind = notification.data.get("kind").map(String::as_str);
    let key = match kind {
        Some("link_signal") if notification.data.contains_key("userId") => {
            "common:notifications.childSafetyLinkSignalUser"
        }
        Some("link_signal") => "common:notifications.childSafetyLinkSignalSpace",
        Some("match") if notification.data.contains_key("spaceId") => {
            "common:notifications.childSafetyMatchSpace"
        }
        Some("record_failed") => "common:notifications.childSafetyRecordFailed",
        Some("ncmec_failed") => "common:notifications.childSafetyNcmecFailed",
        Some("scanner_down") => "common:notifications.childSafetyScannerDown",
        Some("report") => "common:notifications.childSafetyReport",
        _ => "common:notifications.childSafetyMatch",
    };
    mutualzz_i18n::t(key)
}

pub fn child_safety_alert_page(notification: &InboxNotification) -> crate::staff::StaffPage {
    use crate::staff::StaffPage;

    let value = |key: &str| notification.data.get(key).cloned();
    if notification.data.get("kind").map(String::as_str) == Some("link_signal") {
        return match (value("spaceId"), value("userId")) {
            (Some(space_id), _) => StaffPage::Space(space_id),
            (None, Some(user_id)) => StaffPage::User(user_id),
            (None, None) => StaffPage::Home,
        };
    }
    match value("incidentId") {
        Some(incident_id) => StaffPage::ChildSafetyIncident(incident_id),
        None => StaffPage::ChildSafety,
    }
}

pub const SAFETY_NOTIFICATION_TYPES: [&str; 5] = [
    "safety_media_removed",
    "safety_post_marked_nsfw",
    "safety_media_review",
    "safety_media_cleared",
    "safety_staff_alert",
];

pub fn is_safety_notification(notification_type: &str) -> bool {
    SAFETY_NOTIFICATION_TYPES.contains(&notification_type)
}

pub fn safety_notification_text(notification: &InboxNotification) -> String {
    let data = &notification.data;
    let name = data
        .get("filename")
        .filter(|filename| !filename.is_empty())
        .cloned()
        .unwrap_or_else(|| mutualzz_i18n::t("common:notifications.safetyUnnamedUpload"));
    let after_review = data.get("afterReview").map(String::as_str) == Some("true");
    match notification.notification_type.as_str() {
        "safety_media_removed" => t_args(
            if after_review {
                "common:notifications.safetyMediaRemovedReview"
            } else {
                "common:notifications.safetyMediaRemoved"
            },
            &[("name", &name)],
        ),
        "safety_post_marked_nsfw" => mutualzz_i18n::t(if after_review {
            "common:notifications.safetyPostMarkedNsfwReview"
        } else {
            "common:notifications.safetyPostMarkedNsfw"
        }),
        "safety_media_review" => {
            t_args("common:notifications.safetyMediaReview", &[("name", &name)])
        }
        "safety_media_cleared" => {
            let target_type = data.get("targetType").map(String::as_str);
            if matches!(target_type, Some("message_attachment" | "post_attachment")) {
                t_args(
                    "common:notifications.safetyMediaClearedAttachment",
                    &[("name", &name)],
                )
            } else {
                mutualzz_i18n::t("common:notifications.safetyMediaClearedUpload")
            }
        }
        "safety_staff_alert" => mutualzz_i18n::t(match data.get("kind").map(String::as_str) {
            Some("failed") => "common:notifications.safetyStaffFailed",
            Some("scanner_down") => "common:notifications.safetyStaffScannerDown",
            _ => "common:notifications.safetyStaffRemoved",
        }),
        _ => String::new(),
    }
}

pub fn space_notification_text(notification: &InboxNotification) -> String {
    let field = |name: &str| notification.data.get(name).cloned().unwrap_or_default();
    let space = field("spaceName");
    let flag = field("flag");
    let code = field("code");
    match notification.notification_type.as_str() {
        "space_flag_granted" => t_args(
            "common:notifications.spaceFlagGranted",
            &[("space", &space), ("flag", &flag)],
        ),
        "space_flag_revoked" => t_args(
            "common:notifications.spaceFlagRevoked",
            &[("space", &space), ("flag", &flag)],
        ),
        "space_partner_rejected" => t_args(
            "common:notifications.spacePartnerRejected",
            &[("space", &space)],
        ),
        "space_discovery_approved" => t_args(
            "common:notifications.spaceDiscoveryApproved",
            &[("space", &space)],
        ),
        "space_discovery_rejected" => {
            let reason = field("reason");
            if reason.is_empty() {
                t_args(
                    "common:notifications.spaceDiscoveryRejected",
                    &[("space", &space)],
                )
            } else {
                t_args(
                    "common:notifications.spaceDiscoveryRejectedReason",
                    &[("space", &space), ("reason", &reason)],
                )
            }
        }
        "space_discovery_delisted" => t_args(
            "common:notifications.spaceDiscoveryDelisted",
            &[("space", &space), ("reason", &field("reason"))],
        ),
        "space_discovery_application" => t_args(
            "common:notifications.spaceDiscoveryApplication",
            &[("space", &space)],
        ),
        _ if code.is_empty() => t_args(
            "common:notifications.spaceVanityRemoved",
            &[("space", &space)],
        ),
        _ => t_args(
            "common:notifications.spaceVanityChanged",
            &[("space", &space), ("code", &code)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    #[test]
    fn preview_text_strips_mentions_like_the_inbox() {
        assert_eq!(
            super::inbox_preview_text(
                "<@123> hey <@&456> @everyone there @here",
                &crate::ClientState::default()
            ),
            Some("hey   there".to_owned())
        );
        assert_eq!(
            super::inbox_preview_text("<@!99>  ", &crate::ClientState::default()),
            None
        );
        assert_eq!(
            super::inbox_preview_text("<@abc> ok", &crate::ClientState::default()),
            Some("<@abc> ok".to_owned())
        );
        let long = "a".repeat(300);
        assert_eq!(
            super::inbox_preview_text(&long, &crate::ClientState::default()),
            Some(format!("{}…", "a".repeat(280)))
        );
    }

    #[test]
    fn inbox_time_matches_dayjs_formats() {
        let now = chrono::Local
            .with_ymd_and_hms(2026, 11, 19, 15, 0, 0)
            .unwrap();
        let today = chrono::Local
            .with_ymd_and_hms(2026, 11, 19, 9, 5, 0)
            .unwrap();
        let this_week = chrono::Local
            .with_ymd_and_hms(2026, 11, 16, 9, 5, 0)
            .unwrap();
        let older = chrono::Local
            .with_ymd_and_hms(2026, 11, 2, 9, 5, 0)
            .unwrap();
        assert_eq!(super::format_inbox_time(today, now), "9:05 AM");
        assert_eq!(super::format_inbox_time(this_week, now), "Mon");
        assert_eq!(super::format_inbox_time(older, now), "Nov 2");
    }

    use super::*;

    fn child_safety_alert(data: serde_json::Value) -> InboxNotification {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "type": "child_safety_alert",
            "data": data,
            "createdAt": "2026-12-11T10:00:00.000Z",
        }))
        .expect("notification")
    }

    #[test]
    fn child_safety_alerts_pick_the_text_for_their_kind() {
        let in_space = child_safety_alert(
            serde_json::json!({ "kind": "match", "incidentId": "9", "spaceId": "5" }),
        );
        assert_eq!(
            child_safety_alert_text(&in_space),
            mutualzz_i18n::t("common:notifications.childSafetyMatchSpace")
        );
        assert_eq!(
            child_safety_alert_page(&in_space),
            crate::staff::StaffPage::ChildSafetyIncident("9".to_owned())
        );
        let scanner_down = child_safety_alert(serde_json::json!({ "kind": "scanner_down" }));
        assert_eq!(
            child_safety_alert_text(&scanner_down),
            mutualzz_i18n::t("common:notifications.childSafetyScannerDown")
        );
        assert_eq!(
            child_safety_alert_page(&scanner_down),
            crate::staff::StaffPage::ChildSafety
        );
        let space_links =
            child_safety_alert(serde_json::json!({ "kind": "link_signal", "spaceId": "5" }));
        assert_eq!(
            child_safety_alert_text(&space_links),
            mutualzz_i18n::t("common:notifications.childSafetyLinkSignalSpace")
        );
        assert_eq!(
            child_safety_alert_page(&space_links),
            crate::staff::StaffPage::Space("5".to_owned())
        );
        let user_links =
            child_safety_alert(serde_json::json!({ "kind": "link_signal", "userId": "7" }));
        assert_eq!(
            child_safety_alert_text(&user_links),
            mutualzz_i18n::t("common:notifications.childSafetyLinkSignalUser")
        );
        assert_eq!(
            child_safety_alert_page(&user_links),
            crate::staff::StaffPage::User("7".to_owned())
        );
        let unknown = child_safety_alert(serde_json::json!({ "kind": "new_kind" }));
        assert_eq!(
            child_safety_alert_text(&unknown),
            mutualzz_i18n::t("common:notifications.childSafetyMatch")
        );
    }

    fn safety_notification(notification_type: &str, data: serde_json::Value) -> InboxNotification {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "type": notification_type,
            "data": data,
            "createdAt": "2026-12-12T10:00:00.000Z",
        }))
        .expect("notification")
    }

    #[test]
    fn safety_notifications_pick_the_text_for_their_type() {
        let removed = safety_notification(
            "safety_media_removed",
            serde_json::json!({ "filename": "cat.png", "afterReview": "true" }),
        );
        assert_eq!(
            safety_notification_text(&removed),
            t_args(
                "common:notifications.safetyMediaRemovedReview",
                &[("name", &"cat.png")]
            )
        );
        let unnamed = safety_notification("safety_media_review", serde_json::json!({}));
        assert_eq!(
            safety_notification_text(&unnamed),
            t_args(
                "common:notifications.safetyMediaReview",
                &[(
                    "name",
                    &mutualzz_i18n::t("common:notifications.safetyUnnamedUpload")
                )]
            )
        );
        let cleared_upload = safety_notification(
            "safety_media_cleared",
            serde_json::json!({ "targetType": "avatar" }),
        );
        assert_eq!(
            safety_notification_text(&cleared_upload),
            mutualzz_i18n::t("common:notifications.safetyMediaClearedUpload")
        );
        let staff = safety_notification(
            "safety_staff_alert",
            serde_json::json!({ "kind": "scanner_down" }),
        );
        assert_eq!(
            safety_notification_text(&staff),
            mutualzz_i18n::t("common:notifications.safetyStaffScannerDown")
        );
        assert!(is_safety_notification("safety_post_marked_nsfw"));
        assert!(!is_safety_notification("child_safety_alert"));
    }

    fn reminder(message_id: &str, remind_at: &str, fired_at: Option<&str>) -> MessageReminder {
        MessageReminder {
            message_id: message_id.to_owned(),
            channel_id: "1".to_owned(),
            remind_at: remind_at.to_owned(),
            fired_at: fired_at.map(str::to_owned),
            created_at: "2026-11-19T10:00:00.000Z".to_owned(),
        }
    }

    fn notification(id: &str, read_at: Option<&str>) -> InboxNotification {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "type": "reminder",
            "createdAt": "2026-11-19T10:00:00.000Z",
            "readAt": read_at,
        }))
        .unwrap()
    }

    #[test]
    fn reminders_sort_by_time_and_report_first_fire() {
        let mut reminders = Reminders::default();
        reminders.replace_all(vec![
            reminder("2", "2026-11-20T10:00:00.000Z", None),
            reminder("1", "2026-11-19T12:00:00.000Z", None),
        ]);
        let order: Vec<&str> = reminders
            .all()
            .iter()
            .map(|reminder| reminder.message_id.as_str())
            .collect();
        assert_eq!(order, ["1", "2"]);
        assert!(reminders.upsert(reminder(
            "1",
            "2026-11-19T12:00:00.000Z",
            Some("2026-11-19T12:00:01.000Z")
        )));
        assert!(!reminders.upsert(reminder(
            "1",
            "2026-11-19T12:00:00.000Z",
            Some("2026-11-19T12:00:01.000Z")
        )));
        assert_eq!(reminders.due_count(), 1);
    }

    #[test]
    fn notifications_track_unread_like_the_shared_store() {
        let mut notifications = Notifications::default();
        notifications.reset_from_ready(2);
        notifications.add_page(
            vec![notification("5", None), notification("12", None)],
            true,
        );
        let order: Vec<&str> = notifications
            .all()
            .iter()
            .map(|notification| notification.id.as_str())
            .collect();
        assert_eq!(order, ["12", "5"]);
        assert_eq!(notifications.oldest_id().as_deref(), Some("5"));
        notifications.handle_create(notification("20", None));
        assert_eq!(notifications.unread_count, 3);
        notifications.handle_read(&["20".to_owned()], "2026-11-19T11:00:00.000Z");
        assert_eq!(notifications.unread_count, 2);
        notifications.handle_delete("20");
        assert_eq!(notifications.unread_count, 2);
        notifications.handle_delete("5");
        assert_eq!(notifications.unread_count, 1);
    }

    #[test]
    fn bookmarks_replace_and_toggle() {
        let mut bookmarks = Bookmarks::default();
        bookmarks.replace_all(vec!["1".to_owned()]);
        bookmarks.mark_added("2");
        bookmarks.mark_removed("1");
        assert!(bookmarks.has("2") && !bookmarks.has("1"));
        assert_eq!(bookmarks.size(), 1);
    }
}
