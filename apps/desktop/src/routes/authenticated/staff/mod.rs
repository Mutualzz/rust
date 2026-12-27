mod activity;
mod appeals;
mod applications;
mod changelogs;
mod child_safety;
mod discovery;
mod index;
mod link_signals;
mod playground;
mod reports;
mod safety_review;
mod space;
mod status;
pub(crate) mod support;
mod user;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, IntoElement, Render, Stateful, WeakEntity, Window,
    div, prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::staff::{StaffPage, StaffQueueCounts, StaffQueueCountsResponse, is_developer};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{PaperProps, Surface};
use mutualzz_ui_core::{Breakpoint, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::staff::staff_panel_header::{
    staff_corner_radius, staff_gutter_x, staff_gutter_y,
};
use crate::components::staff::staff_requests::{ensure_staff_query, queue_counts_key};
use crate::components::staff::staff_sidebar::{StaffSidebarProps, staff_sidebar};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;
use activity::StaffActivity;
use appeals::StaffAppeals;
use applications::StaffApplications;
use changelogs::StaffChangelogs;
use child_safety::{StaffChildSafety, StaffChildSafetyIncident};
use discovery::StaffDiscovery;
use index::{StaffHome, StaffLookupType};
use link_signals::StaffLinkSignals;
use playground::StaffPlayground;
use reports::{StaffReportDetail, StaffReports};
use safety_review::StaffSafetyReview;
use space::StaffSpacePage;
use status::StaffStatus;
use support::StaffSupport;
use user::StaffUserPage;

pub fn navigate_staff(
    chat: &WeakEntity<ChatView>,
    page: StaffPage,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = chat.update(cx, |chat, cx| {
        chat.navigate(AppRoute::Staff(page), window, cx)
    });
}

pub fn staff_scroll_paper(
    id: impl Into<ElementId>,
    breakpoint: Breakpoint,
    rounded: bool,
    cx: &App,
) -> Stateful<Surface> {
    staff_page_paper(breakpoint, rounded, cx)
        .py(staff_gutter_y(breakpoint, 3.0))
        .id(id)
        .overflow_y_scroll()
}

pub fn staff_detail_paper(
    id: impl Into<ElementId>,
    breakpoint: Breakpoint,
    cx: &App,
) -> Stateful<Surface> {
    staff_scroll_paper(id, breakpoint, false, cx)
        .rounded_br(staff_corner_radius(breakpoint))
        .gap(theme_spacing(3.0))
}

fn lookup_type(page: &StaffPage) -> Option<StaffLookupType> {
    match page {
        StaffPage::Home => Some(StaffLookupType::Users),
        StaffPage::SpaceLookup => Some(StaffLookupType::Spaces),
        _ => None,
    }
}

pub fn staff_page_paper(breakpoint: Breakpoint, rounded: bool, cx: &App) -> Surface {
    let radius = staff_corner_radius(breakpoint);
    paper(
        PaperProps {
            elevation: paper::embossed(2, 0),
            ..paper::default_props()
        },
        cx,
    )
    .border_t_0()
    .border_l_0()
    .border_b_0()
    .when(rounded, |element| {
        element.rounded_tr(radius).rounded_br(radius)
    })
    .flex_col()
    .flex_1()
    .w_full()
    .min_h_0()
    .px(staff_gutter_x(breakpoint))
}

pub struct StaffPanel {
    page: StaffPage,
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    home: Option<Entity<StaffHome>>,
    user_page: Option<Entity<StaffUserPage>>,
    reports: Option<Entity<StaffReports>>,
    report_detail: Option<Entity<StaffReportDetail>>,
    child_safety: Option<Entity<StaffChildSafety>>,
    child_safety_incident: Option<Entity<StaffChildSafetyIncident>>,
    safety_review: Option<Entity<StaffSafetyReview>>,
    link_signals: Option<Entity<StaffLinkSignals>>,
    discovery: Option<Entity<StaffDiscovery>>,
    space_page: Option<Entity<StaffSpacePage>>,
    applications: Option<Entity<StaffApplications>>,
    activity: Option<Entity<StaffActivity>>,
    appeals: Option<Entity<StaffAppeals>>,
    support: Option<Entity<StaffSupport>>,
    changelogs: Option<Entity<StaffChangelogs>>,
    status: Option<Entity<StaffStatus>>,
    playground: Option<Entity<StaffPlayground>>,
}

impl StaffPanel {
    pub fn new(
        page: StaffPage,
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_staff_query::<StaffQueueCountsResponse, _>(
            &queue_counts_key(),
            Opcode::StaffQueueCounts,
            serde_json::json!({}),
            "staff:home.loading",
            |response| response.counts,
            cx,
        );
        Self {
            page,
            chat,
            rest,
            home: None,
            user_page: None,
            reports: None,
            report_detail: None,
            child_safety: None,
            child_safety_incident: None,
            safety_review: None,
            link_signals: None,
            discovery: None,
            space_page: None,
            applications: None,
            activity: None,
            appeals: None,
            support: None,
            changelogs: None,
            status: None,
            playground: None,
        }
    }

    pub fn set_page(&mut self, page: StaffPage, cx: &mut Context<Self>) {
        match lookup_type(&page) {
            Some(lookup_type) => {
                if let Some(home) = &self.home {
                    home.update(cx, |home, cx| home.set_type(lookup_type, cx));
                }
            }
            None => self.home = None,
        }
        if !matches!(&page, StaffPage::Space(space_id) if self.space_page.as_ref().is_some_and(|space_page| space_page.read(cx).space_id() == space_id))
        {
            self.space_page = None;
        }
        if !matches!(&page, StaffPage::User(user_id) if self.user_page.as_ref().is_some_and(|user_page| user_page.read(cx).user_id() == user_id))
        {
            self.user_page = None;
        }
        if page != StaffPage::Playground {
            self.playground = None;
        }
        if page != StaffPage::Changelogs {
            self.changelogs = None;
        }
        if page != StaffPage::Status {
            self.status = None;
        }
        let support_ticket = match &page {
            StaffPage::Support => Some(None),
            StaffPage::SupportTicket(ticket_id) => Some(Some(ticket_id.clone())),
            _ => None,
        };
        match support_ticket {
            Some(ticket_id) => {
                if let Some(support) = &self.support {
                    support.update(cx, |support, cx| support.set_ticket(ticket_id, cx));
                }
            }
            None => self.support = None,
        }
        if page != StaffPage::Appeals {
            self.appeals = None;
        }
        if page != StaffPage::Applications {
            self.applications = None;
        }
        if page != StaffPage::Activity {
            self.activity = None;
        }
        if page != StaffPage::Reports {
            self.reports = None;
        }
        if !matches!(&page, StaffPage::Report(report_id) if self.report_detail.as_ref().is_some_and(|detail| detail.read(cx).report_id() == report_id))
        {
            self.report_detail = None;
        }
        if page != StaffPage::ChildSafety {
            self.child_safety = None;
        }
        if !matches!(&page, StaffPage::ChildSafetyIncident(incident_id) if self.child_safety_incident.as_ref().is_some_and(|incident| incident.read(cx).incident_id() == incident_id))
        {
            self.child_safety_incident = None;
        }
        if page != StaffPage::SafetyReview {
            self.safety_review = None;
        }
        if page != StaffPage::LinkSignals {
            self.link_signals = None;
        }
        if page != StaffPage::Discovery {
            self.discovery = None;
        }
        self.page = page;
        cx.notify();
    }

    fn page_element(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.page.clone() {
            StaffPage::Home | StaffPage::SpaceLookup => {
                let lookup_type = lookup_type(&self.page).unwrap_or(StaffLookupType::Users);
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                let home = self
                    .home
                    .get_or_insert_with(|| cx.new(|cx| StaffHome::new(chat, rest, lookup_type, cx)))
                    .clone();
                home.into_any_element()
            }
            StaffPage::Reports => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.reports
                    .get_or_insert_with(|| cx.new(|cx| StaffReports::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Report(report_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.report_detail
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffReportDetail::new(chat, rest, report_id, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            StaffPage::ChildSafety => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.child_safety
                    .get_or_insert_with(|| cx.new(|cx| StaffChildSafety::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::ChildSafetyIncident(incident_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.child_safety_incident
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffChildSafetyIncident::new(chat, rest, incident_id, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            StaffPage::SafetyReview => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.safety_review
                    .get_or_insert_with(|| cx.new(|cx| StaffSafetyReview::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::LinkSignals => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.link_signals
                    .get_or_insert_with(|| cx.new(|cx| StaffLinkSignals::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Discovery => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.discovery
                    .get_or_insert_with(|| cx.new(|cx| StaffDiscovery::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Applications => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.applications
                    .get_or_insert_with(|| cx.new(|cx| StaffApplications::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Activity => {
                let chat = self.chat.clone();
                self.activity
                    .get_or_insert_with(|| cx.new(|cx| StaffActivity::new(chat, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Appeals => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.appeals
                    .get_or_insert_with(|| cx.new(|cx| StaffAppeals::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            page @ (StaffPage::Support | StaffPage::SupportTicket(_)) => {
                let ticket_id = match page {
                    StaffPage::SupportTicket(ticket_id) => Some(ticket_id),
                    _ => None,
                };
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.support
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffSupport::new(chat, rest, ticket_id, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            StaffPage::Changelogs => {
                let rest = self.rest.clone();
                self.changelogs
                    .get_or_insert_with(|| cx.new(|cx| StaffChangelogs::new(rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Status => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.status
                    .get_or_insert_with(|| cx.new(|cx| StaffStatus::new(chat, rest, window, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Playground => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.playground
                    .get_or_insert_with(|| cx.new(|_cx| StaffPlayground::new(chat, rest)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Space(space_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.space_page
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffSpacePage::new(chat, rest, space_id, window, cx))
                    })
                    .clone()
                    .into_any_element()
            }
            StaffPage::User(user_id) => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.user_page
                    .get_or_insert_with(|| {
                        cx.new(|cx| StaffUserPage::new(chat, rest, user_id, window, cx))
                    })
                    .clone()
                    .into_any_element()
            }
        }
    }
}

impl Render for StaffPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page_element(window, cx);
        let counts = query_client::data::<StaffQueueCounts>(&queue_counts_key(), cx)
            .copied()
            .unwrap_or_default();
        let is_developer = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .is_some_and(|user| is_developer(&user));
        let navigate_chat = self.chat.clone();
        let exit_chat = self.chat.clone();
        let sidebar = staff_sidebar(
            StaffSidebarProps {
                page: self.page.clone(),
                counts,
                is_developer,
                on_navigate: Rc::new(move |page, window, cx| {
                    navigate_staff(&navigate_chat, page, window, cx);
                }),
                on_exit: Rc::new(move |window, cx| {
                    let _ =
                        exit_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
                }),
            },
            window,
            cx,
        );
        div()
            .flex()
            .flex_row()
            .flex_1()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .child(sidebar)
            .child(div().flex().flex_1().h_full().min_w_0().child(page))
    }
}
