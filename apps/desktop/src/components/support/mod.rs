pub mod new_ticket_form;
pub mod support_faq;
pub mod support_header;
pub mod support_layout;
pub mod ticket_draft;
pub mod ticket_list;
pub mod ticket_messages;
pub mod ticket_pane_header;
pub mod ticket_placeholder;
pub mod ticket_reply_box;
pub mod ticket_row;
pub mod ticket_split_view;
pub mod ticket_status_chip;

use std::future::Future;
use std::rc::Rc;

use gpui::{App, Context, WeakEntity, Window};
use gpui_phosphor::IconName;
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::support::{SupportTicket, TicketPages, next_support_page_before};
use mutualzz_ui_core::Color;

use crate::stores::query_client;

pub type SupportAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn support_status_color(status: &str) -> Color {
    match status {
        "open" => Color::Warning,
        "awaiting_reply" => Color::Info,
        "resolved" => Color::Success,
        _ => Color::Neutral,
    }
}

pub fn support_category_icon(category: &str) -> IconName {
    match category {
        "account" => IconName::UserCircle,
        "bug" => IconName::Bug,
        "donations" => IconName::Heart,
        "feature" => IconName::Lightbulb,
        _ => IconName::ChatsCircle,
    }
}

pub fn spawn_ticket_request<Owner, Output, Request, Finish>(
    request: Request,
    finish: Finish,
    cx: &mut Context<Owner>,
) where
    Owner: 'static,
    Output: Send + 'static,
    Request: Future<Output = anyhow::Result<Output>> + Send + 'static,
    Finish: FnOnce(anyhow::Result<Output>, &WeakEntity<Owner>, &mut App) + 'static,
{
    let task = Tokio::spawn_result(cx, request);
    cx.spawn(async move |owner, cx| {
        let result = task.await;
        cx.update(|cx| {
            finish(result, &owner, cx);
            let _ = owner.update(cx, |_owner, cx| cx.notify());
        });
    })
    .detach();
}

pub fn append_ticket_page(key: &QueryKey, before: &str, page: Vec<SupportTicket>, cx: &mut App) {
    if query_client::state(key, cx).is_fetching {
        return;
    }
    query_client::update_data::<TicketPages>(
        key,
        |pages| {
            let cursor = pages.last().and_then(|last| next_support_page_before(last));
            if cursor.as_deref() == Some(before) {
                pages.push(page);
            }
        },
        cx,
    );
}

pub fn ensure_ticket_pages<Fetch, Request>(key: &QueryKey, fetch: Fetch, cx: &mut App)
where
    Fetch: Fn(Option<String>) -> Request + Clone + Send + Sync + 'static,
    Request: Future<Output = anyhow::Result<Vec<SupportTicket>>> + Send + 'static,
{
    let pages_key = key.clone();
    query_client::ensure_finished_with_app(
        key,
        QueryOptions::default(),
        move |cx| {
            let loaded = query_client::data::<TicketPages>(&pages_key, cx).map_or(0, Vec::len);
            let fetch = fetch.clone();
            async move {
                let mut pages = TicketPages::new();
                let mut before = None;
                while pages.len() < loaded.max(1) {
                    let page = fetch(before).await?;
                    before = next_support_page_before(&page);
                    pages.push(page);
                    if before.is_none() {
                        break;
                    }
                }
                Ok(pages)
            }
        },
        |pages, _cx| pages,
        cx,
    );
}
