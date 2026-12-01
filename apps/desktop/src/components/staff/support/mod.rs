pub mod staff_ticket_details;
pub mod staff_ticket_pane;

use gpui::App;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{StaffTicketFilter, SupportTicketDetail};

use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::stores::query_client;

const STAFF_TICKETS_QUERY: &str = "staff-support";

pub fn staff_tickets_key(filter: &StaffTicketFilter) -> QueryKey {
    QueryKey::new([
        STAFF_TICKETS_QUERY,
        filter.status.as_deref().unwrap_or_default(),
        filter.category.as_deref().unwrap_or_default(),
    ])
}

pub fn staff_ticket_key(ticket_id: &str) -> QueryKey {
    QueryKey::new(["staff-support-ticket", ticket_id])
}

pub fn apply_staff_ticket(detail: SupportTicketDetail, cx: &mut App) {
    let key = staff_ticket_key(&detail.ticket.id);
    query_client::set_data(&key, detail, QueryOptions::default(), cx);
    query_client::invalidate(&[STAFF_TICKETS_QUERY], cx);
    invalidate_queue_counts(cx);
}
