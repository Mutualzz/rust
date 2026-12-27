use std::rc::Rc;

use gpui::{App, Context, IntoElement, Render, Task, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{StaffAction, StaffActionsPage};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui_core::theme_spacing;

use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::staff_action_card::staff_action_card;
use crate::components::staff::staff_requests::{request_staff, staff_before_fields};
use crate::components::staff::{load_more_button, muted_text};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 560.0;
const SKELETON_COUNT: usize = 4;
const ERROR_KEY: &str = "staff:user.audit.empty";

type LoadActions = Rc<dyn Fn(Option<String>, &mut App) -> Task<anyhow::Result<StaffActionsPage>>>;

pub struct StaffAuditSection {
    key: QueryKey,
    load_page: LoadActions,
    show_skeleton: bool,
    fetching_next: bool,
}

impl StaffAuditSection {
    pub fn for_user(rest: RestClient, user_id: String, cx: &mut Context<Self>) -> Self {
        let key = QueryKey::new(["staff-actions".to_owned(), user_id.clone()]);
        let load_page: LoadActions = Rc::new(move |before, cx| {
            let rest = rest.clone();
            let user_id = user_id.clone();
            Tokio::spawn_result(cx, async move {
                rest.staff_actions(&user_id, before.as_deref())
                    .await
                    .map(StaffActionsPage::from_full_page)
            })
        });
        Self::new(key, load_page, false, cx)
    }

    pub fn for_space(space_id: String, cx: &mut Context<Self>) -> Self {
        let key = QueryKey::new(["staff-space-actions".to_owned(), space_id.clone()]);
        let load_page: LoadActions = Rc::new(move |before, cx| {
            let request = request_staff::<StaffActionsPage>(
                Opcode::StaffSpaceActionList,
                staff_before_fields(
                    serde_json::json!({ "spaceId": space_id }),
                    before.as_deref(),
                ),
                ERROR_KEY,
                cx,
            );
            cx.spawn(async move |_cx| request.await.map_err(anyhow::Error::msg))
        });
        Self::new(key, load_page, true, cx)
    }

    fn new(
        key: QueryKey,
        load_page: LoadActions,
        show_skeleton: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_page = load_page.clone();
        query_client::ensure_task(
            &key,
            QueryOptions::default(),
            move |cx| {
                let request = fetch_page(None, cx);
                cx.spawn(async move |_cx| request.await.map(|page| vec![page]))
            },
            cx,
        );
        Self {
            key,
            load_page,
            show_skeleton,
            fetching_next: false,
        }
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let request = (self.load_page)(Some(before), cx);
        cx.spawn(async move |section, cx| {
            let result = request.await;
            let _ = section.update(cx, |section, cx| {
                section.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<Vec<StaffActionsPage>>(
                        &section.key,
                        |pages| pages.push(page),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for StaffAuditSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = query_client::data::<Vec<StaffActionsPage>>(&self.key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&self.key, cx);
        let next_before = pages.last().and_then(StaffActionsPage::next_before);
        let actions: Vec<StaffAction> = pages.into_iter().flat_map(|page| page.actions).collect();
        if actions.is_empty() {
            return if !state.is_fetching {
                muted_text(
                    state
                        .error
                        .clone()
                        .filter(|_| self.show_skeleton)
                        .unwrap_or_else(|| t("staff:user.audit.empty")),
                    cx,
                )
                .into_any_element()
            } else if self.show_skeleton {
                list_skeleton(
                    "staff-audit-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps::default(),
                    cx,
                )
                .into_any_element()
            } else {
                div().into_any_element()
            };
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .max_w(px(CONTENT_MAX_WIDTH))
            .children(
                actions
                    .iter()
                    .map(|entry| staff_action_card(entry, cx))
                    .collect::<Vec<_>>(),
            )
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-audit-load-more",
                    self.fetching_next,
                    cx.listener(move |section, _event, _window, cx| {
                        section.fetch_next_page(before.clone(), cx)
                    }),
                ))
            })
            .into_any_element()
    }
}
