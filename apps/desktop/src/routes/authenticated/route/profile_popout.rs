use super::*;
use crate::components::profile::popout_composer::{PopoutComposer, PopoutMessageSubmitted};
use crate::components::profile::user_roles_list::{RoleEntry, UserRolesListProps, user_roles_list};
use mutualzz_client::permissions::{
    PERMISSION_ADMINISTRATOR, PERMISSION_MANAGE_ROLES, has_permission,
};
use mutualzz_client::{ManageCheck, RoleHierarchy, can_manage_member, roles_by_hierarchy};
use mutualzz_i18n::{t, t_args};

impl ChatView {
    pub(crate) fn open_profile_popout(
        &mut self,
        user: User,
        display_name: Option<String>,
        anchor: gpui::Bounds<Pixels>,
        placement: PopoverPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same_user = self
            .profile_popout
            .as_ref()
            .is_some_and(|popout| popout.user.id == user.id);
        let just_closed = self
            .popout_closed
            .as_ref()
            .is_some_and(|(closed_id, closed_at)| {
                *closed_id == user.id && closed_at.elapsed() < POPOUT_REOPEN_GUARD
            });
        self.close_profile_popout(cx);
        if same_user || just_closed {
            return;
        }
        let display_name = display_name.unwrap_or_else(|| user.display_name().to_owned());
        let is_self = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == user.id);
        if !is_self {
            let _ = self.gateway_commands.send(GatewayCommand::SubscribeUser {
                user_id: user.id.clone(),
            });
        }
        let space_id = match &self.selected_section {
            Section::Space(space_id) => Some(space_id.clone()),
            Section::DirectMessages | Section::SpacesList => None,
        };
        if let Some(space_id) = space_id.as_deref() {
            crate::stores::profile_store::resolve_space_view(
                space_id,
                &user.id,
                &self.state,
                &self.rest,
                cx,
            );
        }
        let composer = (!is_self).then(|| {
            let rest = self.rest.clone();
            let state = self.state.clone();
            let space_id = space_id.clone();
            cx.new(|cx| PopoutComposer::new(space_id, POPOUT_PRIORITY, rest, state, window, cx))
        });
        let composer_subscription = composer.as_ref().map(|composer| {
            cx.subscribe_in(
                composer,
                window,
                |chat, _composer, event: &PopoutMessageSubmitted, window, cx| {
                    chat.send_popout_message(event.0.clone(), window, cx);
                },
            )
        });
        crate::stores::profile_store::resolve(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_connections(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_recent_activities(&user.id, &self.rest, cx);
        let tick = cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor().timer(POPOUT_TICK).await;
                if chat.update(cx, |_chat, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        if let Some(composer) = &composer {
            window.focus(&composer.focus_handle(cx), cx);
        }
        self.profile_popout = Some(ProfilePopoutState {
            user,
            display_name,
            anchor,
            placement,
            composer,
            _composer_subscription: composer_subscription,
            opened_at: std::time::Instant::now(),
            expanded: false,
            recent_expanded: false,
            sending: false,
            space_id,
            show_main: false,
            view_switch_focus: cx.focus_handle().tab_stop(true),
            roles_expanded: false,
            role_picker_open: false,
            role_search: cx.new(|cx| {
                mutualzz_ui::InputState::new(cx)
                    .with_placeholder(t("space:roles.searchPlaceholder"))
            }),
            role_search_focused: false,
            role_overrides: HashMap::new(),
            _tick: tick,
        });
        cx.notify();
    }

    pub(super) fn close_profile_popout(&mut self, cx: &mut Context<Self>) {
        let Some(popout) = self.profile_popout.take() else {
            return;
        };
        self.popout_closed = Some((popout.user.id.clone(), std::time::Instant::now()));
        let is_self = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == popout.user.id);
        if !is_self {
            let _ = self.gateway_commands.send(GatewayCommand::UnsubscribeUser {
                user_id: popout.user.id,
            });
        }
        cx.notify();
    }

    pub(super) fn send_popout_message(
        &mut self,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(popout) = self.profile_popout.as_mut() else {
            return;
        };
        if popout.sending {
            return;
        }
        let user_id = popout.user.id.clone();
        let (_i_blocked, they_blocked) = self.state.read(cx).block_direction(&user_id);
        if they_blocked {
            self.toast_host.update(cx, |host, cx| {
                host.show_error(t("chat:cannotMessagePerson"), cx)
            });
            return;
        }
        popout.sending = true;
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let channel = rest.open_direct_message(&user_id).await?;
            let nonce = mutualzz_client::generate_snowflake();
            rest.send_message_reply(&channel.id, &content, &nonce, None, false, &[])
                .await?;
            anyhow::Ok(channel)
        });
        cx.spawn_in(window, async move |chat, cx| {
            let result = request.await;
            let _ = chat.update_in(cx, |chat, window, cx| match result {
                Ok(channel) => {
                    let channel_id = channel.id.clone();
                    chat.state
                        .update(cx, |state, _cx| state.add_channel(channel));
                    chat.close_profile_popout(cx);
                    chat.navigate(AppRoute::DirectMessage(channel_id), window, cx);
                }
                Err(error) => {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.sending = false;
                    }
                    let message = format!("{}: {error}", t("chat:cannotMessagePerson"));
                    chat.toast_host
                        .update(cx, |host, cx| host.show_error(message, cx));
                }
            });
        })
        .detach();
    }

    fn update_popout_member_role(
        &mut self,
        space_id: String,
        user_id: String,
        role_id: String,
        add: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(popout) = self.profile_popout.as_mut() else {
            return;
        };
        popout.role_overrides.insert(role_id.clone(), add);
        cx.notify();
        let rest = self.rest.clone();
        let request_role = role_id.clone();
        let request_user = user_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            if add {
                rest.add_member_role(&space_id, &request_user, &request_role)
                    .await
            } else {
                rest.remove_member_role(&space_id, &request_user, &request_role)
                    .await
            }
        });
        cx.spawn(async move |chat, cx| {
            let Err(error) = request.await else {
                return;
            };
            let _ = chat.update(cx, |chat, cx| {
                if let Some(popout) = chat.profile_popout.as_mut()
                    && popout.user.id == user_id
                {
                    popout.role_overrides.insert(role_id, !add);
                }
                cx.notify();
                let message = error.to_string();
                crate::components::toast::show_error(
                    if message.is_empty() {
                        t("space:roles.hierarchy.failedUpdateRole").to_owned()
                    } else {
                        message
                    },
                    cx,
                );
            });
        })
        .detach();
    }

    pub(super) fn profile_popout_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(popout) = self.profile_popout.as_mut()
            && popout.role_picker_open
            && !popout.role_search_focused
        {
            popout.role_search_focused = true;
            let search_focus = popout.role_search.focus_handle(cx);
            window.on_next_frame(move |window, cx| window.focus(&search_focus, cx));
        }
        let popout = self.profile_popout.as_ref()?;
        let user = popout.user.clone();
        if let Some(space_id) = popout.space_id.as_deref() {
            crate::stores::profile_store::resolve_space_view(
                space_id,
                &user.id,
                &self.state,
                &self.rest,
                cx,
            );
        }
        let state = self.state.read(cx);
        let is_self = state
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == user.id);
        let (i_blocked, _they_blocked) = state.block_direction(&user.id);
        let profile_store = crate::stores::profile_store::read(cx);
        let profile_view = profile_store.view(&user.id);
        let restricted = !is_self
            && matches!(
                profile_view,
                crate::stores::profile_store::ProfileView::Restricted
            );
        let connections = profile_store.connections(&user.id);
        let recent = profile_store.recent_activities(&user.id);
        let main_profile = match &profile_view {
            crate::stores::profile_store::ProfileView::Loaded(profile) => Some(*profile),
            _ => None,
        };
        let space_view = crate::components::profile::shared::space_profile_view::space_profile_view(
            &user.id,
            popout.space_id.as_deref(),
            popout.show_main,
            main_profile,
            state,
            cx,
        );
        let shown_profile = space_view.merged_profile.as_ref().or(main_profile);
        let scoped_theme = shown_profile
            .filter(|_| !restricted)
            .and_then(|profile| profile.theme.as_ref())
            .and_then(crate::contexts::profile_theme::build_profile_theme);
        let display_name = match space_view.nickname() {
            Some(nickname) => nickname.to_owned(),
            None if space_view.member.is_some() => user.display_name().to_owned(),
            None => popout.display_name.clone(),
        };
        let avatar_hash_override = space_view.avatar_hash().map(str::to_owned);
        let member_cosmetics = space_view
            .view_member()
            .and_then(|member| member.equipped_cosmetics.clone());
        let pronouns_override = space_view
            .view_member()
            .and_then(|member| member.pronouns.clone())
            .filter(|pronouns| !pronouns.is_empty());
        let open_page_space_id = popout
            .space_id
            .clone()
            .filter(|_| space_view.member.is_some());
        let view_switch_focus = popout.view_switch_focus.clone();
        let profile = match profile_view {
            crate::stores::profile_store::ProfileView::Loaded(profile) => {
                PopoutProfile::Loaded(Box::new(
                    space_view
                        .merged_profile
                        .clone()
                        .unwrap_or_else(|| profile.clone()),
                ))
            }
            crate::stores::profile_store::ProfileView::Restricted if !is_self => {
                PopoutProfile::Restricted
            }
            _ if profile_store.fetch_done(&user.id) => PopoutProfile::Restricted,
            _ => PopoutProfile::Loading,
        };
        let role_data = popout.space_id.as_deref().and_then(|space_id| {
            let space = state.spaces.iter().find(|space| space.id == space_id)?;
            let member = space_view.member.as_ref()?;
            let me = state.current_user.as_ref()?;
            let my_role_ids = state
                .own_space_member(&space.id)
                .map(|member| member.role_ids())
                .unwrap_or_default();
            let my_permissions = state.own_space_permissions(&space.id);
            let mut target_role_ids = member.role_ids();
            for (role_id, has_role) in &popout.role_overrides {
                target_role_ids.retain(|existing| existing != role_id);
                if *has_role {
                    target_role_ids.push(role_id.clone());
                }
            }
            let can_manage = can_manage_member(
                &ManageCheck {
                    space,
                    actor_id: &me.id,
                    actor_role_ids: &my_role_ids,
                    actor_permissions: my_permissions,
                    target_id: &user.id,
                    target_role_ids: &target_role_ids,
                },
                PERMISSION_MANAGE_ROLES,
            );
            let hierarchy = RoleHierarchy::new(
                space,
                &me.id,
                &my_role_ids,
                has_permission(my_permissions, PERMISSION_ADMINISTRATOR),
            );
            let has_role =
                |role_id: &str| target_role_ids.iter().any(|existing| existing == role_id);
            let entry = |role: &mutualzz_protocol::Role, removable: bool| RoleEntry {
                id: role.id.clone(),
                name: role.name.clone(),
                color: role
                    .color
                    .as_deref()
                    .and_then(mutualzz_ui_core::parse_color),
                removable,
                role: Some(role.clone()),
            };
            let ordered = roles_by_hierarchy(space);
            let roles: Vec<RoleEntry> = ordered
                .iter()
                .filter(|role| has_role(&role.id))
                .map(|role| entry(role, can_manage && hierarchy.can_assign(role)))
                .collect();
            let addable: Vec<RoleEntry> = if can_manage {
                ordered
                    .iter()
                    .filter(|role| !has_role(&role.id) && hierarchy.can_assign(role))
                    .map(|role| entry(role, false))
                    .collect()
            } else {
                Vec::new()
            };
            Some((space.id.clone(), roles, addable, can_manage))
        });
        let summary = if restricted {
            None
        } else {
            summarize(state.presences.get(&user.id), false, &self.rest, cx)
        };
        let switch_weak = cx.weak_entity();
        let view_switch = space_view.space.as_ref().map(|space| {
            crate::components::profile::shared::profile_view_switch_line::profile_view_switch_line(
                crate::components::profile::shared::profile_view_switch_line::ProfileViewSwitchProps {
                    id: SharedString::from(format!("popout-view-switch-{}", user.id)),
                    space,
                    showing_space: space_view.showing_space,
                    focus_handle: &view_switch_focus,
                    on_toggle: Rc::new(move |_window, cx| {
                        let _ = switch_weak.update(cx, |chat, cx| {
                            if let Some(popout) = chat.profile_popout.as_mut() {
                                popout.show_main = !popout.show_main;
                            }
                            cx.notify();
                        });
                    }),
                },
                &self.rest,
                cx,
            )
        });
        let anchor = popout.anchor;
        let popout_composer = popout.composer.clone();
        let placement = popout.placement;
        let weak = cx.weak_entity();
        let toggle_weak = weak.clone();
        let recent_weak = weak.clone();
        let open_page_weak = weak.clone();
        let open_page_user_id = user.id.clone();
        let open_page_username = user.username.clone();
        let denied = i_blocked || user.has_flag(mutualzz_protocol::USER_FLAG_SYSTEM);
        if let Some(composer) = &popout.composer {
            let placeholder = if denied {
                t("chat:composer.placeholder.blocked").to_owned()
            } else {
                t_args("chat:composer.placeholder.dm", &[("name", &display_name)])
            };
            let sending = popout.sending;
            composer.update(cx, |composer, cx| {
                composer.update_state(placeholder, denied, sending, cx);
            });
        }
        let roles_element = role_data.and_then(|(space_id, roles, addable, can_manage)| {
            let expand_weak = cx.weak_entity();
            let picker_weak = cx.weak_entity();
            let update_weak = cx.weak_entity();
            let update_user_id = user.id.clone();
            user_roles_list(
                UserRolesListProps {
                    id: SharedString::from(format!("popout-roles-{}", user.id)),
                    roles,
                    addable,
                    can_manage,
                    expanded: popout.roles_expanded,
                    picker_open: popout.role_picker_open,
                    picker_priority: POPOUT_PRIORITY + 1,
                    search: popout.role_search.clone(),
                    on_toggle_expanded: Rc::new(move |_window, cx| {
                        let _ = expand_weak.update(cx, |chat, cx| {
                            if let Some(popout) = chat.profile_popout.as_mut() {
                                popout.roles_expanded = !popout.roles_expanded;
                            }
                            cx.notify();
                        });
                    }),
                    on_picker_open_change: Rc::new(move |open, _window, cx| {
                        let _ = picker_weak.update(cx, |chat, cx| {
                            if let Some(popout) = chat.profile_popout.as_mut() {
                                popout.role_picker_open = open;
                                popout.role_search_focused = false;
                                if !open {
                                    popout
                                        .role_search
                                        .update(cx, |search, cx| search.clear_content(cx));
                                }
                            }
                            cx.notify();
                        });
                    }),
                    on_update_role: Rc::new(move |role_id, add, _window, cx| {
                        let space_id = space_id.clone();
                        let user_id = update_user_id.clone();
                        let _ = update_weak.update(cx, |chat, cx| {
                            chat.update_popout_member_role(space_id, user_id, role_id, add, cx)
                        });
                    }),
                },
                cx,
            )
        });
        let role_picker_open = popout.role_picker_open;
        let props = PopoutProps {
            cosmetic_overrides: Default::default(),
            user: &user,
            display_name,
            profile,
            summary,
            is_self,
            composer: popout.composer.clone(),
            connections,
            recent,
            recent_expanded: popout.recent_expanded,
            on_toggle_recent: Rc::new(move |_window, cx| {
                let _ = recent_weak.update(cx, |chat, cx| {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.recent_expanded = !popout.recent_expanded;
                    }
                    cx.notify();
                });
            }),
            opened_at: popout.opened_at,
            expanded: popout.expanded,
            now_ms: chrono::Utc::now().timestamp_millis(),
            on_toggle_expanded: Rc::new(move |_window, cx| {
                let _ = toggle_weak.update(cx, |chat, cx| {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.expanded = !popout.expanded;
                    }
                    cx.notify();
                });
            }),
            on_open_profile_page: Some(Rc::new(move |window, cx| {
                crate::stores::query_client::invalidate(&["profile", &open_page_user_id], cx);
                let username = open_page_username.clone();
                let space_id = open_page_space_id.clone();
                let _ = open_page_weak.update(cx, |chat, cx| {
                    chat.close_profile_popout(cx);
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::UserProfile(username, space_id),
                        window,
                        cx,
                    );
                });
            })),
            avatar_hash_override,
            pronouns_override,
            view_switch,
            roles: roles_element,
            member_cosmetics,
        };
        let rest = self.rest.clone();
        let card = mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let primary_text = cx.theme().typography.colors.primary;
            div()
                .text_color(primary_text)
                .child(user_profile_popout(props, &rest, window, cx))
                .into_any_element()
        });
        let (position, corner) = match placement {
            PopoverPlacement::Right => (
                gpui::point(anchor.right() + px(POPOUT_OFFSET), anchor.center().y),
                gpui::Anchor::LeftCenter,
            ),
            PopoverPlacement::Left => (
                gpui::point(anchor.left() - px(POPOUT_OFFSET), anchor.center().y),
                gpui::Anchor::RightCenter,
            ),
        };
        let close_weak = weak;
        let close_composer = popout_composer;
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(position)
                    .anchor(corner)
                    .snap_to_window()
                    .child(
                        div()
                            .on_mouse_down_out(move |event, _window, cx| {
                                let is_over_overlay = (role_picker_open
                                    || close_composer.as_ref().is_some_and(|composer| {
                                        composer.read(cx).may_have_overlay(cx)
                                    }))
                                    && mutualzz_ui::occluder_bounds(cx)
                                        .iter()
                                        .any(|bounds| bounds.contains(&event.position));
                                if is_over_overlay {
                                    return;
                                }
                                let _ =
                                    close_weak.update(cx, |chat, cx| chat.close_profile_popout(cx));
                            })
                            .child(card),
                    ),
            )
            .with_priority(POPOUT_PRIORITY)
            .into_any_element(),
        )
    }
}
