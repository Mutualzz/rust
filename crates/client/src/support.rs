use std::collections::HashMap;

use chrono::DateTime;

use crate::recent_activity::relative_time_from_now;

pub use crate::rest::NewSupportTicket;
pub use crate::staff::{SUPPORT_STATUSES, SupportMessage, SupportTicket, SupportTicketDetail};

pub const SUPPORT_PAGE_LIMIT: usize = 50;
pub const SUPPORT_PLATFORM: &str = "desktop";
pub const SUPPORT_CATEGORIES: [&str; 5] = ["account", "bug", "donations", "feature", "other"];
pub const DEFAULT_SUPPORT_CATEGORY: &str = "account";
pub const TICKET_SUBJECT_MAX_LENGTH: usize = 200;
pub const TICKET_MESSAGE_MAX_LENGTH: usize = 4000;

const MESSAGE_GROUP_WINDOW_MS: i64 = 5 * 60_000;

pub type TicketPages = Vec<Vec<SupportTicket>>;

pub fn support_category_key(category: &str) -> String {
    format!("common:support.categories.{category}")
}

pub fn user_status_key(status: &str) -> String {
    format!("common:support.status.{status}")
}

pub fn pending_ticket(tickets: &[SupportTicket]) -> Option<&SupportTicket> {
    tickets.iter().find(|ticket| ticket.is_pending())
}

pub fn merge_ticket_pages<'pages>(
    pages: impl IntoIterator<Item = &'pages Vec<SupportTicket>>,
) -> Vec<SupportTicket> {
    let mut positions: HashMap<&str, usize> = HashMap::new();
    let mut tickets: Vec<&SupportTicket> = Vec::new();
    for ticket in pages.into_iter().flatten() {
        match positions.get(ticket.id.as_str()) {
            Some(position) => tickets[*position] = ticket,
            None => {
                positions.insert(&ticket.id, tickets.len());
                tickets.push(ticket);
            }
        }
    }
    tickets.into_iter().cloned().collect()
}

pub fn next_support_page_before(page: &[SupportTicket]) -> Option<String> {
    (page.len() == SUPPORT_PAGE_LIMIT)
        .then(|| page.last().map(|ticket| ticket.id.clone()))
        .flatten()
}

fn timestamp_millis(value: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.timestamp_millis())
}

pub fn ticket_updated_text(ticket: &SupportTicket, now_ms: i64) -> String {
    timestamp_millis(&ticket.last_message_at)
        .map(|updated_ms| relative_time_from_now(updated_ms, now_ms))
        .unwrap_or_default()
}

pub fn continues_message_group(message: &SupportMessage, previous: &SupportMessage) -> bool {
    let Some(elapsed) = timestamp_millis(&message.created_at)
        .zip(timestamp_millis(&previous.created_at))
        .map(|(created, previous_created)| created - previous_created)
    else {
        return false;
    };
    previous.is_staff == message.is_staff
        && previous.author.id == message.author.id
        && elapsed < MESSAGE_GROUP_WINDOW_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(id: &str, status: &str) -> SupportTicket {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "category": "bug",
            "subject": "Crash",
            "status": status,
            "lastMessageAt": "2025-01-01T00:00:00.000Z",
            "createdAt": "2025-01-01T00:00:00.000Z",
            "user": { "id": "2", "username": "bob" },
        }))
        .expect("ticket")
    }

    fn message(author: &str, is_staff: bool, created_at: &str) -> SupportMessage {
        serde_json::from_value(serde_json::json!({
            "id": "3",
            "body": "help",
            "isStaff": is_staff,
            "createdAt": created_at,
            "author": { "id": author, "username": "bob" },
        }))
        .expect("message")
    }

    #[test]
    fn pending_tickets_are_open_or_waiting_for_the_user() {
        let tickets = [ticket("1", "closed"), ticket("2", "awaiting_reply")];
        assert_eq!(
            pending_ticket(&tickets).map(|ticket| ticket.id.as_str()),
            Some("2")
        );
        assert!(pending_ticket(&[ticket("1", "resolved")]).is_none());
    }

    #[test]
    fn merged_pages_keep_the_first_position_and_the_latest_value() {
        let pages = vec![
            vec![ticket("1", "open"), ticket("2", "closed")],
            vec![ticket("1", "resolved"), ticket("3", "open")],
        ];
        let merged = merge_ticket_pages(&pages);
        let ids: Vec<&str> = merged.iter().map(|ticket| ticket.id.as_str()).collect();
        assert_eq!(ids, ["1", "2", "3"]);
        assert_eq!(merged[0].status, "resolved");
    }

    #[test]
    fn next_page_only_when_the_page_is_full() {
        let full: Vec<SupportTicket> = (0..SUPPORT_PAGE_LIMIT)
            .map(|index| ticket(&index.to_string(), "closed"))
            .collect();
        assert_eq!(next_support_page_before(&full), Some("49".to_owned()));
        assert_eq!(next_support_page_before(&full[..3]), None);
    }

    #[test]
    fn messages_group_by_author_side_and_time() {
        let first = message("2", false, "2025-01-01T00:00:00.000Z");
        let soon = message("2", false, "2025-01-01T00:04:59.999Z");
        let later = message("2", false, "2025-01-01T00:05:00.000Z");
        let staff = message("2", true, "2025-01-01T00:01:00.000Z");
        let other = message("9", false, "2025-01-01T00:01:00.000Z");
        assert!(continues_message_group(&soon, &first));
        assert!(!continues_message_group(&later, &first));
        assert!(!continues_message_group(&staff, &first));
        assert!(!continues_message_group(&other, &first));
    }

    #[test]
    fn updated_text_is_relative_to_now() {
        let now = timestamp_millis("2025-01-01T02:00:00.000Z").expect("now");
        assert_eq!(
            ticket_updated_text(&ticket("1", "open"), now),
            "2 hours ago"
        );
    }
}
