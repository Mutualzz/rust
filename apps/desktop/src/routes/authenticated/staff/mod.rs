mod activity;
mod appeals;
mod changelogs;
mod index;
mod playground;
mod reports;
mod support;
mod user;

use gpui::{
    App, Context, ElementId, Entity, IntoElement, Render, Stateful, WeakEntity, Window, prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::staff::StaffPage;
use mutualzz_ui::{PaperProps, Surface};
use mutualzz_ui_core::Breakpoint;

use crate::components::paper::{self, paper};
use crate::components::staff::staff_panel_header::{
    staff_corner_radius, staff_gutter_x, staff_gutter_y,
};
use crate::routes::authenticated::ChatView;
use activity::StaffActivity;
use appeals::StaffAppeals;
use changelogs::StaffChangelogs;
use index::StaffHome;
use playground::StaffPlayground;
use reports::{StaffReportDetail, StaffReports};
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
    activity: Option<Entity<StaffActivity>>,
    appeals: Option<Entity<StaffAppeals>>,
    support: Option<Entity<StaffSupport>>,
    changelogs: Option<Entity<StaffChangelogs>>,
    playground: Option<Entity<StaffPlayground>>,
}

impl StaffPanel {
    pub fn new(page: StaffPage, chat: WeakEntity<ChatView>, rest: RestClient) -> Self {
        Self {
            page,
            chat,
            rest,
            home: None,
            user_page: None,
            reports: None,
            report_detail: None,
            activity: None,
            appeals: None,
            support: None,
            changelogs: None,
            playground: None,
        }
    }

    pub fn set_page(&mut self, page: StaffPage, cx: &mut Context<Self>) {
        if page != StaffPage::Home {
            self.home = None;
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
        if page != StaffPage::Support {
            self.support = None;
        }
        if page != StaffPage::Appeals {
            self.appeals = None;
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
        self.page = page;
        cx.notify();
    }
}

impl Render for StaffPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.page.clone() {
            StaffPage::Home => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                let home = self
                    .home
                    .get_or_insert_with(|| cx.new(|cx| StaffHome::new(chat, rest, cx)))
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
            StaffPage::Activity => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.activity
                    .get_or_insert_with(|| cx.new(|cx| StaffActivity::new(chat, rest, cx)))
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
            StaffPage::Support => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.support
                    .get_or_insert_with(|| cx.new(|cx| StaffSupport::new(chat, rest, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffPage::Changelogs => {
                let chat = self.chat.clone();
                let rest = self.rest.clone();
                self.changelogs
                    .get_or_insert_with(|| cx.new(|cx| StaffChangelogs::new(chat, rest, cx)))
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
