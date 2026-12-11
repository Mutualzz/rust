use gpui::{
    Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::PERMISSION_MANAGE_ROLES;
use mutualzz_client::roles::{ManageCheck, can_manage_member};
use mutualzz_client::{ClientState, KnownSpaceMember, RestClient};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::MemberRoleChange;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, Input, InputProps, InputState,
    InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, dynamic_elevation, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};

pub const MAX_BULK_MEMBERS: usize = 30;
const MODAL_WIDTH_FRACTION: f32 = 0.35;
const MODAL_HEIGHT_FRACTION: f32 = 0.75;
const MODAL_MIN_WIDTH: f32 = 352.0;
const MODAL_RADIUS: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_HOVER_ELEVATION: i8 = 6;
const DISABLED_OPACITY: f32 = 0.5;
const AVATAR_SIZE: f32 = 36.0;

pub enum RoleAddMembersEvent {
    Close,
}

pub struct SpaceRoleAddMembersModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    role_id: String,
    search: Entity<InputState>,
    selected: Vec<String>,
    pending: bool,
    _subscription: Subscription,
}

impl EventEmitter<RoleAddMembersEvent> for SpaceRoleAddMembersModal {}

pub fn eligible_member_matches(member: &KnownSpaceMember, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || member.display_name().to_lowercase().contains(&query)
        || member
            .username()
            .is_some_and(|username| username.to_lowercase().contains(&query))
}

impl SpaceRoleAddMembersModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        role_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.members.searchPlaceholder"))
        });
        crate::stores::member_search::request_role(&client_state, &space_id, &space_id, cx);
        let subscription = cx.subscribe(&search, |modal, input, _event: &InputStateEvent, cx| {
            let query = input.read(cx).text().to_owned();
            crate::stores::member_search::search(&modal.client_state, &modal.space_id, &query, cx);
            cx.notify();
        });
        Self {
            rest,
            client_state,
            space_id,
            role_id,
            search,
            selected: Vec::new(),
            pending: false,
            _subscription: subscription,
        }
    }

    fn role_name(&self, cx: &gpui::App) -> String {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.roles.as_ref())
            .and_then(|roles| roles.iter().find(|role| role.id == self.role_id))
            .map(|role| mutualzz_client::role_name_plain(&role.name))
            .unwrap_or_default()
    }

    fn eligible_members(&self, cx: &gpui::App) -> Vec<KnownSpaceMember> {
        let state = self.client_state.read(cx);
        let Some(space) = state.spaces.iter().find(|space| space.id == self.space_id) else {
            return Vec::new();
        };
        let Some(actor_id) = state.current_user.as_ref().map(|user| user.id.clone()) else {
            return Vec::new();
        };
        let actor_role_ids = state
            .own_space_member(&self.space_id)
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let actor_permissions = state.own_space_permissions(&self.space_id);
        state
            .known_space_members(&self.space_id)
            .into_iter()
            .filter(|member| !member.role_ids.iter().any(|id| id == &self.role_id))
            .filter(|member| {
                can_manage_member(
                    &ManageCheck {
                        space,
                        actor_id: &actor_id,
                        actor_role_ids: &actor_role_ids,
                        actor_permissions,
                        target_id: &member.user_id,
                        target_role_ids: &member.role_ids,
                    },
                    PERMISSION_MANAGE_ROLES,
                )
            })
            .collect()
    }

    fn toggle(&mut self, user_id: &str, cx: &mut Context<Self>) {
        if let Some(index) = self.selected.iter().position(|id| id == user_id) {
            self.selected.remove(index);
        } else if self.selected.len() < MAX_BULK_MEMBERS {
            self.selected.push(user_id.to_owned());
        }
        cx.notify();
    }

    fn add_members(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() || self.pending {
            return;
        }
        let user_ids = self.selected.clone();
        let role_name = self.role_name(cx);
        let changes: Vec<MemberRoleChange> = user_ids
            .iter()
            .map(|user_id| MemberRoleChange {
                space_id: self.space_id.clone(),
                user_id: user_id.clone(),
                role_id: self.role_id.clone(),
            })
            .collect();
        self.client_state.update(cx, |state, cx| {
            for change in changes.iter().cloned() {
                state.change_member_role(change, true);
            }
            cx.notify();
        });
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let role_id = self.role_id.clone();
        let request_ids = user_ids.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.add_role_members(&space_id, &role_id, &request_ids)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(()) => {
                        super::role_members::invalidate_role_members(
                            &modal.space_id,
                            &modal.role_id,
                            cx,
                        );
                        let count = user_ids.len();
                        crate::components::toast::show_success(
                            t_count(
                                "space:roles.members.addSuccess",
                                count as i64,
                                &[("roleName", &role_name)],
                            ),
                            cx,
                        );
                        cx.emit(RoleAddMembersEvent::Close);
                    }
                    Err(_error) => {
                        modal.client_state.update(cx, |state, cx| {
                            for change in changes {
                                state.change_member_role(change, false);
                            }
                            cx.notify();
                        });
                        crate::components::toast::show_error(
                            t("space:roles.members.addFailed"),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for SpaceRoleAddMembersModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let secondary = theme.typography.colors.secondary;
        let hover = dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION);
        let viewport = window.viewport_size();
        let role_name = self.role_name(cx);
        let eligible = self.eligible_members(cx);
        let query = self.search.read(cx).text().to_owned();
        let members: Vec<KnownSpaceMember> = eligible
            .iter()
            .filter(|member| eligible_member_matches(member, &query))
            .cloned()
            .collect();
        let at_limit = self.selected.len() >= MAX_BULK_MEMBERS;
        let rows: Vec<gpui::AnyElement> = members
            .iter()
            .map(|member| {
                let selected = self.selected.contains(&member.user_id);
                let disabled = !selected && at_limit;
                let toggle_user = member.user_id.clone();
                let check_user = member.user_id.clone();
                let check_modal = cx.weak_entity();
                div()
                    .id(SharedString::from(format!(
                        "role-add-member-{}",
                        member.user_id
                    )))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .p(theme_spacing(2.5))
                    .rounded(px(ROW_RADIUS))
                    .when(disabled, |row| {
                        row.opacity(DISABLED_OPACITY).cursor_not_allowed()
                    })
                    .when(!disabled, |row| {
                        row.cursor_pointer().hover(move |style| style.bg(hover))
                    })
                    .on_click(cx.listener(move |modal, _event, _window, cx| {
                        if !disabled {
                            modal.toggle(&toggle_user, cx)
                        }
                    }))
                    .child(
                        Checkbox::new(
                            SharedString::from(format!("role-add-member-check-{}", member.user_id)),
                            CheckboxProps {
                                checked: selected,
                                disabled,
                                ..CheckboxProps::default()
                            },
                        )
                        .on_change(move |_checked, _window, cx| {
                            if disabled {
                                return;
                            }
                            let _ =
                                check_modal.update(cx, |modal, cx| modal.toggle(&check_user, cx));
                        }),
                    )
                    .child(user_avatar_with_cosmetics(
                        member.user.as_ref(),
                        &self.rest,
                        AVATAR_SIZE,
                        false,
                        AvatarCosmetics {
                            member: member.equipped_cosmetics.as_ref(),
                            ..AvatarCosmetics::default()
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.25))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(member.display_name()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .child(format!("@{}", member.username().unwrap_or_default())),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        let selected_count = self.selected.len();
        let pending = self.pending;
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .h(viewport.height * MODAL_HEIGHT_FRACTION)
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .min_w(px(MODAL_MIN_WIDTH))
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .p(theme_spacing(4.0))
                .gap(theme_spacing(2.5))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::H4)
                                .font_weight(FontWeight::BOLD)
                                .child(t("space:actions.addMembers")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(secondary)
                                .child(t_args(
                                    "space:roles.members.addDescription",
                                    &[("max", &MAX_BULK_MEMBERS), ("roleName", &role_name)],
                                )),
                        )
                        .when(selected_count > 0, |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .child(t_args(
                                        "space:roles.members.selectedCount",
                                        &[
                                            ("selected", &selected_count),
                                            ("max", &MAX_BULK_MEMBERS),
                                        ],
                                    )),
                            )
                        }),
                )
                .child(
                    Input::new(
                        "role-add-members-search",
                        &self.search,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                )
                .child(
                    div()
                        .id("role-add-members-list")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .gap(theme_spacing(1.25))
                        .overflow_y_scroll()
                        .when(eligible.is_empty(), |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(t("space:roles.members.noEligible")),
                            )
                        })
                        .when(!eligible.is_empty() && members.is_empty(), |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(t("space:roles.members.emptySearch")),
                            )
                        })
                        .children(rows),
                ),
        )
        .child(
            paper(
                PaperProps {
                    elevation: paper::embossed(5, 3),
                    ..paper::default_props()
                },
                cx,
            )
            .border_b_0()
            .border_l_0()
            .border_r_0()
            .flex_row()
            .flex_none()
            .gap(theme_spacing(2.5))
            .p(theme_spacing(4.0))
            .child(
                Button::new(
                    "role-add-members-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Neutral.into(),
                        disabled: pending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(
                    cx.listener(|_modal, _event, _window, cx| cx.emit(RoleAddMembersEvent::Close)),
                ),
            )
            .child(
                Button::new(
                    "role-add-members-confirm",
                    if selected_count > 0 {
                        t_count(
                            "space:actions.addMembersCount",
                            (selected_count) as i64,
                            &[],
                        )
                    } else {
                        t("common:add").to_owned()
                    },
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Primary.into(),
                        disabled: selected_count == 0 || pending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| modal.add_members(cx))),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eligible_search_ignores_case_and_trims() {
        let member = KnownSpaceMember {
            user_id: "1".to_owned(),
            nickname: Some("Azzy".to_owned()),
            user: None,
            role_ids: Vec::new(),
            equipped_cosmetics: None,
        };
        assert!(eligible_member_matches(&member, " AZZ "));
        assert!(!eligible_member_matches(&member, "bob"));
    }
}
