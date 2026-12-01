use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Task, WeakEntity, Window,
    div, prelude::*,
};
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryKey;
use mutualzz_client::staff::{
    ANY_FLAG, SPACE_SEARCH_MAX_LENGTH, STAFF_TOGGLEABLE_SPACE_FLAGS, StaffPage, StaffSpace,
    StaffSpacesPage, USER_SEARCH_DEBOUNCE_MS, staff_space_list_fields,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::staff_lookup_row::{StaffLookupRowProps, set_hovered_row, staff_lookup_row};
use super::staff_lookup_search::{StaffLookupSearchProps, staff_lookup_search};
use crate::components::space::space_badge::{SPACE_BADGE_SIZE, space_badge};
use crate::components::space::space_icon::space_icon;
use crate::components::staff::staff_requests::{ensure_staff_query, load_staff_page};
use crate::components::staff::{load_more_button, muted_text};
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::navigate_staff;
use crate::stores::query_client;

const ROW_ICON_SIZE: f32 = 36.0;
const ERROR_KEY: &str = "staff:spaces.loadError";

pub struct StaffSpaceLookup {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    query_input: Entity<InputState>,
    query: String,
    flag: SharedString,
    fetching_next: bool,
    hovered_row: Option<SharedString>,
    _debounce: Task<()>,
}

impl StaffSpaceLookup {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("staff:spaces.searchPlaceholder"))
                .with_max_length(SPACE_SEARCH_MAX_LENGTH)
        });
        cx.subscribe(
            &query_input,
            |lookup, input, event: &InputStateEvent, cx| {
                if *event != InputStateEvent::Edited {
                    return;
                }
                let query = input.read(cx).text().to_owned();
                lookup.query_changed(query, cx);
            },
        )
        .detach();
        Self {
            chat,
            rest,
            query_input,
            query: String::new(),
            flag: SharedString::new_static(ANY_FLAG),
            fetching_next: false,
            hovered_row: None,
            _debounce: Task::ready(()),
        }
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        self._debounce = cx.spawn(async move |lookup, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(USER_SEARCH_DEBOUNCE_MS))
                .await;
            let _ = lookup.update(cx, |lookup, cx| {
                lookup.query = query;
                lookup.ensure_spaces(cx);
                cx.notify();
            });
        });
    }

    fn key(&self) -> QueryKey {
        QueryKey::new([
            "staff-spaces".to_owned(),
            self.query.trim().to_owned(),
            self.flag.to_string(),
        ])
    }

    pub fn ensure_spaces(&self, cx: &mut App) {
        ensure_staff_query::<StaffSpacesPage, _>(
            &self.key(),
            Opcode::StaffSpaceList,
            staff_space_list_fields(&self.query, &self.flag, None),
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
        load_staff_page::<Self, StaffSpacesPage>(
            self.key(),
            Opcode::StaffSpaceList,
            staff_space_list_fields(&self.query, &self.flag, Some(&before)),
            ERROR_KEY,
            |lookup| lookup.fetching_next = false,
            cx,
        );
    }

    fn space_row(&self, entry: &StaffSpace, cx: &Context<Self>) -> AnyElement {
        let space = &entry.space;
        let secondary = [
            entry
                .owner
                .as_ref()
                .map(|owner| t_args("staff:spaces.ownedBy", &[("name", &owner.display_name())])),
            Some(t_count("space:roles.memberCount", entry.member_count, &[])),
            entry.vanity_path(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" • ");
        let id = SharedString::from(format!("staff-space-row-{}", space.id));
        let hover_lookup = cx.weak_entity();
        let chat = self.chat.clone();
        let space_id = space.id.clone();
        staff_lookup_row(
            StaffLookupRowProps {
                hovered: self.hovered_row.as_ref() == Some(&id),
                id,
                leading: space_icon(
                    SharedString::from(format!("staff-space-icon-{}", space.id)),
                    &space.name,
                    self.rest.space_icon_url(space),
                    false,
                    ROW_ICON_SIZE,
                    cx,
                )
                .into_any_element(),
                primary: space.name.clone(),
                primary_decorator: space_badge(
                    format!("staff-space-badge-{}", space.id),
                    space.flag_bits(),
                    SPACE_BADGE_SIZE,
                    cx,
                ),
                secondary,
                on_hover: Rc::new(move |row_id, hovering, cx| {
                    let _ = hover_lookup.update(cx, |lookup, cx| {
                        set_hovered_row(&mut lookup.hovered_row, row_id, hovering);
                        cx.notify();
                    });
                }),
                on_click: Rc::new(move |window, cx| {
                    navigate_staff(&chat, StaffPage::Space(space_id.clone()), window, cx);
                }),
            },
            cx,
        )
    }
}

impl Render for StaffSpaceLookup {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().colors.danger;
        let flag_lookup = cx.weak_entity();
        let search = staff_lookup_search(
            StaffLookupSearchProps {
                id: "staff-space-search",
                description: t("staff:spaces.description"),
                query_input: &self.query_input,
                flag: self.flag.clone(),
                flag_options: STAFF_TOGGLEABLE_SPACE_FLAGS
                    .iter()
                    .map(|(flag, _bit)| *flag)
                    .collect(),
                on_flag_change: Rc::new(move |flag, cx| {
                    let _ = flag_lookup.update(cx, |lookup, cx| {
                        lookup.flag = flag;
                        lookup.ensure_spaces(cx);
                        cx.notify();
                    });
                }),
                on_submit: None,
            },
            cx,
        );

        let key = self.key();
        let pages = query_client::data::<Vec<StaffSpacesPage>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&key, cx);
        let next_before = pages.last().and_then(StaffSpacesPage::next_before);
        let entries: Vec<StaffSpace> = pages.into_iter().flat_map(|page| page.spaces).collect();
        let is_empty = entries.is_empty();
        let error = state
            .error
            .clone()
            .filter(|_| state.is_error() && !state.is_fetching);
        let has_error = error.is_some();
        let mut rows: Vec<AnyElement> = entries
            .iter()
            .map(|entry| self.space_row(entry, cx))
            .collect();
        if let Some(before) = next_before {
            rows.push(
                load_more_button(
                    "staff-space-load-more",
                    self.fetching_next,
                    cx.listener(move |lookup, _event, _window, cx| {
                        lookup.fetch_next_page(before.clone(), cx)
                    }),
                )
                .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(1.5))
            .child(search)
            .when(state.is_fetching && is_empty, |column| {
                column.child(muted_text(t("staff:home.searching"), cx).text_center())
            })
            .children(error.map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .text_center()
                    .child(error)
            }))
            .when(!state.is_fetching && !has_error && is_empty, |column| {
                column.child(muted_text(t("staff:spaces.empty"), cx).text_center())
            })
            .when(!rows.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .children(rows),
                )
            })
    }
}
