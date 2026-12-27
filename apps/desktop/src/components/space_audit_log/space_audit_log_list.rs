use std::collections::{HashMap, HashSet};

use gpui::{AnyElement, Context, Entity, FontWeight, IntoElement, Render, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::space_audit_log::{
    AuditNames, SPACE_AUDIT_LOG_ACTIONS, SpaceAuditLogFilters, SpaceAuditLogPage, user_label,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::space_audit_log_entry::{EntryProps, space_audit_log_entry};
use crate::components::button;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::stores::query_client;

const ALL: &str = "all";
const FILTER_MIN_WIDTH: f32 = 200.0;
const SKELETON_COUNT: usize = 4;
const EMPTY_PADDING_Y: f32 = 8.0;

pub struct SpaceAuditLogList {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    filters: SpaceAuditLogFilters,
    known_actors: Vec<User>,
    expanded: HashSet<String>,
    fetching_next: bool,
}

impl SpaceAuditLogList {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = Self {
            rest,
            client_state,
            space_id,
            filters: SpaceAuditLogFilters::default(),
            known_actors: Vec::new(),
            expanded: HashSet::new(),
            fetching_next: false,
        };
        list.ensure_first_page(cx);
        list
    }

    fn key(&self) -> QueryKey {
        QueryKey::new([
            "space-audit-log".to_owned(),
            self.space_id.clone(),
            self.filters
                .user_id
                .clone()
                .unwrap_or_else(|| ALL.to_owned()),
            self.filters
                .action
                .clone()
                .unwrap_or_else(|| ALL.to_owned()),
        ])
    }

    fn ensure_first_page(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let filters = self.filters.clone();
        query_client::ensure_task(
            &self.key(),
            QueryOptions::default(),
            move |cx| {
                let rest = rest.clone();
                let space_id = space_id.clone();
                let filters = filters.clone();
                Tokio::spawn_result(cx, async move {
                    rest.space_audit_log(&space_id, &filters, None)
                        .await
                        .map(|page| vec![page])
                })
            },
            cx,
        );
    }

    fn set_filters(&mut self, filters: SpaceAuditLogFilters, cx: &mut Context<Self>) {
        if self.filters == filters {
            return;
        }
        self.filters = filters;
        self.expanded.clear();
        self.ensure_first_page(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let key = self.key();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let filters = self.filters.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.space_audit_log(&space_id, &filters, Some(&before))
                .await
        });
        cx.spawn(async move |list, cx| {
            let result = request.await;
            let _ = list.update(cx, |list, cx| {
                list.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<Vec<SpaceAuditLogPage>>(
                        &key,
                        |pages| pages.push(page),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remember_actors(&mut self, pages: &[SpaceAuditLogPage]) {
        for page in pages {
            for entry in &page.entries {
                let Some(actor_id) = entry.actor_id.as_deref() else {
                    continue;
                };
                if self.known_actors.iter().any(|actor| actor.id == actor_id) {
                    continue;
                }
                if let Some(actor) = page.users.iter().find(|user| user.id == actor_id) {
                    self.known_actors.push(actor.clone());
                }
            }
        }
        self.known_actors
            .sort_by_key(|actor| user_label(actor).to_lowercase());
    }

    fn filter_column(label: String, select: Select, muted: gpui::Hsla) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .flex_1()
            .min_w(gpui::px(FILTER_MIN_WIDTH))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(muted)
                    .child(label),
            )
            .child(select)
            .into_any_element()
    }

    fn filters_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let member_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: ALL.into(),
            label: t("space:auditLog.allMembers").into(),
            variant: None,
            content: None,
        })
        .chain(self.known_actors.iter().map(|actor| SelectOption {
            value: actor.id.clone().into(),
            label: user_label(actor).into(),
            variant: None,
            content: None,
        }))
        .collect();
        let action_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: ALL.into(),
            label: t("space:auditLog.allActions").into(),
            variant: None,
            content: None,
        })
        .chain(SPACE_AUDIT_LOG_ACTIONS.iter().map(|action| SelectOption {
            value: (*action).into(),
            label: t(&format!("space:auditLog.actionNames.{action}")).into(),
            variant: None,
            content: None,
        }))
        .collect();

        let member_entity = cx.entity();
        let member_select = Select::new(
            "space-audit-log-member",
            SelectProps::default(),
            member_options,
            Some(
                self.filters
                    .user_id
                    .clone()
                    .unwrap_or_else(|| ALL.to_owned())
                    .into(),
            ),
        )
        .on_change(move |value, _window, cx| {
            member_entity.update(cx, |list, cx| {
                let filters = SpaceAuditLogFilters {
                    user_id: (value.as_ref() != ALL).then(|| value.to_string()),
                    action: list.filters.action.clone(),
                };
                list.set_filters(filters, cx);
            });
        });

        let action_entity = cx.entity();
        let action_select = Select::new(
            "space-audit-log-action",
            SelectProps::default(),
            action_options,
            Some(
                self.filters
                    .action
                    .clone()
                    .unwrap_or_else(|| ALL.to_owned())
                    .into(),
            ),
        )
        .on_change(move |value, _window, cx| {
            action_entity.update(cx, |list, cx| {
                let filters = SpaceAuditLogFilters {
                    user_id: list.filters.user_id.clone(),
                    action: (value.as_ref() != ALL).then(|| value.to_string()),
                };
                list.set_filters(filters, cx);
            });
        });

        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.25))
            .child(Self::filter_column(
                t("space:auditLog.filterMember"),
                member_select,
                muted,
            ))
            .child(Self::filter_column(
                t("space:auditLog.filterAction"),
                action_select,
                muted,
            ))
            .into_any_element()
    }

    fn names_maps(&self, cx: &Context<Self>) -> (HashMap<String, String>, HashMap<String, String>) {
        let state = self.client_state.read(cx);
        let channels = state
            .channels
            .values()
            .filter(|channel| channel.space_id.as_deref() == Some(self.space_id.as_str()))
            .filter_map(|channel| channel.name.clone().map(|name| (channel.id.clone(), name)))
            .collect();
        let roles = state
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.roles.as_ref())
            .map(|roles| {
                roles
                    .iter()
                    .map(|role| (role.id.clone(), role.name.clone()))
                    .collect()
            })
            .unwrap_or_default();
        (channels, roles)
    }
}

impl Render for SpaceAuditLogList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.key();
        let pages = query_client::data::<Vec<SpaceAuditLogPage>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&key, cx);
        self.remember_actors(&pages);

        let next_before = pages.last().and_then(SpaceAuditLogPage::next_before);
        let users: HashMap<String, User> = pages
            .iter()
            .flat_map(|page| page.users.iter().cloned())
            .map(|user| (user.id.clone(), user))
            .collect();
        let entries: Vec<_> = pages.into_iter().flat_map(|page| page.entries).collect();
        let (channels, roles) = self.names_maps(cx);
        let names = AuditNames {
            users: &users,
            channels: &channels,
            roles: &roles,
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let muted = cx.theme().typography.colors.muted;

        let rows: Vec<AnyElement> = entries
            .iter()
            .map(|entry| {
                let entry_id = entry.id.clone();
                space_audit_log_entry(
                    EntryProps {
                        entry,
                        names: &names,
                        rest: &self.rest,
                        expanded: self.expanded.contains(&entry.id),
                        now_ms,
                    },
                    cx.listener(move |list, _event, _window, cx| {
                        if !list.expanded.remove(&entry_id) {
                            list.expanded.insert(entry_id.clone());
                        }
                        cx.notify();
                    }),
                    cx,
                )
            })
            .collect();

        let body: AnyElement = if entries.is_empty() && state.is_fetching {
            list_skeleton(
                "space-audit-log-skeleton",
                t("space:auditLog.loading"),
                SKELETON_COUNT,
                ListRowSkeletonProps::default(),
                cx,
            )
            .into_any_element()
        } else if entries.is_empty() {
            let message = if state.error.is_some() {
                t("space:auditLog.error")
            } else if self.filters.is_filtered() {
                t("space:auditLog.emptyFiltered")
            } else {
                t("space:auditLog.empty")
            };
            div()
                .flex()
                .justify_center()
                .items_center()
                .py(theme_spacing(EMPTY_PADDING_Y))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_center()
                        .text_color(muted)
                        .child(message),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .children(rows)
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(self.filters_row(cx))
            .child(body)
            .when_some(next_before, |column, before| {
                column.child(
                    div().flex().justify_center().child(
                        Button::new(
                            "space-audit-log-load-more",
                            if self.fetching_next {
                                t("space:auditLog.loading")
                            } else {
                                t("space:auditLog.loadMore")
                            },
                            ButtonProps {
                                color: Color::Neutral.into(),
                                variant: Variant::Soft,
                                disabled: self.fetching_next,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |list, _event, _window, cx| {
                                list.fetch_next_page(before.clone(), cx)
                            },
                        )),
                    ),
                )
            })
            .into_any_element()
    }
}
