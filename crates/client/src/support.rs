pub use crate::rest::NewSupportTicket;
pub use crate::staff::{SupportMessage, SupportTicket, SupportTicketDetail};

pub const SUPPORT_PAGE_LIMIT: usize = 50;
pub const SUPPORT_PLATFORM: &str = "desktop";
pub const SUPPORT_CATEGORIES: [&str; 5] = ["account", "bug", "donations", "feature", "other"];
pub const DEFAULT_SUPPORT_CATEGORY: &str = "account";

const PENDING_TICKET_STATUSES: [&str; 2] = ["open", "awaiting_reply"];

pub fn support_category_key(category: &str) -> String {
    format!("common:support.categories.{category}")
}

pub fn has_pending_ticket(tickets: &[SupportTicket]) -> bool {
    tickets
        .iter()
        .any(|ticket| PENDING_TICKET_STATUSES.contains(&ticket.status.as_str()))
}

pub fn shows_create_form(tickets: &[SupportTicket], requested_new: bool) -> bool {
    !has_pending_ticket(tickets) && (requested_new || tickets.is_empty())
}

pub fn shows_new_ticket_button(tickets: &[SupportTicket], requested_new: bool) -> bool {
    !requested_new && !tickets.is_empty() && !has_pending_ticket(tickets)
}

pub fn status_text(status: &str) -> String {
    status.replacen('_', " ", 1)
}

pub fn status_badge(status: &str) -> String {
    status_text(status).to_uppercase()
}

pub fn next_support_page_before(page: &[SupportTicket]) -> Option<String> {
    (page.len() == SUPPORT_PAGE_LIMIT)
        .then(|| page.last().map(|ticket| ticket.id.clone()))
        .flatten()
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
            "user": { "id": "2", "username": "bob" },
        }))
        .expect("ticket")
    }

    #[test]
    fn decodes_last_message_time() {
        assert_eq!(
            ticket("1", "open").last_message_at,
            "2025-01-01T00:00:00.000Z"
        );
    }

    #[test]
    fn create_form_shows_for_new_requests_or_no_tickets_unless_one_is_pending() {
        let resolved = vec![ticket("1", "resolved")];
        let awaiting = vec![ticket("1", "awaiting_reply")];
        assert!(shows_create_form(&[], false));
        assert!(!shows_create_form(&resolved, false));
        assert!(shows_create_form(&resolved, true));
        assert!(!shows_create_form(&awaiting, true));
        assert!(!shows_create_form(&[ticket("1", "open")], true));
    }

    #[test]
    fn new_ticket_button_needs_tickets_and_nothing_pending() {
        let closed = vec![ticket("1", "closed")];
        assert!(shows_new_ticket_button(&closed, false));
        assert!(!shows_new_ticket_button(&closed, true));
        assert!(!shows_new_ticket_button(&[], false));
        assert!(!shows_new_ticket_button(&[ticket("1", "open")], false));
    }

    #[test]
    fn status_text_replaces_the_first_underscore_like_electron() {
        assert_eq!(status_text("awaiting_reply"), "awaiting reply");
        assert_eq!(status_badge("awaiting_reply"), "AWAITING REPLY");
        assert_eq!(status_badge("open"), "OPEN");
    }

    #[test]
    fn next_page_only_when_the_page_is_full() {
        let full: Vec<SupportTicket> = (0..SUPPORT_PAGE_LIMIT)
            .map(|index| ticket(&index.to_string(), "closed"))
            .collect();
        assert_eq!(next_support_page_before(&full), Some("49".to_owned()));
        assert_eq!(next_support_page_before(&full[..3]), None);
    }
}
