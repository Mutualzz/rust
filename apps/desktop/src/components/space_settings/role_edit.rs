use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, FontWeight, MouseButton, Pixels, SharedString, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::KnownSpaceMember;
use mutualzz_client::roles::RoleDraft;
use mutualzz_protocol::MemberRoleChange;
use mutualzz_protocol::Role;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerProps, IconButton, IconButtonProps, Input, InputColor,
    InputColorProps, InputProps, PaperProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Responsive, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing,
};

use super::roles::{RoleTab, lock_icon, role_color};
use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::icon_button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_toggle_row, settings_toggle_row_with,
};

const SIDEBAR_MAX_WIDTH: f32 = 192.0;
const ROLE_BUTTON_GAP: f32 = 2.5;
const COLOR_BLOB_SIZE: f32 = 12.0;
const SIDEBAR_HANDLE_SIZE: f32 = 12.0;
const SIDEBAR_HANDLE_OPACITY: f32 = 0.55;
const TAB_GAP: f32 = 10.0;
const DIVIDER_OPACITY: f32 = 0.5;
const GROUP_DIVIDER_OPACITY: f32 = 0.35;
const CONTROLS_GAP: f32 = 10.0;
const MEMBER_AVATAR_SIZE: f32 = 36.0;
const REMOVE_MEMBER_ICON_SIZE: f32 = 8.0;
const MEMBERS_MAX_HEIGHT_FRACTION: f32 = 0.5;
const COLOR_LABEL_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: None,
    lg: None,
    xl: None,
};
const COLOR_INPUT_SIZE: Responsive<Size> = Responsive {
    xs: Size::Md,
    sm: Some(Size::Lg),
    md: None,
    lg: None,
    xl: None,
};

pub fn member_matches(member: &KnownSpaceMember, search: &str) -> bool {
    search.is_empty()
        || member.display_name().contains(search)
        || member
            .username()
            .is_some_and(|username| username.contains(search))
}

impl SpaceSettingsModal {
    fn current_role_value(&self, cx: &gpui::App) -> Option<Role> {
        let role_id = self.current_role.as_ref()?;
        self.space(cx)?
            .roles
            .as_ref()?
            .iter()
            .find(|role| &role.id == role_id)
            .cloned()
    }

    fn set_role_tab(&mut self, tab: RoleTab, cx: &mut Context<Self>) {
        self.role_tab = tab;
        if tab == RoleTab::ManageMembers
            && let Some(role_id) = self.current_role.clone()
        {
            crate::stores::member_search::request_role(
                &self.client_state,
                &self.space_id,
                &role_id,
                cx,
            );
        }
        cx.notify();
    }

    fn reset_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.role_draft = self.role_base.clone();
        let name = self
            .role_base
            .as_ref()
            .map(|base| base.name.clone())
            .unwrap_or_default();
        self.role_name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        cx.notify();
    }

    fn save_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(role_id), Some(draft), Some(base)) = (
            self.current_role.clone(),
            self.role_draft.clone(),
            self.role_base.clone(),
        ) else {
            return;
        };
        if self.updating_role {
            return;
        }
        let patch = draft.patch_against(&base);
        let window_handle = window.window_handle();
        if patch.is_empty() {
            if let Some(role) = self.current_role_value(cx) {
                let next = RoleDraft::from_role(&role);
                self.role_base = Some(next.clone());
                self.role_draft = Some(next.clone());
                self.role_name
                    .update(cx, |input, cx| input.set_content(next.name, window, cx));
            }
            cx.notify();
            return;
        }
        self.updating_role = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_space_role(&space_id, &role_id, &serde_json::Value::Object(patch))
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.updating_role = false;
                    match result {
                        Ok(role) => {
                            let role_id = role.id.clone();
                            let next = RoleDraft::from_role(&role);
                            modal.client_state.update(cx, |state, cx| {
                                state.upsert_role(role);
                                cx.notify();
                            });
                            if modal.current_role.as_deref() == Some(role_id.as_str()) {
                                modal.role_base = Some(next.clone());
                                modal.role_draft = Some(next.clone());
                                modal.role_name.update(cx, |input, cx| {
                                    input.set_content(next.name, window, cx)
                                });
                            }
                        }
                        Err(error) => eprintln!("failed to update role: {error:#}"),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn remove_member_from_role(&mut self, user_id: String, cx: &mut Context<Self>) {
        let Some(role_id) = self.current_role.clone() else {
            return;
        };
        let change = MemberRoleChange {
            space_id: self.space_id.clone(),
            user_id: user_id.clone(),
            role_id: role_id.clone(),
        };
        self.client_state.update(cx, |state, cx| {
            state.change_member_role(change, false);
            cx.notify();
        });
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        Tokio::spawn_result(cx, async move {
            rest.remove_member_role(&space_id, &user_id, &role_id).await
        })
        .detach();
    }

    fn sidebar_role_button(
        &self,
        role: &Role,
        handle: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.current_role.as_deref() == Some(role.id.as_str());
        let select = role.id.clone();
        let menu_role = role.id.clone();
        let blob = div()
            .flex_none()
            .size(px(COLOR_BLOB_SIZE))
            .rounded_full()
            .when_some(role_color(role), |blob, color| blob.bg(color));
        div()
            .id(SharedString::from(format!(
                "role-sidebar-wrapper-{}",
                role.id
            )))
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
            .child(
                Button::new(
                    SharedString::from(format!("role-sidebar-{}", role.id)),
                    role.name.clone(),
                    ButtonProps {
                        variant: if active {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        color: Color::Neutral.into(),
                        disabled: active,
                        horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                        full_width: true,
                        ..crate::components::button::default_props()
                    },
                )
                .start_element(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .children(handle)
                        .child(blob),
                )
                .on_click(cx.listener(move |modal, _event, window, cx| {
                    modal.select_role(Some(select.clone()), window, cx)
                })),
            )
            .into_any_element()
    }

    fn role_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let Some(view) = self.role_hierarchy_view(cx) else {
            return div().into_any_element();
        };
        let can_drag = view.can_reorder && !self.reordering_roles;
        let mut buttons: Vec<AnyElement> = Vec::new();
        for role in &view.fixed {
            let handle = can_drag.then(|| {
                lock_icon(
                    SharedString::from(format!("role-sidebar-lock-{}", role.id)),
                    SIDEBAR_HANDLE_SIZE,
                )
            });
            buttons.push(self.sidebar_role_button(role, handle, cx));
        }
        let mut reorderable_buttons: Vec<AnyElement> = Vec::new();
        for role in &view.reorderable {
            let drag_role = role.id.clone();
            let handle = can_drag.then(|| {
                div()
                    .id(SharedString::from(format!("role-sidebar-drag-{}", role.id)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_grab()
                    .opacity(SIDEBAR_HANDLE_OPACITY)
                    .hover(|style| style.opacity(1.0))
                    .on_click(|_event, _window, cx| cx.stop_propagation())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |modal, event: &gpui::MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            modal.begin_role_drag(&drag_role, event.position, cx);
                        }),
                    )
                    .child(
                        Icon::new(IconName::DotsSixVertical)
                            .weight(Weight::Bold)
                            .size(px(SIDEBAR_HANDLE_SIZE)),
                    )
                    .into_any_element()
            });
            reorderable_buttons.push(self.sidebar_role_button(role, handle, cx));
        }
        if can_drag {
            let reorderable: Vec<&Role> = view.reorderable.iter().collect();
            buttons.extend(self.sortable_role_rows(&reorderable, reorderable_buttons));
        } else {
            buttons.extend(reorderable_buttons);
        }
        if let Some(everyone) = view.everyone.as_ref() {
            let handle = can_drag.then(|| {
                lock_icon(
                    SharedString::from(format!("role-sidebar-lock-{}", everyone.id)),
                    SIDEBAR_HANDLE_SIZE,
                )
            });
            buttons.push(self.sidebar_role_button(everyone, handle, cx));
        }
        let creating = self.creating_role;
        let drag_layers = self.role_drag_layers(cx);
        paper(
            PaperProps {
                elevation: paper::embossed(3, 1),
                ..paper::default_props()
            },
            cx,
        )
        .id("space-role-edit-sidebar")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .border_l_0()
        .border_t_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .gap(theme_spacing(2.5))
        .w_full()
        .max_w(px(SIDEBAR_MAX_WIDTH))
        .py(theme_spacing(2.5))
        .px(theme_spacing(1.25))
        .overflow_y_scroll()
        .children(drag_layers)
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .child(
                    Button::new(
                        "space-role-edit-back",
                        t("settings:profile.avatar.draw.back"),
                        ButtonProps {
                            variant: Variant::Plain,
                            size: SizeValue::Size(Size::Sm),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ArrowLeft).weight(Weight::Fill))
                    .on_click(
                        cx.listener(|modal, _event, window, cx| {
                            modal.select_role(None, window, cx)
                        }),
                    ),
                )
                .child(
                    IconButton::new(
                        "space-role-edit-create",
                        Icon::new(IconName::Plus),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            disabled: creating,
                            ..icon_button::default_props(cx)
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
                .gap(theme_spacing(1.25))
                .when(can_drag && !view.reorderable.is_empty(), |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .px(theme_spacing(0.5))
                            .child(t("space:roles.hierarchy.dragToReorderHierarchy")),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(ROLE_BUTTON_GAP))
                        .children(buttons),
                ),
        )
        .into_any_element()
    }

    fn display_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let draft = self.role_draft.clone().unwrap_or(RoleDraft {
            name: String::new(),
            color: mutualzz_client::roles::DEFAULT_ROLE_COLOR.to_owned(),
            position: 0,
            allow: 0,
            hoist: false,
            mentionable: false,
        });
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let name_field = input_with_label(
            InputWithLabelProps {
                id: "space-role-name".into(),
                label: t("space:roles.display.roleName").into(),
                description: None,
                required: true,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.role_name,
            window,
            cx,
        );
        let color_modal = cx.weak_entity();
        let hoist_modal = cx.weak_entity();
        let mentionable_modal = cx.weak_entity();
        let divider = |cx: &mut Context<Self>| {
            mutualzz_ui::divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY)
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(5.0))
            .child(name_field)
            .child(divider(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(if breakpoint == Breakpoint::Xs {
                        0.125
                    } else {
                        0.5
                    }))
                    .child(
                        div()
                            .typography(COLOR_LABEL_LEVEL.resolve(breakpoint))
                            .font_weight(FontWeight::MEDIUM)
                            .child(t("space:roles.display.roleColor")),
                    )
                    .child(
                        InputColor::new(
                            "space-role-color",
                            draft.color.clone(),
                            InputColorProps {
                                size: SizeValue::Size(COLOR_INPUT_SIZE.resolve(breakpoint)),
                                full_width: true,
                                show_random: true,
                                ..InputColorProps::default()
                            },
                        )
                        .on_change(move |value, _window, cx| {
                            if !mutualzz_ui::is_valid_hex(&value) {
                                return;
                            }
                            let _ = color_modal.update(cx, |modal, cx| {
                                if let Some(draft) = modal.role_draft.as_mut() {
                                    draft.color = value.trim().to_owned();
                                }
                                cx.notify();
                            });
                        }),
                    ),
            )
            .child(divider(cx))
            .child(settings_toggle_row(
                "space-role-hoist",
                &t("space:roles.display.hoist"),
                None,
                draft.hoist,
                move |hoist, _window, cx| {
                    let _ = hoist_modal.update(cx, |modal, cx| {
                        if let Some(draft) = modal.role_draft.as_mut() {
                            draft.hoist = hoist;
                        }
                        cx.notify();
                    });
                },
                cx,
            ))
            .child(divider(cx))
            .child(settings_toggle_row(
                "space-role-mentionable",
                &t("space:roles.display.mentionable"),
                Some(&t("space:roles.display.mentionableHint")),
                draft.mentionable,
                move |mentionable, _window, cx| {
                    let _ = mentionable_modal.update(cx, |modal, cx| {
                        if let Some(draft) = modal.role_draft.as_mut() {
                            draft.mentionable = mentionable;
                        }
                        cx.notify();
                    });
                },
                cx,
            ))
            .into_any_element()
    }

    fn jump_to_permission_group(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.role_permission_search
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        let group_bounds = self.role_group_bounds.clone();
        self.role_group_jump = Some(crate::components::smooth_scroll::smooth_scroll_into_view(
            self.role_scroll.clone(),
            move |_handle| group_bounds.borrow().get(index).copied(),
            cx,
        ));
        cx.notify();
    }

    fn permissions_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let allow = self.role_draft.as_ref().map_or(0, |draft| draft.allow);
        let groups: Vec<&'static mutualzz_client::permission_groups::PermissionGroup> =
            mutualzz_client::permission_groups::SPACE_PERMISSION_GROUPS
                .iter()
                .collect();
        let search = self.role_permission_search.read(cx).text().to_owned();
        let visible =
            mutualzz_client::channel_overwrites::filter_permission_groups(&groups, &search);
        let options: Vec<SelectOption> = groups
            .iter()
            .map(|group| SelectOption {
                value: group.id.into(),
                label: group.title.into(),
                variant: None,
                content: None,
            })
            .collect();
        let group_ids: Vec<&'static str> = groups.iter().map(|group| group.id).collect();
        let jump = cx.weak_entity();
        let clear = cx.weak_entity();
        let group_count = visible.len();
        let group_elements: Vec<AnyElement> = visible
            .into_iter()
            .enumerate()
            .map(|(group_index, (group, items))| {
                let item_count = items.len();
                let rows: Vec<AnyElement> = items
                    .into_iter()
                    .enumerate()
                    .map(|(item_index, item)| {
                        let toggle = cx.weak_entity();
                        let bit = item.bit;
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .child(settings_toggle_row_with(
                                SharedString::from(format!("space-role-permission-{}", item.flag)),
                                ToggleRowProps {
                                    title: item.label.into(),
                                    description: Some(item.description.into()),
                                    checked: allow & bit == bit,
                                    disabled: false,
                                    before_switch: None,
                                    description_danger: (item.flag == "Administrator")
                                        .then(|| t("space:roles.permissions.flags.Administrator.descriptionDanger").into()),
                                },
                                move |_checked, _window, cx| {
                                    let _ = toggle.update(cx, |modal, cx| {
                                        if let Some(draft) = modal.role_draft.as_mut() {
                                            draft.allow ^= bit;
                                        }
                                        cx.notify();
                                    });
                                },
                                cx,
                            ))
                            .when(item_index + 1 < item_count, |column| {
                                column.child(
                                    mutualzz_ui::divider(DividerProps::default(), cx)
                                        .opacity(DIVIDER_OPACITY),
                                )
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .child(div().typography(TypographyLevel::BodyLg).child(group.title)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .children(rows),
                    )
                    .when(group_index + 1 < group_count, |column| {
                        column.child(
                            mutualzz_ui::divider(DividerProps::default(), cx)
                                .opacity(GROUP_DIVIDER_OPACITY),
                        )
                    })
                    .into_any_element()
            })
            .collect();
        let bounds_cell = self.role_group_bounds.clone();
        div()
            .flex()
            .flex_col()
            .justify_center()
            .pb(theme_spacing(10.0))
            .gap(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.5))
                    .mr(theme_spacing(5.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .gap(px(CONTROLS_GAP))
                            .child(
                                div()
                                    .flex_1()
                                    .on_key_down({
                                        let search = self.role_permission_search.clone();
                                        move |event: &gpui::KeyDownEvent, window, cx| {
                                            if event.keystroke.key == "escape" {
                                                search.update(cx, |input, cx| {
                                                    input.clear(window, cx)
                                                });
                                            }
                                        }
                                    })
                                    .child(
                                        Input::new(
                                            "space-role-permission-search",
                                            &self.role_permission_search,
                                            InputProps {
                                                full_width: true,
                                                ..InputProps::default()
                                            },
                                        )
                                        .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                                    ),
                            )
                            .when(groups.len() > 1, |row| {
                                row.child(
                                    Select::new(
                                        "space-role-permission-jump",
                                        SelectProps {
                                            size: SizeValue::Size(Size::Sm),
                                            ..SelectProps::default()
                                        },
                                        options,
                                        None,
                                    )
                                    .placeholder(t("space:roles.permissions.jumpToCategory"))
                                    .on_change(
                                        move |value, window, cx| {
                                            let Some(index) = group_ids
                                                .iter()
                                                .position(|id| *id == value.as_ref())
                                            else {
                                                return;
                                            };
                                            let _ = jump.update(cx, |modal, cx| {
                                                modal.jump_to_permission_group(index, window, cx)
                                            });
                                        },
                                    ),
                                )
                            }),
                    )
                    .child(
                        div().flex_none().mt(px(2.0)).child(
                            Button::new(
                                "space-role-clear-permissions",
                                t("space:roles.permissions.clear"),
                                ButtonProps {
                                    color: Color::Danger.into(),
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    disabled: allow == 0,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                let _ = clear.update(cx, |modal, cx| {
                                    if let Some(draft) = modal.role_draft.as_mut() {
                                        draft.allow = 0;
                                    }
                                    cx.notify();
                                });
                            }),
                        ),
                    ),
            )
            .when(group_count == 0, |column| {
                column.child(
                    div()
                        .text_color(theme.typography.colors.muted)
                        .text_center()
                        .py(theme_spacing(4.0))
                        .child(t("space:roles.permissions.emptySearch")),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.0))
                    .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, _window, _cx| {
                        *bounds_cell.borrow_mut() = children;
                    })
                    .children(group_elements),
            )
            .into_any_element()
    }

    fn manage_members_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let Some(role_id) = self.current_role.clone() else {
            return div().into_any_element();
        };
        let search = self.role_member_search.read(cx).text().to_owned();
        let members: Vec<KnownSpaceMember> = self
            .client_state
            .read(cx)
            .known_space_members(&self.space_id)
            .into_iter()
            .filter(|member| member.role_ids.iter().any(|id| id == &role_id))
            .filter(|member| member_matches(member, &search))
            .collect();
        let rows: Vec<AnyElement> = members
            .into_iter()
            .map(|member| {
                let remove_user = member.user_id.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.25))
                            .child(user_avatar(
                                member.user.as_ref(),
                                &self.rest,
                                MEMBER_AVATAR_SIZE,
                                false,
                                cx,
                            ))
                            .child(div().child(member.display_name()))
                            .child(
                                div()
                                    .text_color(muted)
                                    .child(member.username().unwrap_or_default().to_owned()),
                            ),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("role-member-remove-{}", member.user_id)),
                            Icon::new(IconName::X),
                            IconButtonProps {
                                variant: Variant::Solid,
                                color: Color::Neutral.into(),
                                size: SizeValue::Pixels(REMOVE_MEMBER_ICON_SIZE),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(cx.listener(
                            move |modal, _event, _window, cx| {
                                modal.remove_member_from_role(remove_user.clone(), cx)
                            },
                        )),
                    )
                    .into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        let add_role = role_id.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(5.0))
                    .child(
                        div().flex_1().child(
                            Input::new(
                                "space-role-member-search",
                                &self.role_member_search,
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
                            "space-role-add-members",
                            t("space:actions.addMembers"),
                            crate::components::button::default_props(),
                        )
                        .on_click(cx.listener(
                            move |_modal, _event, _window, cx| {
                                cx.emit(SpaceSettingsEvent::AddRoleMembers {
                                    role_id: add_role.clone(),
                                })
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .max_h(window.viewport_size().height * MEMBERS_MAX_HEIGHT_FRACTION)
                    .when(empty && search.is_empty(), |column| {
                        column.child(div().child(t("space:roles.members.emptyAssigned")))
                    })
                    .when(empty && !search.is_empty(), |column| {
                        column.child(div().child(t("space:roles.members.emptySearch")))
                    })
                    .children(rows),
            )
            .into_any_element()
    }

    pub(super) fn role_edit_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(role) = self.current_role_value(cx) else {
            self.current_role = None;
            return div().into_any_element();
        };
        let is_everyone = role.id == self.space_id;
        let members = self.members_with_role(&role.id, cx);
        let tab = self.role_tab;
        let dirty = self.role_draft != self.role_base;
        let sidebar = self.role_sidebar(cx);
        let content = match tab {
            RoleTab::Display => self.display_tab(window, cx),
            RoleTab::Permissions => self.permissions_tab(cx),
            RoleTab::ManageMembers => self.manage_members_tab(window, cx),
        };
        let tab_button = |id: &'static str,
                          label: String,
                          value: RoleTab,
                          disabled: bool,
                          cx: &mut Context<Self>| {
            Button::new(
                id,
                label,
                ButtonProps {
                    variant: Variant::Plain,
                    color: Color::Info.into(),
                    selected: tab == value,
                    disabled: tab == value || disabled,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(cx.listener(move |modal, _event, _window, cx| modal.set_role_tab(value, cx)))
        };
        let delete_role = role.id.clone();
        let delete_name = role.name.clone();
        let unsaved = dirty.then(|| {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            crate::components::channel_settings::unsaved_changes_bar(
                "space-role",
                self.updating_role,
                Rc::new(move |window, cx| {
                    let _ = reset.update(cx, |modal, cx| modal.reset_role(window, cx));
                }),
                Rc::new(move |window, cx| {
                    let _ = save.update(cx, |modal, cx| modal.save_role(window, cx));
                }),
                cx,
            )
        });
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .child(sidebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(theme_spacing(2.5))
                    .px(theme_spacing(4.0))
                    .py(theme_spacing(2.5))
                    .child(
                        div()
                            .id("space-role-edit-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap(theme_spacing(2.5))
                            .overflow_y_scroll()
                            .track_scroll(&self.role_scroll)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .child(div().font_family(MONOSPACE_FONT).child(t_args(
                                        "space:roles.editTitle",
                                        &[("name", &role.name)],
                                    )))
                                    .child(
                                        IconButton::new(
                                            "space-role-edit-delete",
                                            Icon::new(IconName::Trash).weight(Weight::Fill),
                                            IconButtonProps {
                                                size: SizeValue::Size(Size::Sm),
                                                color: Color::Danger.into(),
                                                ..icon_button::default_props(cx)
                                            },
                                        )
                                        .on_click(
                                            cx.listener(move |_modal, _event, _window, cx| {
                                                cx.emit(SpaceSettingsEvent::DeleteRole {
                                                    role_id: delete_role.clone(),
                                                    role_name: delete_name.clone(),
                                                })
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(TAB_GAP))
                                    .child(tab_button(
                                        "space-role-tab-display",
                                        t("space:roles.tabs.display").to_owned(),
                                        RoleTab::Display,
                                        is_everyone,
                                        cx,
                                    ))
                                    .child(tab_button(
                                        "space-role-tab-permissions",
                                        t("space:roles.tabs.permissions").to_owned(),
                                        RoleTab::Permissions,
                                        false,
                                        cx,
                                    ))
                                    .child(tab_button(
                                        "space-role-tab-members",
                                        if is_everyone {
                                            t("space:roles.tabs.manageMembers").to_owned()
                                        } else {
                                            format!(
                                                "{} ({members})",
                                                t("space:roles.tabs.manageMembers")
                                            )
                                        },
                                        RoleTab::ManageMembers,
                                        is_everyone,
                                        cx,
                                    )),
                            )
                            .child(
                                mutualzz_ui::divider(DividerProps::default(), cx)
                                    .opacity(DIVIDER_OPACITY),
                            )
                            .child(content),
                    )
                    .children(unsaved),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_search_is_case_sensitive_on_display_name_or_username() {
        let member = KnownSpaceMember {
            user_id: "1".to_owned(),
            nickname: Some("Azzy".to_owned()),
            user: None,
            role_ids: Vec::new(),
        };
        assert!(member_matches(&member, ""));
        assert!(member_matches(&member, "zz"));
        assert!(!member_matches(&member, "azzy"));
    }
}
