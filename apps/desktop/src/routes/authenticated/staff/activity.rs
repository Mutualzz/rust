use std::rc::Rc;

use gpui::{
    AnyElement, Context, CursorStyle, IntoElement, Render, SharedString, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_phosphor::IconName;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, StaffAction, StaffPage, describe_global_action, format_staff_date,
    next_page_before,
};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::staff::staff_panel_header::{StaffPanelHeaderProps, staff_panel_header};
use crate::components::staff::{load_more_button, muted_text, spawn_staff_request, staff_card};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 640.0;
const SKELETON_COUNT: usize = 6;

type ActionPages = Vec<Vec<StaffAction>>;

fn all_actions_key() -> QueryKey {
    QueryKey::new(["staff-all-actions".to_owned()])
}

pub struct StaffActivity {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    fetching_next: bool,
}

impl StaffActivity {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let fetch_rest = rest.clone();
        query_client::ensure_finished(
            &all_actions_key(),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                async move { rest.staff_all_actions(None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
        Self {
            chat,
            rest,
            fetching_next: false,
        }
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_all_actions(Some(&before)).await },
            |activity: &mut Self, result, cx| {
                activity.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<ActionPages>(
                        &all_actions_key(),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn action_card(&self, entry: &StaffAction, cx: &Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let chat = self.chat.clone();
        let target_id = entry.target.as_ref().map(|target| target.id.clone());
        staff_card(IconName::ClockCounterClockwise, cx)
            .id(SharedString::from(format!("staff-activity-{}", entry.id)))
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_event, window, cx| {
                if let Some(target_id) = target_id.clone() {
                    navigate_staff(&chat, StaffPage::User(target_id), window, cx);
                }
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.1))
                    .min_w_0()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(describe_global_action(entry)),
                    )
                    .when_some(entry.reason.clone(), |column, reason| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(reason),
                        )
                    })
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(format_staff_date(&entry.created_at, DATE_TIME_FORMAT)),
                    ),
            )
            .into_any_element()
    }
}

impl Render for StaffActivity {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = all_actions_key();
        let pages = query_client::data::<ActionPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |action| &action.id));
        let actions: Vec<StaffAction> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = actions
            .iter()
            .map(|entry| self.action_card(entry, cx))
            .collect();

        let back_chat = self.chat.clone();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.activity").into(),
                icon: IconName::ClockCounterClockwise,
                back_label: t("staff:title").into(),
                on_back: Rc::new(move |window, cx| {
                    navigate_staff(&back_chat, StaffPage::Home, window, cx);
                }),
                trailing: None,
            },
            window,
            cx,
        );

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .when(
                is_fetching && !self.fetching_next && actions.is_empty(),
                |column| {
                    column.child(list_skeleton(
                        "staff-activity-skeleton",
                        SKELETON_COUNT,
                        ListRowSkeletonProps {
                            leading: ListRowSkeletonLeading::Avatar,
                            ..ListRowSkeletonProps::default()
                        },
                        cx,
                    ))
                },
            )
            .when(!is_fetching && actions.is_empty(), |column| {
                column.child(muted_text(t("staff:activity.empty"), cx).text_center())
            })
            .children(cards)
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-activity-load-more",
                    self.fetching_next,
                    cx.listener(move |activity, _event, _window, cx| {
                        activity.fetch_next_page(before.clone(), cx)
                    }),
                ))
            });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-activity-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
