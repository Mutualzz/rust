use std::cell::Cell;
use std::collections::HashMap;
use std::time::Duration;

use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::KnownSpaceMember;
use mutualzz_client::permissions::PERMISSION_MANAGE_ROLES;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::role_members::{RoleMemberCounts, RoleMembers};
use mutualzz_client::roles::{ManageCheck, can_manage_member};
use mutualzz_i18n::t;
use mutualzz_protocol::{MemberRoleChange, Role};
use mutualzz_ui::{
    ActiveTheme, Button, IconButton, IconButtonProps, Input, InputProps, StyledTypography, Tooltip,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::settings::settings_card::flush_settings_card;
use crate::components::settings::virtual_rows::{VirtualRowsProps, virtual_rows};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::components::{button, icon_button, toast, tooltip};
use crate::stores::query_client;

const SEARCH_DELAY: Duration = Duration::from_millis(300);
const MAX_QUERY_LENGTH: usize = 32;
const ROW_HEIGHT: f32 = 56.0;
const AVATAR_SIZE: f32 = 36.0;
const SKELETON_COUNT: usize = 4;
const COUNTS_KEY: &str = "space-role-member-counts";
const MEMBERS_KEY: &str = "space-role-members";

pub fn invalidate_role_members(space_id: &str, role_id: &str, cx: &mut gpui::App) {
    query_client::invalidate(&[COUNTS_KEY, space_id], cx);
    query_client::invalidate(&[MEMBERS_KEY, space_id, role_id], cx);
}

impl SpaceSettingsModal {
    fn member_counts_key(&self) -> QueryKey {
        QueryKey::new([COUNTS_KEY, &self.space_id])
    }

    fn role_members_key(&self, role_id: &str) -> QueryKey {
        QueryKey::new([
            MEMBERS_KEY,
            &self.space_id,
            role_id,
            &self.role_member_query,
        ])
    }

    pub(super) fn ensure_member_counts(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure::<RoleMemberCounts, _, _>(
            &self.member_counts_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.role_member_counts(&space_id).await }
            },
            cx,
        );
    }

    pub(super) fn member_count(&self, role_id: &str, cx: &gpui::App) -> Option<u64> {
        query_client::data::<RoleMemberCounts>(&self.member_counts_key(), cx)
            .map(|counts| counts.get(role_id).copied().unwrap_or_default())
    }

    pub(super) fn debounce_role_member_search(&mut self, cx: &mut Context<Self>) {
        self.role_member_search_task = Some(cx.spawn(async move |modal, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let _ = modal.update(cx, |modal, cx| {
                let query: String = modal
                    .role_member_search
                    .read(cx)
                    .text()
                    .trim()
                    .chars()
                    .take(MAX_QUERY_LENGTH)
                    .collect();
                modal.role_member_query = query.trim().to_owned();
                cx.notify();
            });
        }));
    }

    fn ensure_role_members(&self, role_id: &str, cx: &mut Context<Self>) {
        let key = self.role_members_key(role_id);
        let count_key = key.clone();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let role_id = role_id.to_owned();
        let search = self.role_member_query.clone();
        query_client::ensure_finished_with_app(
            &key,
            QueryOptions::default(),
            move |cx| {
                let loaded_pages = query_client::data::<RoleMembers>(&count_key, cx)
                    .map_or(1, |members| members.pages.len().max(1));
                let rest = rest.clone();
                let space_id = space_id.clone();
                let role_id = role_id.clone();
                let search = search.clone();
                async move {
                    let mut members = RoleMembers::new();
                    for _page in 0..loaded_pages {
                        let Some(offset) = members.next_offset() else {
                            break;
                        };
                        members.pages.push(
                            rest.role_members(&space_id, &role_id, offset, &search)
                                .await?,
                        );
                    }
                    Ok(members)
                }
            },
            |members, _cx| members,
            cx,
        );
    }

    fn load_more_role_members(&mut self, role_id: String, cx: &mut Context<Self>) {
        if self.loading_more_role_members {
            return;
        }
        let key = self.role_members_key(&role_id);
        if query_client::state(&key, cx).is_fetching {
            return;
        }
        let Some(offset) =
            query_client::data::<RoleMembers>(&key, cx).and_then(RoleMembers::next_offset)
        else {
            return;
        };
        self.loading_more_role_members = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let search = self.role_member_query.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.role_members(&space_id, &role_id, offset, &search)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.loading_more_role_members = false;
                if let Ok(page) = result {
                    query_client::update_data::<RoleMembers>(
                        &key,
                        |members| {
                            if members.next_offset() == Some(offset) {
                                members.pages.push(page);
                            }
                        },
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_member_from_role(
        &mut self,
        role_id: String,
        user_id: String,
        cx: &mut Context<Self>,
    ) {
        if !self.removing_role_members.insert(user_id.clone()) {
            return;
        }
        let change = MemberRoleChange {
            space_id: self.space_id.clone(),
            user_id: user_id.clone(),
            role_id: role_id.clone(),
        };
        self.client_state.update(cx, |state, cx| {
            state.change_member_role(change.clone(), false);
            cx.notify();
        });
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.remove_member_role(&space_id, &user_id, &role_id).await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.removing_role_members.remove(&change.user_id);
                invalidate_role_members(&change.space_id, &change.role_id, cx);
                if result.is_err() {
                    modal.client_state.update(cx, |state, cx| {
                        state.change_member_role(change, true);
                        cx.notify();
                    });
                    toast::show_error(t("space:roles.members.removeFailed"), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn removable_members(
        &self,
        members: &HashMap<String, KnownSpaceMember>,
        can_edit: bool,
        cx: &gpui::App,
    ) -> Vec<String> {
        let state = self.client_state.read(cx);
        let Some(space) = state.spaces.iter().find(|space| space.id == self.space_id) else {
            return Vec::new();
        };
        let Some(actor) = state.current_user.as_ref().filter(|_actor| can_edit) else {
            return Vec::new();
        };
        let actor_role_ids = state
            .own_space_member(&self.space_id)
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let actor_permissions = state.own_space_permissions(&self.space_id);
        members
            .values()
            .filter(|member| {
                can_manage_member(
                    &ManageCheck {
                        space,
                        actor_id: &actor.id,
                        actor_role_ids: &actor_role_ids,
                        actor_permissions,
                        target_id: &member.user_id,
                        target_role_ids: &member.role_ids,
                    },
                    PERMISSION_MANAGE_ROLES,
                )
            })
            .map(|member| member.user_id.clone())
            .collect()
    }

    fn receive_role_members(&mut self, members: &RoleMembers, cx: &mut Context<Self>) {
        let received = Some(members.version());
        if self.received_role_members == received {
            return;
        }
        self.received_role_members = received;
        let space_id = self.space_id.clone();
        let payloads = members.members().cloned().collect();
        self.client_state.update(cx, |state, _cx| {
            state.receive_space_members(&space_id, payloads);
        });
    }

    pub(super) fn role_members_tab(
        &mut self,
        role: &Role,
        can_edit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.ensure_role_members(&role.id, cx);
        let key = self.role_members_key(&role.id);
        let loaded = query_client::data::<RoleMembers>(&key, cx).cloned();
        if let Some(loaded) = loaded.as_ref() {
            self.receive_role_members(loaded, cx);
        }
        let is_loading = loaded.is_none() && !query_client::state(&key, cx).is_error();
        let known: HashMap<String, KnownSpaceMember> = self
            .client_state
            .read(cx)
            .known_space_members(&self.space_id)
            .into_iter()
            .map(|member| (member.user_id.clone(), member))
            .collect();
        let members: HashMap<String, KnownSpaceMember> = loaded
            .iter()
            .flat_map(|loaded| loaded.members())
            .filter_map(|member| known.get(&member.user_id))
            .filter(|member| member.role_ids.contains(&role.id))
            .map(|member| (member.user_id.clone(), member.clone()))
            .collect();
        let mut seen = std::collections::HashSet::new();
        let user_ids: Vec<String> = loaded
            .iter()
            .flat_map(|loaded| loaded.members())
            .map(|member| member.user_id.clone())
            .filter(|user_id| members.contains_key(user_id) && seen.insert(user_id.clone()))
            .collect();
        let removable = self.removable_members(&members, can_edit, cx);
        let reached_end = Cell::new(false);
        let rows = (!user_ids.is_empty()).then(|| {
            let scroll = self.settings.read(cx).scroll().clone();
            let modal = cx.weak_entity();
            virtual_rows(
                VirtualRowsProps {
                    id: "space-role-member-rows".into(),
                    scroll: &scroll,
                    row_count: user_ids.len(),
                    row_height: ROW_HEIGHT,
                    row_gap: 0.0,
                },
                |index, _window, cx| {
                    if index + 1 == user_ids.len() {
                        reached_end.set(true);
                    }
                    let user_id = &user_ids[index];
                    let member = &members[user_id];
                    let muted = cx.theme().typography.colors.muted;
                    let remove = removable.contains(user_id).then(|| {
                        let remove_modal = modal.clone();
                        let remove_role = role.id.clone();
                        let remove_user = user_id.clone();
                        Tooltip::new(
                            SharedString::from(format!("role-member-remove-tip-{user_id}")),
                            TooltipProps {
                                placement: TooltipPlacement::Top,
                                ..tooltip::props(t("space:roles.members.removeFromRole"))
                            },
                        )
                        .child(
                            IconButton::new(
                                SharedString::from(format!("role-member-remove-{user_id}")),
                                Icon::new(IconName::X),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    color: Color::Danger.into(),
                                    size: SizeValue::Size(Size::Sm),
                                    disabled: self.removing_role_members.contains(user_id),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .aria_label(t("space:roles.members.removeFromRole"))
                            .on_click(move |_event, _window, cx| {
                                let _ = remove_modal.update(cx, |modal, cx| {
                                    modal.remove_member_from_role(
                                        remove_role.clone(),
                                        remove_user.clone(),
                                        cx,
                                    )
                                });
                            }),
                        )
                    });
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(3.0))
                        .h_full()
                        .px(theme_spacing(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap(theme_spacing(2.5))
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
                                        .min_w_0()
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyMd)
                                                .font_weight(FontWeight::MEDIUM)
                                                .truncate()
                                                .child(member.display_name()),
                                        )
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .truncate()
                                                .child(format!(
                                                    "@{}",
                                                    member.username().unwrap_or_default()
                                                )),
                                        ),
                                ),
                        )
                        .children(remove)
                        .into_any_element()
                },
                window,
                cx,
            )
        });
        if reached_end.get() {
            self.load_more_role_members(role.id.clone(), cx);
        }
        let muted = cx.theme().typography.colors.muted;
        let empty = (!is_loading && user_ids.is_empty()).then(|| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .text_center()
                .py(theme_spacing(6.0))
                .child(if self.role_member_query.is_empty() {
                    t("space:roles.members.emptyAssigned")
                } else {
                    t("space:roles.members.emptySearch")
                })
        });
        let skeleton = is_loading.then(|| {
            div()
                .flex()
                .flex_col()
                .px(theme_spacing(4.0))
                .py(theme_spacing(2.0))
                .child(list_skeleton(
                    "space-role-members-skeleton",
                    mutualzz_i18n::t("chat:loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        leading: ListRowSkeletonLeading::Avatar,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
        });
        let add_role = role.id.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(3.0))
                    .child(
                        div().flex_1().min_w_0().child(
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
                    .when(can_edit, |row| {
                        row.child(
                            div().flex_none().child(
                                Button::new(
                                    "space-role-add-members",
                                    t("space:actions.addMembers"),
                                    button::default_props(),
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
                    }),
            )
            .child(
                flush_settings_card(cx)
                    .py(px(f32::from(theme_spacing(2.0))))
                    .children(skeleton)
                    .children(empty)
                    .children(rows),
            )
            .into_any_element()
    }
}
