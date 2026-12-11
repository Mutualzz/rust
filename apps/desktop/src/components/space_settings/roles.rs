use std::time::Instant;

use gpui::{AnyElement, App, Context, Point, Rgba, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{
    PERMISSION_ADMINISTRATOR, PERMISSION_MANAGE_ROLES, has_permission,
};
use mutualzz_client::roles::{
    RoleDraft, RoleHierarchy, RoleReorder, filter_roles, position_ceiling, reorder_roles_from_drag,
    roles_by_hierarchy,
};
use mutualzz_i18n::t;
use mutualzz_protocol::Role;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Input, InputProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use super::SpaceSettingsModal;
use super::role_row::{RoleRowKind, RoleRowPlace};
use crate::components::settings::settings_card::flush_settings_card;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};

const DRAGGING_OPACITY: f32 = 0.5;
const DRAG_ACTIVATION_DISTANCE: f32 = 8.0;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RoleTab {
    Display,
    Permissions,
    Members,
}

pub(super) fn role_sortable() -> SortableList {
    SortableList::new(SortableAxis::Vertical, DRAG_ACTIVATION_DISTANCE)
}

pub(super) struct RoleHierarchyView {
    pub hierarchy: RoleHierarchy,
    pub can_reorder: bool,
    pub fixed: Vec<Role>,
    pub reorderable: Vec<Role>,
    pub everyone: Option<Role>,
}

pub(super) fn role_color(role: &Role) -> Option<gpui::Hsla> {
    role.color
        .as_deref()
        .and_then(|color| Rgba::try_from(color).ok())
        .map(gpui::Hsla::from)
}

impl SpaceSettingsModal {
    pub(super) fn role_hierarchy_view(&self, cx: &App) -> Option<RoleHierarchyView> {
        let state = self.client_state.read(cx);
        let space = state
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)?;
        let user_id = state.current_user.as_ref()?.id.clone();
        let role_ids = state
            .own_space_member(&self.space_id)
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let bits = state.own_space_permissions(&self.space_id);
        let hierarchy = RoleHierarchy::new(
            space,
            &user_id,
            &role_ids,
            has_permission(bits, PERMISSION_ADMINISTRATOR),
        );
        let (fixed, reorderable) = hierarchy.split(roles_by_hierarchy(space));
        Some(RoleHierarchyView {
            hierarchy,
            can_reorder: hierarchy.can_reorder(has_permission(bits, PERMISSION_MANAGE_ROLES)),
            fixed: fixed.into_iter().cloned().collect(),
            reorderable: reorderable.into_iter().cloned().collect(),
            everyone: space
                .roles
                .iter()
                .flatten()
                .find(|role| role.id == space.id)
                .cloned(),
        })
    }

    pub(super) fn reorderable_role_keys(&self, cx: &App) -> Vec<SharedString> {
        self.role_hierarchy_view(cx)
            .map(|view| {
                view.reorderable
                    .iter()
                    .map(|role| SharedString::from(role.id.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn begin_role_drag(
        &mut self,
        role_id: &str,
        position: Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.role_sortable
            .begin(SharedString::from(role_id.to_owned()), position);
        cx.notify();
    }

    fn end_role_drag(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let keys = self.reorderable_role_keys(cx);
        if let Some(drop) = self.role_sortable.release(&keys, now) {
            let moved = drop.is_move();
            if moved {
                let active_id = keys[drop.old_index].to_string();
                let over_id = keys[drop.new_index].to_string();
                self.drop_role(&active_id, &over_id, cx);
            }
            self.role_sortable
                .settle(drop, moved, DropAnimation::SnapWhenMoved, now);
        }
        cx.notify();
    }

    pub(super) fn role_drag_layers(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = Instant::now();
        let mut layers: Vec<AnyElement> = self
            .role_sortable
            .animation_frames(now)
            .into_iter()
            .collect();
        if self.role_sortable.is_capturing() {
            let move_modal = cx.weak_entity();
            let up_modal = cx.weak_entity();
            layers.push(pointer_capture(
                move |position, _window, cx| {
                    let _ = move_modal.update(cx, |modal, cx| {
                        modal.role_sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    let _ = up_modal.update(cx, |modal, cx| modal.end_role_drag(cx));
                },
            ));
        }
        layers
    }

    pub(super) fn sortable_role_rows(
        &self,
        roles: &[&Role],
        rows: Vec<AnyElement>,
    ) -> Vec<AnyElement> {
        let now = Instant::now();
        let keys: Vec<SharedString> = roles
            .iter()
            .map(|role| SharedString::from(role.id.clone()))
            .collect();
        let offsets = self.role_sortable.offsets(&keys, now);
        let dragging = self.role_sortable.dragging_key().cloned();
        rows.into_iter()
            .enumerate()
            .map(|(index, row)| {
                div()
                    .relative()
                    .top(offsets.get(index).map_or(px(0.0), |offset| offset.y))
                    .when(dragging.as_ref() == Some(&keys[index]), |row| {
                        row.opacity(DRAGGING_OPACITY)
                    })
                    .child(row)
                    .child(self.role_sortable.measure(index, keys.len(), now))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn select_role(
        &mut self,
        role_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let role = role_id.as_ref().and_then(|role_id| {
            self.space(cx)
                .and_then(|space| space.roles.as_ref())
                .and_then(|roles| roles.iter().find(|role| &role.id == role_id))
                .cloned()
        });
        self.current_role = role.as_ref().map(|role| role.id.clone());
        self.role_tab =
            if role.as_ref().map(|role| role.id.as_str()) == Some(self.space_id.as_str()) {
                RoleTab::Permissions
            } else {
                RoleTab::Display
            };
        self.role_base = role.as_ref().map(RoleDraft::from_role);
        self.role_draft = self.role_base.clone();
        self.role_icon_change = None;
        self.role_icon_picker = None;
        self.role_member_query = String::new();
        self.role_member_search_task = None;
        self.settings
            .read(cx)
            .scroll()
            .set_offset(gpui::point(px(0.0), px(0.0)));
        let name = role.map(|role| role.name).unwrap_or_default();
        self.role_name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        for search in [&self.role_permission_search, &self.role_member_search] {
            search.update(cx, |input, cx| input.set_content(String::new(), window, cx));
        }
        cx.notify();
    }

    pub(super) fn create_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creating_role {
            return;
        }
        self.creating_role = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.create_space_role(&space_id).await });
        let window_handle = window.window_handle();
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.creating_role = false;
                    if let Ok(role) = result {
                        let role_id = role.id.clone();
                        modal.client_state.update(cx, |state, cx| {
                            state.upsert_role(role);
                            cx.notify();
                        });
                        modal.select_role(Some(role_id), window, cx);
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub(super) fn drop_role(&mut self, active_id: &str, over_id: &str, cx: &mut Context<Self>) {
        if self.reordering_roles || active_id == over_id {
            return;
        }
        let Some(view) = self.role_hierarchy_view(cx) else {
            return;
        };
        if !view.can_reorder {
            return;
        }
        let fixed: Vec<&Role> = view.fixed.iter().collect();
        let reorderable: Vec<&Role> = view.reorderable.iter().collect();
        let ceiling = position_ceiling(&fixed, reorderable.len());
        let updates = match reorder_roles_from_drag(
            &reorderable,
            active_id,
            over_id,
            &view.hierarchy,
            ceiling,
        ) {
            RoleReorder::Unchanged => return,
            RoleReorder::AboveActor => {
                crate::components::toast::show_error(t("space:roles.hierarchy.cantReorder"), cx);
                return;
            }
            RoleReorder::Positions(updates) => updates,
        };
        let snapshot: Vec<Role> = view
            .reorderable
            .iter()
            .filter(|role| {
                updates
                    .iter()
                    .any(|(role_id, _position)| role_id == &role.id)
            })
            .cloned()
            .collect();
        self.client_state.update(cx, |state, cx| {
            for role in &snapshot {
                if let Some((_role_id, position)) = updates
                    .iter()
                    .find(|(role_id, _position)| role_id == &role.id)
                {
                    state.upsert_role(Role {
                        position: *position,
                        ..role.clone()
                    });
                }
            }
            cx.notify();
        });
        self.reordering_roles = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let mut results = Vec::new();
            for (role_id, position) in updates {
                results.push(
                    rest.update_space_role(
                        &space_id,
                        &role_id,
                        &serde_json::json!({ "position": position }),
                    )
                    .await?,
                );
            }
            Ok(results)
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.reordering_roles = false;
                let failed = result.is_err();
                modal.client_state.update(cx, |state, cx| {
                    match result {
                        Ok(roles) => {
                            for role in roles {
                                state.upsert_role(role);
                            }
                        }
                        Err(_error) => {
                            for role in snapshot {
                                state.upsert_role(role);
                            }
                        }
                    }
                    cx.notify();
                });
                if failed {
                    crate::components::toast::show_error(
                        t("space:roles.hierarchy.failedReorder"),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn roles_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_member_counts(cx);
        if let Some(page) = self.role_edit_page(window, cx) {
            return page;
        }
        let muted = cx.theme().typography.colors.muted;
        let Some(view) = self.role_hierarchy_view(cx) else {
            return div().into_any_element();
        };
        let search = self.role_search.read(cx).text().to_owned();
        let is_searching = !search.trim().is_empty();
        let fixed: Vec<&Role> = view.fixed.iter().collect();
        let reorderable: Vec<&Role> = view.reorderable.iter().collect();
        let visible_fixed = filter_roles(&fixed, &search);
        let visible_reorderable = filter_roles(&reorderable, &search);
        let visible_count = visible_fixed.len() + visible_reorderable.len();
        let can_drag = view.can_reorder && !is_searching && !self.reordering_roles;
        let fixed_count = visible_fixed.len();
        let everyone = view.everyone.as_ref().filter(|_role| !is_searching);
        let place = |index: usize| RoleRowPlace {
            first: index == 0,
            last: everyone.is_none() && index + 1 == visible_count,
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, role) in visible_fixed.into_iter().enumerate() {
            rows.push(self.role_row(role, place(index), RoleRowKind::Locked, cx));
        }
        let reorderable_kind = if can_drag {
            RoleRowKind::Sortable
        } else {
            RoleRowKind::Plain
        };
        let mut reorderable_rows: Vec<AnyElement> = Vec::new();
        for (index, role) in visible_reorderable.iter().enumerate() {
            reorderable_rows.push(self.role_row(
                role,
                place(fixed_count + index),
                reorderable_kind,
                cx,
            ));
        }
        if can_drag {
            rows.extend(self.sortable_role_rows(&visible_reorderable, reorderable_rows));
        } else {
            rows.extend(reorderable_rows);
        }
        if let Some(everyone) = everyone {
            let place = RoleRowPlace {
                first: false,
                last: true,
            };
            rows.push(self.role_row(everyone, place, RoleRowKind::Plain, cx));
        }
        let drag_layers = self.role_drag_layers(cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .children(drag_layers)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(3.0))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(
                                "space-roles-search",
                                &self.role_search,
                                InputProps {
                                    full_width: true,
                                    ..InputProps::default()
                                },
                            )
                            .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                        ),
                    )
                    .child(
                        div().flex_none().child(
                            Button::new(
                                "space-roles-create",
                                t("space:actions.createRole"),
                                ButtonProps {
                                    color: Color::Primary.into(),
                                    disabled: self.creating_role,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                |modal, _event, window, cx| modal.create_role(window, cx),
                            )),
                        ),
                    ),
            )
            .when(view.can_reorder, |column| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t("space:roles.hierarchyHint")),
                )
            })
            .child(
                flush_settings_card(cx)
                    .when(visible_count == 0, |card| {
                        card.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .text_center()
                                .py(theme_spacing(8.0))
                                .child(if is_searching {
                                    t("space:roles.emptySearch")
                                } else {
                                    t("space:roles.empty")
                                }),
                        )
                    })
                    .children(rows),
            )
            .into_any_element()
    }
}
