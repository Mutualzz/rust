use gpui::{Entity, TestAppContext, VisualTestContext, size};
use mutualzz_client::navigation::NavigationHistory;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::staff::StaffTicketFilter;
use mutualzz_client::support::SupportTicketDetail;

use super::*;
use crate::components::staff::support::{staff_ticket_key, staff_tickets_key};
use crate::routes::authenticated::staff::support::StaffSupport;

const WIDE: f32 = 1400.0;
const NARROW: f32 = 700.0;
const HEIGHT: f32 = 800.0;
const MESSAGE_COUNT: usize = 40;

fn ticket_json(status: &str) -> serde_json::Value {
    serde_json::json!({
        "id": "7",
        "category": "bug",
        "subject": "A very long subject that never fits ".repeat(6),
        "status": status,
        "platform": "desktop",
        "appVersion": "7.0.0",
        "lastMessageAt": "2025-01-01T00:00:00.000Z",
        "createdAt": "2025-01-01T00:00:00.000Z",
        "user": { "id": "2", "username": "u".repeat(32), "globalName": "Bob" },
    })
}

fn detail(status: &str) -> SupportTicketDetail {
    let messages: Vec<serde_json::Value> = (0..MESSAGE_COUNT)
        .map(|index| {
            serde_json::json!({
                "id": index.to_string(),
                "body": "word ".repeat(60),
                "isStaff": index % 2 == 0,
                "createdAt": format!("2025-01-01T{:02}:00:00.000Z", index % 24),
                "author": { "id": (index % 2).to_string(), "username": "bob" },
            })
        })
        .collect();
    let mut json = ticket_json(status);
    json["messages"] = serde_json::Value::Array(messages);
    serde_json::from_value(json).expect("detail")
}

fn pages(status: &str) -> TicketPages {
    vec![vec![
        serde_json::from_value(ticket_json(status)).expect("ticket"),
    ]]
}

fn rest() -> RestClient {
    RestClient::new(
        "http://localhost".to_owned(),
        "http://localhost".to_owned(),
        "",
    )
    .expect("rest client")
}

fn prepare(status: &str, cx: &mut TestAppContext) {
    cx.update(|cx| {
        mutualzz_ui::init(cx);
        mutualzz_ui::set_reduced_motion(true);
        gpui_tokio::init(cx);
        query_client::init(cx);
        cx.set_global(NavigationStore {
            history: NavigationHistory::default(),
        });
        let once = QueryOptions::once();
        query_client::set_data(&tickets_key(), pages(status), once, cx);
        query_client::set_data(&ticket_key("7"), detail(status), once, cx);
        query_client::set_data(&staff_ticket_key("7"), detail(status), once, cx);
        query_client::set_data(
            &staff_tickets_key(&StaffTicketFilter {
                status: Some("open".to_owned()),
                category: None,
            }),
            pages(status),
            once,
            cx,
        );
    });
}

fn settle(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(HEIGHT)));
    for _ in 0..6 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn open(
    route: SupportRoute,
    status: &str,
    width: f32,
    cx: &mut TestAppContext,
) -> (Entity<SupportPanel>, VisualTestContext) {
    prepare(status, cx);
    let (panel, cx) = cx.add_window_view(|_window, cx| {
        SupportPanel::new(route, WeakEntity::new_invalid(), rest(), cx)
    });
    settle(width, cx);
    (panel, cx.clone())
}

fn assert_scrolled_to_the_end(handle: &gpui::ScrollHandle, width: f32) {
    let bounds = handle.bounds();
    assert!(
        f32::from(bounds.size.width) > width * 0.3,
        "too narrow: {bounds:?}"
    );
    assert!(
        f32::from(bounds.size.height) > 200.0,
        "too short: {bounds:?}"
    );
    assert!(
        f32::from(bounds.bottom()) < HEIGHT,
        "under the window: {bounds:?}"
    );
    let end = f32::from(handle.max_offset().y);
    assert!(end > 0.0, "messages were squeezed instead of scrolling");
    let offset = f32::from(handle.offset().y);
    assert!(
        (offset + end).abs() < 1.0,
        "at {offset} of {end} in {width}"
    );
}

#[gpui::test]
fn a_conversation_scrolls_to_the_newest_message_above_the_reply_box(cx: &mut TestAppContext) {
    for width in [WIDE, NARROW] {
        let (panel, mut cx) = open(SupportRoute::Home, "open", width, cx);
        panel.update(&mut cx, |panel, cx| {
            panel.set_route(SupportRoute::Ticket("7".to_owned()), cx)
        });
        settle(width, &mut cx);
        let handle = panel.read_with(&cx, |panel, cx| {
            let pane = panel.ticket.as_ref().expect("pane");
            pane.read(cx).scroll_handle()
        });
        assert_scrolled_to_the_end(&handle, width);
    }
}

#[gpui::test]
fn a_staff_conversation_scrolls_in_both_layouts(cx: &mut TestAppContext) {
    prepare("open", cx);
    for width in [1400.0, 1000.0, 700.0] {
        let (support, cx) = cx.add_window_view(|_window, cx| {
            StaffSupport::new(WeakEntity::new_invalid(), rest(), None, cx)
        });
        settle(width, cx);
        support.update(cx, |support, cx| {
            support.set_ticket(Some("7".to_owned()), cx)
        });
        settle(width, cx);
        let pane = support.read_with(cx, |support, _cx| support.pane().expect("pane"));
        let handle = pane.read_with(cx, |pane, _cx| pane.scroll_handle());
        assert_scrolled_to_the_end(&handle, width);
    }
}

#[gpui::test]
fn every_page_draws_at_every_width(cx: &mut TestAppContext) {
    for status in ["open", "closed"] {
        for route in [SupportRoute::Home, SupportRoute::Tickets, SupportRoute::New] {
            for width in [WIDE, NARROW] {
                open(route.clone(), status, width, cx);
            }
        }
    }
    for ticket_id in [None, Some("7".to_owned())] {
        let (_support, cx) = cx.add_window_view(|_window, cx| {
            StaffSupport::new(WeakEntity::new_invalid(), rest(), ticket_id, cx)
        });
        settle(WIDE, cx);
        settle(NARROW, cx);
    }
}

#[gpui::test]
fn arrow_keys_keep_moving_through_the_categories(cx: &mut TestAppContext) {
    let (panel, mut cx) = open(SupportRoute::New, "closed", WIDE, cx);
    let form = panel.read_with(&cx, |panel, _cx| panel.form.clone().expect("form"));
    let focus = form.read_with(&cx, |form, _cx| form.category_focus());
    cx.update(|window, cx| window.focus(&focus, cx));
    settle(WIDE, &mut cx);
    cx.simulate_keystrokes("right");
    settle(WIDE, &mut cx);
    cx.simulate_keystrokes("right");
    settle(WIDE, &mut cx);
    assert_eq!(
        form.read_with(&cx, |form, _cx| form.category()),
        "donations"
    );
    assert!(cx.update(|window, _cx| focus.is_focused(window)));
}

#[gpui::test]
fn a_pending_ticket_replaces_the_form(cx: &mut TestAppContext) {
    let (panel, cx) = open(SupportRoute::New, "awaiting_reply", WIDE, cx);
    assert!(panel.read_with(&cx, |panel, _cx| panel.form.is_none()));
}
