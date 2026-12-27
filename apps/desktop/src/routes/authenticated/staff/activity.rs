use gpui::{
    AnyElement, App, Context, CursorStyle, IntoElement, Render, SharedString, WeakEntity, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::query::QueryKey;
use mutualzz_client::staff::{
    ANY_ACTIVITY_FILTER, DATE_TIME_FORMAT, STAFF_ACTION_CATEGORIES, StaffAction, StaffActionsPage,
    StaffActors, StaffPerson, describe_global_action, format_staff_date, staff_action_list_fields,
    staff_action_page,
};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui::{ActiveTheme, Select, SelectOption, SelectProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_requests::{ensure_staff_query, load_staff_page};
use crate::components::staff::{load_more_button, muted_text, staff_card};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 640.0;
const SKELETON_COUNT: usize = 6;
const ERROR_KEY: &str = "staff:activity.empty";

fn actors_key() -> QueryKey {
    QueryKey::new(["staff-actors".to_owned()])
}

fn filter_option(value: SharedString, label: SharedString) -> SelectOption {
    SelectOption {
        value,
        label,
        variant: None,
        content: None,
    }
}

pub struct StaffActivity {
    chat: WeakEntity<ChatView>,
    actor_id: SharedString,
    category: SharedString,
    fetching_next: bool,
}

impl StaffActivity {
    pub fn new(chat: WeakEntity<ChatView>, cx: &mut Context<Self>) -> Self {
        ensure_staff_query::<StaffActors, _>(
            &actors_key(),
            Opcode::StaffActorList,
            serde_json::json!({}),
            ERROR_KEY,
            |response| response.actors,
            cx,
        );
        let activity = Self {
            chat,
            actor_id: SharedString::new_static(ANY_ACTIVITY_FILTER),
            category: SharedString::new_static(ANY_ACTIVITY_FILTER),
            fetching_next: false,
        };
        activity.ensure_actions(cx);
        activity
    }

    fn key(&self) -> QueryKey {
        QueryKey::new([
            "staff-all-actions".to_owned(),
            self.actor_id.to_string(),
            self.category.to_string(),
        ])
    }

    fn ensure_actions(&self, cx: &mut App) {
        ensure_staff_query::<StaffActionsPage, _>(
            &self.key(),
            Opcode::StaffActionList,
            staff_action_list_fields(&self.actor_id, &self.category, None),
            ERROR_KEY,
            |page| vec![page],
            cx,
        );
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        load_staff_page::<Self, StaffActionsPage>(
            self.key(),
            Opcode::StaffActionList,
            staff_action_list_fields(&self.actor_id, &self.category, Some(&before)),
            ERROR_KEY,
            |activity| activity.fetching_next = false,
            cx,
        );
    }

    fn action_card(&self, entry: &StaffAction, cx: &Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let chat = self.chat.clone();
        staff_card(IconName::ClockCounterClockwise, cx)
            .id(SharedString::from(format!("staff-activity-{}", entry.id)))
            .when_some(staff_action_page(entry), |card, page| {
                card.cursor(CursorStyle::PointingHand)
                    .on_click(move |_event, window, cx| {
                        navigate_staff(&chat, page.clone(), window, cx)
                    })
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

    fn filters(&self, cx: &mut Context<Self>) -> AnyElement {
        let actors = query_client::data::<Vec<StaffPerson>>(&actors_key(), cx)
            .cloned()
            .unwrap_or_default();
        let actor_options = std::iter::once(filter_option(
            SharedString::new_static(ANY_ACTIVITY_FILTER),
            t("staff:activity.anyActor").into(),
        ))
        .chain(actors.into_iter().map(|actor| {
            let label = actor.display_name().to_owned();
            filter_option(actor.id.into(), label.into())
        }))
        .collect();
        let category_options = std::iter::once(filter_option(
            SharedString::new_static(ANY_ACTIVITY_FILTER),
            t("staff:activity.anyCategory").into(),
        ))
        .chain(STAFF_ACTION_CATEGORIES.iter().map(|(value, label_key)| {
            filter_option(SharedString::new_static(value), t(label_key).into())
        }))
        .collect();
        let actor_page = cx.weak_entity();
        let category_page = cx.weak_entity();
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .mb(theme_spacing(1.0))
            .child(
                Select::new(
                    "staff-activity-actor",
                    SelectProps::default(),
                    actor_options,
                    Some(self.actor_id.clone()),
                )
                .on_change(move |actor_id, _window, cx| {
                    let _ = actor_page.update(cx, |activity, cx| {
                        activity.actor_id = actor_id;
                        activity.ensure_actions(cx);
                        cx.notify();
                    });
                }),
            )
            .child(
                Select::new(
                    "staff-activity-category",
                    SelectProps::default(),
                    category_options,
                    Some(self.category.clone()),
                )
                .on_change(move |category, _window, cx| {
                    let _ = category_page.update(cx, |activity, cx| {
                        activity.category = category;
                        activity.ensure_actions(cx);
                        cx.notify();
                    });
                }),
            )
            .into_any_element()
    }
}

impl Render for StaffActivity {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = self.key();
        let pages = query_client::data::<Vec<StaffActionsPage>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&key, cx);
        let next_before = pages.last().and_then(StaffActionsPage::next_before);
        let actions: Vec<StaffAction> = pages.into_iter().flat_map(|page| page.actions).collect();
        let cards: Vec<AnyElement> = actions
            .iter()
            .map(|entry| self.action_card(entry, cx))
            .collect();
        let filters = self.filters(cx);

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.activity").into(),
                icon: Some(staff_header_icon(
                    IconName::ClockCounterClockwise,
                    Weight::Fill,
                    cx,
                )),
                ..StaffPanelHeaderProps::default()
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
            .child(filters)
            .when(
                state.is_fetching && !self.fetching_next && actions.is_empty(),
                |column| {
                    column.child(list_skeleton(
                        "staff-activity-skeleton",
                        mutualzz_i18n::t("staff:home.loading"),
                        SKELETON_COUNT,
                        ListRowSkeletonProps {
                            leading: ListRowSkeletonLeading::Avatar,
                            ..ListRowSkeletonProps::default()
                        },
                        cx,
                    ))
                },
            )
            .when(!state.is_fetching && actions.is_empty(), |column| {
                column.child(
                    muted_text(
                        state
                            .error
                            .clone()
                            .unwrap_or_else(|| t("staff:activity.empty")),
                        cx,
                    )
                    .text_center(),
                )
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
