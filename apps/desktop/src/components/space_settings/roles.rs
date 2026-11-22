use mutualzz_i18n::{t, t_count};
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, FontWeight, MouseButton, Point, Rgba, SharedString, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{
    PERMISSION_ADMINISTRATOR, PERMISSION_MANAGE_ROLES, has_permission,
};
use mutualzz_client::roles::{
    RoleDraft, RoleHierarchy, RoleReorder, filter_roles, position_ceiling, reorder_roles_from_drag,
    roles_by_hierarchy,
};
use mutualzz_protocol::Role;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, IconButton, IconButtonProps,
    Input, InputProps, StyledTypography, Tooltip, TooltipProps, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, dynamic_elevation,
    theme_spacing, with_alpha,
};

use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::icon_button;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};

const ROLE_DRAG_WIDTH: f32 = 28.0;
const ROLE_MEMBERS_WIDTH: f32 = 128.0;
const ROLE_ACTIONS_WIDTH: f32 = 104.0;
const ROW_HOVER_ELEVATION: u8 = 5;
const ROW_HOVER_ALPHA: u8 = 50;
const LIST_DIVIDER_OPACITY: f32 = 0.25;
const SHIELD_SIZE: f32 = 16.0;
const MEMBER_ICON_SIZE: f32 = 14.0;
const ACTION_PADDING: f32 = 8.0;
const DRAG_ICON_SIZE: f32 = 18.0;
const DRAG_OPACITY: f32 = 0.6;
const DRAG_DISABLED_OPACITY: f32 = 0.35;
const DRAGGING_OPACITY: f32 = 0.5;
const DRAG_ACTIVATION_DISTANCE: f32 = 8.0;
pub(super) const LOCK_OPACITY: f32 = 0.55;
const LOCK_SIZE: f32 = 18.0;
const EVERYONE_BUTTON_SIZE: f32 = 20.0;
const EVERYONE_ICON_SIZE: f32 = 16.0;
const EMPTY_PADDING_Y: f32 = 64.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RoleTab {
    Display,
    Permissions,
    ManageMembers,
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

pub(super) fn lock_icon(id: SharedString, size: f32) -> AnyElement {
    Tooltip::new(
        id,
        TooltipProps {
            placement: mutualzz_ui::TooltipPlacement::Top,
            ..crate::components::tooltip::props(t("space:roles.hierarchy.cantReorder"))
        },
    )
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .opacity(LOCK_OPACITY)
            .child(
                Icon::new(IconName::Lock)
                    .weight(Weight::Fill)
                    .size(px(size)),
            ),
    )
    .into_any_element()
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

    pub(super) fn members_with_role(&self, role_id: &str, cx: &App) -> usize {
        self.client_state
            .read(cx)
            .known_space_members(&self.space_id)
            .iter()
            .filter(|member| member.role_ids.iter().any(|id| id == role_id))
            .count()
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

    fn role_columns(
        drag_column: Option<AnyElement>,
        name: AnyElement,
        members: AnyElement,
        actions: AnyElement,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .gap(theme_spacing(5.0))
            .children(drag_column.map(|column| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(ROLE_DRAG_WIDTH))
                    .child(column)
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .w(px(ROLE_MEMBERS_WIDTH))
                    .child(members),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .justify_end()
                    .gap(theme_spacing(2.0))
                    .w(px(ROLE_ACTIONS_WIDTH))
                    .child(actions),
            )
    }

    fn role_row(
        &self,
        role: &Role,
        last: bool,
        drag: Option<bool>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let hover = with_alpha(
            dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION),
            ROW_HOVER_ALPHA,
        );
        let role_id = role.id.clone();
        let members = self.members_with_role(&role.id, cx);
        let drag_column = drag.map(|sortable| {
            if sortable {
                let drag_role = role.id.clone();
                Tooltip::new(
                    SharedString::from(format!("role-drag-tooltip-{}", role.id)),
                    TooltipProps {
                        placement: mutualzz_ui::TooltipPlacement::Top,
                        ..crate::components::tooltip::props(t(
                            "space:roles.hierarchy.dragToReorder",
                        ))
                    },
                )
                .child(
                    div()
                        .id(SharedString::from(format!("role-drag-{}", role.id)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_grab()
                        .opacity(if self.reordering_roles {
                            DRAG_DISABLED_OPACITY
                        } else {
                            DRAG_OPACITY
                        })
                        .hover(|style| style.opacity(1.0))
                        .on_click(|_event, _window, cx| cx.stop_propagation())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |modal, event: &gpui::MouseDownEvent, _window, cx| {
                                cx.stop_propagation();
                                modal.begin_role_drag(&drag_role, event.position, cx);
                            }),
                        )
                        .child(icon_slot(
                            DRAG_ICON_SIZE,
                            Icon::new(IconName::DotsSixVertical).weight(Weight::Bold),
                        )),
                )
                .into_any_element()
            } else {
                lock_icon(
                    SharedString::from(format!("role-lock-{}", role.id)),
                    LOCK_SIZE,
                )
            }
        });
        let name = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.5))
            .min_w_0()
            .w_full()
            .child(
                icon_slot(
                    SHIELD_SIZE,
                    Icon::new(IconName::Shield).weight(Weight::Fill),
                )
                .when_some(role_color(role), |slot, color| slot.text_color(color)),
            )
            .child(
                div()
                    .typography(TypographyLevel::LabelSm)
                    .font_weight(FontWeight::BOLD)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(role.name.clone()),
            )
            .into_any_element();
        let member_count = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.5))
            .child(
                div()
                    .typography(TypographyLevel::LabelSm)
                    .child(members.to_string()),
            )
            .child(icon_slot(MEMBER_ICON_SIZE, Icon::new(IconName::User)))
            .into_any_element();
        let edit_role = role.id.clone();
        let delete_role = role.id.clone();
        let delete_name = role.name.clone();
        let actions = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(2.0))
            .child(
                Tooltip::new(
                    SharedString::from(format!("role-edit-tooltip-{}", role.id)),
                    TooltipProps {
                        placement: mutualzz_ui::TooltipPlacement::Top,
                        ..crate::components::tooltip::props(t("settings:account.edit"))
                    },
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("role-edit-{}", role.id)),
                        Icon::new(IconName::Pencil).weight(Weight::Fill),
                        IconButtonProps {
                            variant: Variant::Soft,
                            size: SizeValue::Size(Size::Sm),
                            padding: px(ACTION_PADDING),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(cx.listener(move |modal, _event, window, cx| {
                        cx.stop_propagation();
                        modal.select_role(Some(edit_role.clone()), window, cx)
                    })),
                ),
            )
            .child(
                Tooltip::new(
                    SharedString::from(format!("role-delete-tooltip-{}", role.id)),
                    TooltipProps {
                        placement: mutualzz_ui::TooltipPlacement::Top,
                        ..crate::components::tooltip::props(t("settings:expressions.delete"))
                    },
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("role-delete-{}", role.id)),
                        Icon::new(IconName::Trash).weight(Weight::Fill),
                        IconButtonProps {
                            variant: Variant::Soft,
                            color: Color::Danger.into(),
                            size: SizeValue::Size(Size::Sm),
                            padding: px(ACTION_PADDING),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(cx.listener(
                        move |_modal, _event, _window, cx| {
                            cx.stop_propagation();
                            cx.emit(SpaceSettingsEvent::DeleteRole {
                                role_id: delete_role.clone(),
                                role_name: delete_name.clone(),
                            })
                        },
                    )),
                ),
            )
            .into_any_element();
        let open_role = role.id.clone();
        let menu_role = role.id.clone();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(SharedString::from(format!("role-row-{role_id}")))
                    .flex()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .p(theme_spacing(2.5))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |modal, _event, window, cx| {
                        modal.select_role(Some(open_role.clone()), window, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |_modal, event: &gpui::MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            cx.emit(SpaceSettingsEvent::RoleMenu {
                                role_id: menu_role.clone(),
                                position: event.position,
                            })
                        }),
                    )
                    .child(Self::role_columns(drag_column, name, member_count, actions)),
            )
            .when(!last, |column| {
                column.child(
                    mutualzz_ui::divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(LIST_DIVIDER_OPACITY),
                )
            })
            .into_any_element()
    }

    pub(super) fn roles_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.current_role.is_some() {
            return self.role_edit_page(window, cx);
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
        let reorderable_count = visible_reorderable.len();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, role) in visible_fixed.into_iter().enumerate() {
            let last = reorderable_count == 0 && index + 1 == fixed_count;
            rows.push(self.role_row(role, last, can_drag.then_some(false), cx));
        }
        let mut reorderable_rows: Vec<AnyElement> = Vec::new();
        for (index, role) in visible_reorderable.iter().enumerate() {
            let last = index + 1 == reorderable_count;
            reorderable_rows.push(self.role_row(role, last, can_drag.then_some(true), cx));
        }
        if can_drag {
            rows.extend(self.sortable_role_rows(&visible_reorderable, reorderable_rows));
        } else {
            rows.extend(reorderable_rows);
        }
        let drag_layers = self.role_drag_layers(cx);
        let everyone = view.everyone.as_ref().map(|everyone| {
            let everyone_id = everyone.id.clone();
            div().mx(theme_spacing(20.0)).flex().flex_col().child(
                Button::new(
                    "space-roles-everyone",
                    "",
                    ButtonProps {
                        variant: Variant::Soft,
                        horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                        size: SizeValue::Pixels(EVERYONE_BUTTON_SIZE),
                        ..crate::components::button::default_props()
                    },
                )
                .content(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(icon_slot(
                            EVERYONE_ICON_SIZE,
                            Icon::new(IconName::UsersFour).weight(Weight::Fill),
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .child(
                                    div()
                                        .typography(TypographyLevel::LabelSm)
                                        .font_weight(FontWeight::BOLD)
                                        .child(t("space:roles.defaultPermissions")),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::LabelXs)
                                        .child(t("space:roles.everyoneSubtitle")),
                                ),
                        )
                        .child(div().ml_auto().child(icon_slot(
                            EVERYONE_ICON_SIZE,
                            Icon::new(IconName::ArrowRight),
                        ))),
                )
                .on_click(cx.listener(move |modal, _event, window, cx| {
                    modal.select_role(Some(everyone_id.clone()), window, cx)
                })),
            )
        });
        let header = (visible_count > 0).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .px(theme_spacing(2.5))
                .child(Self::role_columns(
                    can_drag.then(|| div().into_any_element()),
                    div()
                        .child(t_count(
                            "space:roles.listTitle",
                            (visible_count) as i64,
                            &[],
                        ))
                        .into_any_element(),
                    div()
                        .child(t("space:roles.membersColumn"))
                        .into_any_element(),
                    div()
                        .child(t("space:roles.actionsColumn"))
                        .into_any_element(),
                ))
                .when(can_drag, |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t("space:roles.hierarchyHint")),
                    )
                })
                .child(
                    mutualzz_ui::divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(LIST_DIVIDER_OPACITY),
                )
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .px(theme_spacing(3.0))
            .pt(theme_spacing(2.5))
            .gap(theme_spacing(10.0))
            .children(drag_layers)
            .children(everyone)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .child(
                        div().flex_1().child(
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
                        Button::new(
                            "space-roles-create",
                            t("space:actions.createRole"),
                            ButtonProps {
                                color: Color::Primary.into(),
                                disabled: self.creating_role,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(
                            cx.listener(|modal, _event, window, cx| modal.create_role(window, cx)),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(header)
                    .when(visible_count == 0, |column| {
                        column.child(
                            div()
                                .flex()
                                .justify_center()
                                .items_center()
                                .py(px(EMPTY_PADDING_Y))
                                .child(div().text_center().text_color(muted).child(
                                    if is_searching {
                                        t("space:roles.emptySearch")
                                    } else {
                                        t("space:roles.empty")
                                    },
                                )),
                        )
                    })
                    .child(div().flex().flex_col().justify_center().children(rows)),
            )
            .into_any_element()
    }
}
