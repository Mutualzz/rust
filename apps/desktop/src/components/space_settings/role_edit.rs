use std::rc::Rc;

use gpui::{AnyElement, App, Bounds, Context, Pixels, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::channel_overwrites::filter_permission_groups;
use mutualzz_client::permission_groups::{PermissionGroup, SPACE_PERMISSION_GROUPS};
use mutualzz_client::permissions::{PERMISSION_MANAGE_ROLES, has_permission};
use mutualzz_client::roles::RoleDraft;
use mutualzz_i18n::t;
use mutualzz_protocol::Role;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, InputColor, InputColorProps,
    OptionContent, Select, SelectOption, SelectProps, StyledTypography, Tooltip, TooltipPlacement,
    TooltipProps, icon_slot,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use super::role_preview::{RolePreviewProps, role_preview};
use super::roles::{RoleTab, role_color};
use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::input_with_label::{
    InputWithLabelProps, LabeledField, input_size, input_with_label, labeled_field,
};
use crate::components::permissions::permission_editor_controls::{
    jump_to_group, permission_bar, permission_editor_controls,
};
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::settings_tabs::settings_tabs;
use crate::components::settings::state::{leave, register_draft};
use crate::components::settings::sticky_top::sticky_top;
use crate::components::settings::types::SettingsDraft;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_toggle_row_with,
};
use crate::components::{button, icon_button, toast, tooltip};

const ROLE_SELECT_WIDTH: f32 = 260.0;
const OPTION_ICON_SIZE: f32 = 16.0;
const LOCK_SIZE: f32 = 16.0;

fn top_tooltip(id: &'static str, text: String) -> Tooltip {
    Tooltip::new(
        id,
        TooltipProps {
            placement: TooltipPlacement::Top,
            ..tooltip::props(text)
        },
    )
}

impl SpaceSettingsModal {
    fn current_role_value(&self, cx: &App) -> Option<Role> {
        let role_id = self.current_role.as_ref()?;
        self.space(cx)?
            .roles
            .as_ref()?
            .iter()
            .find(|role| &role.id == role_id)
            .cloned()
    }

    fn change_role_draft(&mut self, change: impl FnOnce(&mut RoleDraft), cx: &mut Context<Self>) {
        if let Some(draft) = self.role_draft.as_mut() {
            change(draft);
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
        let patch = draft.patch_against(&base);
        if self.updating_role || patch.is_empty() {
            return;
        }
        let window_handle = window.window_handle();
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
                        Ok(role) => modal.apply_saved_role(role, window, cx),
                        Err(_error) => toast::show_error(t("space:roles.saveFailed"), cx),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn apply_saved_role(&mut self, role: Role, window: &mut Window, cx: &mut Context<Self>) {
        let role_id = role.id.clone();
        let next = RoleDraft::from_role(&role);
        self.client_state.update(cx, |state, cx| {
            state.upsert_role(role);
            cx.notify();
        });
        if self.current_role.as_deref() != Some(role_id.as_str()) {
            return;
        }
        self.role_base = Some(next.clone());
        self.role_draft = Some(next.clone());
        self.role_name
            .update(cx, |input, cx| input.set_content(next.name, window, cx));
    }

    fn leave_role(&mut self, next: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.settings.clone();
        let modal = cx.weak_entity();
        leave(
            &settings,
            Rc::new(move |window, cx| {
                let modal = modal.clone();
                let next = next.clone();
                window.defer(cx, move |window, cx| {
                    let _ = modal.update(cx, |modal, cx| modal.select_role(next, window, cx));
                });
            }),
            window,
            cx,
        );
    }

    fn role_select(&self, role: &Role, cx: &mut Context<Self>) -> AnyElement {
        let primary_text = cx.theme().typography.colors.primary;
        let space_id = self.space_id.clone();
        let roles: Vec<Role> = self
            .role_hierarchy_view(cx)
            .map(|view| {
                view.fixed
                    .into_iter()
                    .chain(view.reorderable)
                    .chain(view.everyone)
                    .collect()
            })
            .unwrap_or_default();
        let options: Vec<SelectOption> = roles
            .into_iter()
            .map(|option| {
                let is_everyone = option.id == space_id;
                let label: SharedString = if is_everyone {
                    t("space:roles.defaultPermissions").into()
                } else {
                    option.name.clone().into()
                };
                let color = role_color(&option).unwrap_or(primary_text);
                let content_label = label.clone();
                let content: OptionContent = Rc::new(move || {
                    let icon = if is_everyone {
                        icon_slot(
                            OPTION_ICON_SIZE,
                            Icon::new(IconName::UsersFour).weight(Weight::Fill),
                        )
                    } else {
                        icon_slot(
                            OPTION_ICON_SIZE,
                            Icon::new(IconName::Shield).weight(Weight::Fill),
                        )
                        .text_color(color)
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .min_w_0()
                        .gap(theme_spacing(2.0))
                        .child(icon)
                        .child(div().min_w_0().truncate().child(content_label.clone()))
                        .into_any_element()
                });
                SelectOption {
                    value: option.id.clone().into(),
                    label,
                    variant: None,
                    content: Some(content),
                }
            })
            .collect();
        let modal = cx.weak_entity();
        let current = role.id.clone();
        div()
            .flex()
            .flex_col()
            .w(px(ROLE_SELECT_WIDTH))
            .min_w_0()
            .child(
                Select::new(
                    "space-role-select",
                    SelectProps {
                        color: ColorValue::Theme(Color::Neutral),
                        variant: Variant::Soft,
                        ..SelectProps::default()
                    },
                    options,
                    Some(role.id.clone().into()),
                )
                .on_change(move |value, window, cx| {
                    if value.as_ref() == current {
                        return;
                    }
                    let next = value.to_string();
                    let _ = modal.update(cx, |modal, cx| modal.leave_role(Some(next), window, cx));
                }),
            )
            .into_any_element()
    }

    fn role_header(&self, role: &Role, can_delete: bool, cx: &mut Context<Self>) -> AnyElement {
        let delete_id = role.id.clone();
        let delete_name = role.name.clone();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(
                top_tooltip("space-role-back-tooltip", t("common:back")).child(
                    IconButton::new(
                        "space-role-back",
                        Icon::new(IconName::ArrowLeft).weight(Weight::Bold),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(t("common:back"))
                    .on_click(
                        cx.listener(|modal, _event, window, cx| modal.leave_role(None, window, cx)),
                    ),
                ),
            )
            .child(self.role_select(role, cx))
            .child(div().flex_1())
            .when(can_delete, |row| {
                row.child(
                    top_tooltip("space-role-delete-tooltip", t("space:actions.deleteRole")).child(
                        IconButton::new(
                            "space-role-delete",
                            Icon::new(IconName::Trash).weight(Weight::Fill),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Danger.into(),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("space:actions.deleteRole"))
                        .on_click(cx.listener(
                            move |_modal, _event, _window, cx| {
                                cx.emit(SpaceSettingsEvent::DeleteRole {
                                    role_id: delete_id.clone(),
                                    role_name: delete_name.clone(),
                                })
                            },
                        )),
                    ),
                )
            })
            .into_any_element()
    }

    fn display_tab(
        &mut self,
        draft: &RoleDraft,
        can_edit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let preview = {
            let state = self.client_state.read(cx);
            state.current_user.as_ref().map(|account| {
                role_preview(
                    RolePreviewProps {
                        draft,
                        account,
                        status: state.current_status(),
                        rest: &self.rest,
                    },
                    cx,
                )
            })
        };
        let name_field = input_with_label(
            InputWithLabelProps {
                id: "space-role-name".into(),
                label: t("space:roles.display.roleName").into(),
                description: None,
                required: true,
                api_error: None,
                disabled: !can_edit,
                end_decorator: None,
            },
            &self.role_name,
            window,
            cx,
        );
        let color_modal = cx.weak_entity();
        let color_input = InputColor::new(
            "space-role-color",
            draft.color.clone(),
            InputColorProps {
                size: SizeValue::Size(input_size(window)),
                full_width: true,
                show_random: true,
                disabled: !can_edit,
                ..InputColorProps::default()
            },
        )
        .on_change(move |value, _window, cx| {
            if !mutualzz_ui::is_valid_hex(&value) {
                return;
            }
            let color = value.trim().to_owned();
            let _ = color_modal.update(cx, |modal, cx| {
                modal.change_role_draft(|draft| draft.color = color, cx)
            });
        })
        .into_any_element();
        let color_field = labeled_field(
            LabeledField {
                label: t("space:roles.display.roleColor").into(),
                description: None,
                required: false,
                api_error: None,
            },
            color_input,
            window,
            cx,
        );
        let hoist_modal = cx.weak_entity();
        let hoist = settings_toggle_row_with(
            "space-role-hoist",
            ToggleRowProps {
                title: t("space:roles.display.hoist").into(),
                description: None,
                checked: draft.hoist,
                disabled: !can_edit,
                before_switch: None,
                description_danger: None,
            },
            move |hoist, _window, cx| {
                let _ = hoist_modal.update(cx, |modal, cx| {
                    modal.change_role_draft(|draft| draft.hoist = hoist, cx)
                });
            },
            cx,
        )
        .into_any_element();
        let mentionable_modal = cx.weak_entity();
        let mentionable = settings_toggle_row_with(
            "space-role-mentionable",
            ToggleRowProps {
                title: t("space:roles.display.mentionable").into(),
                description: Some(t("space:roles.display.mentionableHint").into()),
                checked: draft.mentionable,
                disabled: !can_edit,
                before_switch: None,
                description_danger: None,
            },
            move |mentionable, _window, cx| {
                let _ = mentionable_modal.update(cx, |modal, cx| {
                    modal.change_role_draft(|draft| draft.mentionable = mentionable, cx)
                });
            },
            cx,
        )
        .into_any_element();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .children(preview)
            .child(settings_section(
                "",
                vec![name_field, color_field, hoist, mentionable],
                cx,
            ))
            .into_any_element()
    }

    fn jump_to_permission_group(
        &mut self,
        group_id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = SPACE_PERMISSION_GROUPS
            .iter()
            .position(|group| group.id == group_id)
        else {
            return;
        };
        self.role_permission_search
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        let scroll = self.settings.read(cx).scroll().clone();
        self.role_group_jump = Some(jump_to_group(
            scroll,
            self.role_group_bounds.clone(),
            index,
            cx,
        ));
        cx.notify();
    }

    fn permissions_tab(
        &mut self,
        draft: &RoleDraft,
        can_edit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let allow = draft.allow;
        let muted = cx.theme().typography.colors.muted;
        let groups: Vec<&'static PermissionGroup> = SPACE_PERMISSION_GROUPS.iter().collect();
        let search = self.role_permission_search.read(cx).text().to_owned();
        let visible = filter_permission_groups(&groups, &search);
        let nothing_found = visible.is_empty();
        let sections: Vec<AnyElement> = visible
            .into_iter()
            .map(|(group, items)| {
                let rows = items
                    .into_iter()
                    .map(|item| {
                        let toggle = cx.weak_entity();
                        let bit = item.bit;
                        settings_toggle_row_with(
                            SharedString::from(format!("space-role-permission-{}", item.flag)),
                            ToggleRowProps {
                                title: item.label.into(),
                                description: Some(item.description.into()),
                                checked: allow & bit == bit,
                                disabled: !can_edit,
                                before_switch: None,
                                description_danger: (item.flag == "Administrator").then(|| {
                                    t("space:roles.permissions.flags.Administrator.descriptionDanger")
                                        .into()
                                }),
                            },
                            move |_checked, _window, cx| {
                                let _ = toggle.update(cx, |modal, cx| {
                                    modal.change_role_draft(|draft| draft.allow ^= bit, cx)
                                });
                            },
                            cx,
                        )
                        .into_any_element()
                    })
                    .collect();
                settings_section(group.title, rows, cx).into_any_element()
            })
            .collect();
        let jump = cx.weak_entity();
        let bar = permission_bar(cx)
            .child(permission_editor_controls(
                "space-role-permission-search",
                &self.role_permission_search,
                &groups,
                move |group_id, window, cx| {
                    let _ = jump.update(cx, |modal, cx| {
                        modal.jump_to_permission_group(group_id, window, cx)
                    });
                },
            ))
            .child(
                div().flex_none().child(
                    Button::new(
                        "space-role-clear-permissions",
                        t("space:roles.permissions.clear"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            disabled: !can_edit || allow == 0,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| {
                        modal.change_role_draft(|draft| draft.allow = 0, cx)
                    })),
                ),
            )
            .into_any_element();
        let bounds_cell = self.role_group_bounds.clone();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(5.0))
            .on_children_prepainted(move |children: Vec<Bounds<Pixels>>, _window, _cx| {
                *bounds_cell.borrow_mut() = children;
            })
            .when(nothing_found, |column| {
                column.child(
                    div()
                        .text_color(muted)
                        .text_center()
                        .py(theme_spacing(4.0))
                        .child(t("space:roles.permissions.emptySearch")),
                )
            })
            .children(sections)
            .into_any_element();
        let scroll = self.settings.read(cx).scroll().clone();
        sticky_top(
            "space-role-permission-bar",
            &scroll,
            theme_spacing(5.0),
            bar,
            content,
            window,
            cx,
        )
    }

    pub(super) fn role_edit_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let role = self.current_role_value(cx)?;
        let draft = self.role_draft.clone()?;
        let is_everyone = role.id == self.space_id;
        let can_edit = self.can_edit_role(&role, cx);
        if self.role_draft != self.role_base {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.updating_role,
                    can_save: !draft.name.trim().is_empty(),
                    on_save: Rc::new(move |window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_role(window, cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_role(window, cx));
                    }),
                },
                cx,
            );
        }
        let header = self.role_header(&role, can_edit && !is_everyone, cx);
        let content = match self.role_tab {
            RoleTab::Display => self.display_tab(&draft, can_edit, window, cx),
            RoleTab::Permissions => self.permissions_tab(&draft, can_edit, window, cx),
            RoleTab::Members => self.role_members_tab(&role, can_edit, window, cx),
        };
        let muted = cx.theme().typography.colors.muted;
        let locked = (!can_edit).then(|| {
            settings_card(cx)
                .flex_row()
                .items_center()
                .child(icon_slot(
                    LOCK_SIZE,
                    Icon::new(IconName::Lock).weight(Weight::Fill),
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("space:roles.hierarchy.cantEditRole")),
                )
        });
        let tabs = (!is_everyone).then(|| {
            let members_label = t("space:roles.tabs.members");
            let modal = cx.weak_entity();
            settings_tabs(
                "space-role-tabs",
                vec![
                    (RoleTab::Display, t("space:roles.tabs.display").into()),
                    (
                        RoleTab::Permissions,
                        t("space:roles.tabs.permissions").into(),
                    ),
                    (
                        RoleTab::Members,
                        match self.member_count(&role.id, cx) {
                            Some(count) => format!("{members_label} ({count})").into(),
                            None => members_label.into(),
                        },
                    ),
                ],
                self.role_tab,
                Rc::new(move |tab, _window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.role_tab = tab;
                        cx.notify();
                    });
                }),
                cx,
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(4.0))
                .child(header)
                .children(locked)
                .children(tabs)
                .child(content)
                .into_any_element(),
        )
    }

    pub fn can_edit_role(&self, role: &Role, cx: &App) -> bool {
        let permissions = self
            .client_state
            .read(cx)
            .own_space_permissions(&self.space_id);
        has_permission(permissions, PERMISSION_MANAGE_ROLES)
            && self
                .role_hierarchy_view(cx)
                .is_some_and(|view| view.hierarchy.can_assign(role))
    }
}
