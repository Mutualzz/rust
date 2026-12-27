use gpui::{Global, Pixels, Point, WeakEntity};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    RELATIONSHIP_BLOCKED, RELATIONSHIP_FRIEND, RELATIONSHIP_INCOMING_REQUEST,
    RELATIONSHIP_OUTGOING_REQUEST,
};
use mutualzz_ui_core::Color;

use super::*;
use crate::components::context_item::ContextItem;
use crate::components::context_menu::{
    ContextMenuElement, ContextMenuEntry, ContextSubmenu, entries_as_elements, group_entries,
};
use crate::components::modals::report_content_modal::{ReportClosed, ReportContentModal};
use crate::stores::voice_store::VoiceStore;
use mutualzz_client::MemberListRow;
use mutualzz_client::permissions::{
    PERMISSION_ADMINISTRATOR, PERMISSION_BAN_MEMBERS, PERMISSION_DEAFEN_MEMBERS,
    PERMISSION_KICK_MEMBERS, PERMISSION_MANAGE_NICKNAMES, PERMISSION_MANAGE_ROLES,
    PERMISSION_MOVE_MEMBERS, PERMISSION_MUTE_MEMBERS,
};
use mutualzz_client::permissions::{PERMISSION_CREATE_INVITES, has_permission};
use mutualzz_client::voice::MAX_USER_VOICE_VOLUME;
use mutualzz_client::{
    ManageCheck, RoleHierarchy, can_manage_member, can_time_out_member, roles_by_hierarchy,
};
use mutualzz_ui::{ButtonColor, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel};

const MENU_ELEVATION: i8 = 1;
const ROLES_SUBMENU_HEIGHT: f32 = 240.0;

pub(super) fn member_timeout_allowed(
    chat: &ChatView,
    user_id: &str,
    space_member: &MenuSpaceMember,
    cx: &App,
) -> bool {
    let state = chat.state.read(cx);
    let Some(space) = state
        .spaces
        .iter()
        .find(|space| space.id == space_member.space_id)
    else {
        return false;
    };
    let Some(me) = state.current_user.as_ref() else {
        return false;
    };
    let my_role_ids = state
        .own_space_member(&space.id)
        .map(|member| member.role_ids())
        .unwrap_or_default();
    can_time_out_member(&ManageCheck {
        space,
        actor_id: &me.id,
        actor_role_ids: &my_role_ids,
        actor_permissions: state.own_space_permissions(&space.id),
        target_id: user_id,
        target_role_ids: &space_member.role_ids,
    })
}

pub(super) fn member_permission(
    chat: &ChatView,
    user_id: &str,
    space_member: &MenuSpaceMember,
    permission: u64,
    cx: &App,
) -> bool {
    let state = chat.state.read(cx);
    let Some(space) = state
        .spaces
        .iter()
        .find(|space| space.id == space_member.space_id)
    else {
        return false;
    };
    let Some(me) = state.current_user.as_ref() else {
        return false;
    };
    let my_role_ids = state
        .own_space_member(&space.id)
        .map(|member| member.role_ids())
        .unwrap_or_default();
    can_manage_member(
        &ManageCheck {
            space,
            actor_id: &me.id,
            actor_role_ids: &my_role_ids,
            actor_permissions: state.own_space_permissions(&space.id),
            target_id: user_id,
            target_role_ids: &space_member.role_ids,
        },
        permission,
    )
}
const ROLE_BLOB_SIZE: f32 = 12.0;
const ROLE_LOCK_SIZE: f32 = 14.0;
const ROLE_LOCK_OPACITY: f32 = 0.55;
const ROLE_ROW_RADIUS: f32 = 6.0;
const ROLE_DISABLED_OPACITY: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoleRowMode {
    Toggle,
    Locked,
    Static,
}

fn role_row(
    role: &mutualzz_protocol::Role,
    checked: bool,
    mode: RoleRowMode,
    on_toggle: impl Fn(&mut App) + 'static,
    cx: &mut App,
) -> AnyElement {
    let hover = cx.theme().colors.neutral;
    let primary_text = cx.theme().typography.colors.primary;
    let role_color = role
        .color
        .as_deref()
        .and_then(mutualzz_ui_core::parse_color);
    let trailing = match mode {
        RoleRowMode::Locked => Some(
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("role-lock-{}", role.id)),
                mutualzz_ui::TooltipProps {
                    placement: mutualzz_ui::TooltipPlacement::Top,
                    ..crate::components::tooltip::props(t("space:roles.hierarchy.cantAssign"))
                },
            )
            .child(
                div().opacity(ROLE_LOCK_OPACITY).child(
                    Icon::new(IconName::Lock)
                        .weight(Weight::Fill)
                        .size(px(ROLE_LOCK_SIZE)),
                ),
            )
            .into_any_element(),
        ),
        RoleRowMode::Toggle => Some(
            mutualzz_ui::Checkbox::new(
                SharedString::from(format!("role-check-{}", role.id)),
                mutualzz_ui::CheckboxProps {
                    color: mutualzz_ui_core::ColorValue::Theme(Color::Neutral),
                    checked,
                    ..mutualzz_ui::CheckboxProps::default()
                },
            )
            .into_any_element(),
        ),
        RoleRowMode::Static => None,
    };
    div()
        .id(SharedString::from(format!("role-row-{}", role.id)))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(1.25))
        .px(theme_spacing(1.5))
        .py(theme_spacing(1.0))
        .rounded(px(ROLE_ROW_RADIUS))
        .when(mode == RoleRowMode::Locked, |row| {
            row.opacity(ROLE_DISABLED_OPACITY)
        })
        .when(mode == RoleRowMode::Toggle, |row| {
            row.cursor_pointer()
                .hover(move |style| style.bg(mutualzz_ui_core::with_alpha(hover, 20)))
                .on_click(move |_event, _window, cx| on_toggle(cx))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .size(px(ROLE_BLOB_SIZE))
                        .rounded_full()
                        .when_some(role_color, |blob, color| blob.bg(color)),
                )
                .children(crate::components::role::role_icon::role_icon(
                    Some(role),
                    crate::components::role::role_icon::RoleIconProps {
                        respect_setting: false,
                        with_tooltip: false,
                        ..crate::components::role::role_icon::RoleIconProps::new(
                            format!("role-row-icon-{}", role.id),
                            px(TypographyLevel::BodyMd.style().font_size * 1.25),
                        )
                    },
                    cx,
                ))
                .child(
                    div().typography(TypographyLevel::BodySm).child(
                        crate::components::role::role_name::RoleName::new(
                            format!("role-row-name-{}", role.id),
                            role.name.clone(),
                            role_color.unwrap_or(primary_text),
                        )
                        .level(TypographyLevel::BodySm),
                    ),
                ),
        )
        .children(trailing)
        .into_any_element()
}
const VOICE_MIX_ITEM_RADIUS: f32 = 6.0;
const VOICE_VOLUME_ITEM_MIN_WIDTH: f32 = 220.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum VoiceModeration {
    Mute,
    Deafen,
}

impl VoiceModeration {
    fn is_on(self, state: &mutualzz_protocol::VoiceState) -> bool {
        match self {
            Self::Mute => state.space_mute,
            Self::Deafen => state.space_deaf,
        }
    }

    fn patch(self, enabled: bool) -> serde_json::Value {
        match self {
            Self::Mute => serde_json::json!({ "spaceMute": enabled }),
            Self::Deafen => serde_json::json!({ "spaceDeaf": enabled }),
        }
    }
}

fn voice_mix_item(id: &'static str, cx: &App) -> mutualzz_ui::Button {
    mutualzz_ui::Button::new(
        id,
        "",
        mutualzz_ui::ButtonProps {
            variant: mutualzz_ui_core::Variant::Plain,
            color: ButtonColor::from(Color::Primary),
            text_color: Some(mutualzz_ui_core::ColorValue::Custom(
                cx.theme().typography.colors.primary,
            )),
            size: SizeValue::Size(Size::Sm),
            shape: mutualzz_ui_core::ShapeValue::Radius(VOICE_MIX_ITEM_RADIUS),
            horizontal_align: mutualzz_ui::HorizontalAlign::Left,
            full_width: true,
            ..mutualzz_ui::ButtonProps::default()
        },
    )
}

const INVITE_SUBMENU_MAX_HEIGHT: f32 = 240.0;
const SPACE_INVITE_TYPE: u8 = 0;
const MENU_ELEVATION_EMBOSSED: i8 = 5;

#[derive(Debug, Clone)]
pub struct MenuSpaceMember {
    pub space_id: String,
    pub nickname: Option<String>,
    pub role_ids: Vec<String>,
}

#[derive(Clone)]
pub(super) enum MemberModal {
    Nickname {
        space_id: String,
        user: User,
        nickname: Option<String>,
    },
    Kick {
        space_id: String,
        user: User,
    },
    Ban {
        space_id: String,
        user: User,
    },
    Timeout {
        space_id: String,
        user: User,
    },
}

#[derive(Clone)]
pub struct UserMenuTarget {
    pub user: User,
    pub inside_dms: bool,
    pub space_member: Option<MenuSpaceMember>,
}

struct UserMenuOpener(WeakEntity<ChatView>);

impl Global for UserMenuOpener {}

pub(crate) fn install_user_menu(chat: WeakEntity<ChatView>, cx: &mut App) {
    cx.set_global(UserMenuOpener(chat));
}

pub fn open_user_menu(
    target: UserMenuTarget,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = cx
        .try_global::<UserMenuOpener>()
        .and_then(|opener| opener.0.upgrade())
    else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_user_menu(target, position, window, cx)
    });
}

#[derive(Clone, Copy)]
enum UserMenuAction {
    AddFriend,
    AcceptFriend,
    DeclineFriend,
    RemoveFriend,
    Block,
    Unblock,
}

impl ChatView {
    fn user_menu_item(
        &self,
        label: &str,
        cx: &mut Context<Self>,
        action: impl Fn(&mut ChatView, &mut Window, &mut Context<ChatView>) + 'static,
    ) -> ContextItem {
        let chat = cx.weak_entity();
        ContextItem::new(label, move |window, cx| {
            let _ = chat.update(cx, |chat, cx| action(chat, window, cx));
        })
    }

    pub(crate) fn show_user_menu(
        &mut self,
        target: UserMenuTarget,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.user_menu_role_overrides.clear();
        let is_self_target = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == target.user.id);
        let (entries, unknown_membership) = self.user_menu_entries(&target, cx);
        let elevation = paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        self.user_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
        for space_id in unknown_membership {
            crate::stores::member_search::request_members(
                &self.state,
                &space_id,
                [target.user.id.clone()],
                cx,
            );
        }
        if !is_self_target {
            self.resolve_viewer_can_dm(&target.user.id, cx);
        }
        self.user_menu_target = Some(target);
    }

    pub(super) fn refresh_user_menu(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.user_menu_target.clone() else {
            return;
        };
        let (entries, _unknown_membership) = self.user_menu_entries(&target, cx);
        self.user_menu
            .update(cx, |menu, cx| menu.refresh(entries, cx));
    }

    fn user_menu_entries(
        &mut self,
        target: &UserMenuTarget,
        cx: &mut Context<Self>,
    ) -> (Vec<ContextMenuEntry>, Vec<String>) {
        let state = self.state.read(cx);
        let me = state.current_user.as_ref().map(|user| user.id.clone());
        let user = target.user.clone();
        let user_id = user.id.clone();
        let is_self = me.as_deref() == Some(user_id.as_str());
        let relationship = state.relationship_with(&user_id).cloned();
        let relationship_type = relationship
            .as_ref()
            .map(|relationship| relationship.relationship_type);
        let is_blocked = relationship_type == Some(RELATIONSHIP_BLOCKED);
        let is_friend = relationship_type == Some(RELATIONSHIP_FRIEND);
        let is_incoming = relationship_type == Some(RELATIONSHIP_INCOMING_REQUEST);
        let is_outgoing = relationship_type == Some(RELATIONSHIP_OUTGOING_REQUEST);
        let i_blocked_them = is_blocked
            && relationship
                .as_ref()
                .map(|relationship| &relationship.user_id)
                == me.as_ref();
        let they_blocked_me = is_blocked && !i_blocked_them;
        let cannot_dm = self.viewer_cannot_dm(&user_id);
        let dm_read = target
            .inside_dms
            .then(|| state.direct_message_channel_with(&user_id))
            .flatten()
            .map(|channel| (channel.id.clone(), state.channel_is_unread(channel)));
        let dm_channel_id = dm_read.as_ref().map(|(channel_id, _)| channel_id.clone());
        let dm_read = dm_read.and_then(|(channel_id, is_unread)| {
            let is_muted = state.read_states.get(&channel_id)?.is_muted();
            Some((channel_id, is_unread, is_muted))
        });
        let active_group_id = self
            .selected_channel_id
            .as_ref()
            .and_then(|channel_id| state.channels.get(channel_id))
            .filter(|channel| channel.channel_type == ChannelType::GroupDm)
            .filter(|channel| channel.owner_id.is_some() && channel.owner_id == me)
            .map(|channel| channel.id.clone());
        let can_remove_from_group = active_group_id.is_some() && !is_self;
        let mut unknown_membership = Vec::new();
        let invitable_spaces: Vec<(String, String)> = if is_self {
            Vec::new()
        } else {
            state
                .positioned_spaces()
                .into_iter()
                .filter(|space| {
                    has_permission(
                        state.own_space_permissions(&space.id),
                        PERMISSION_CREATE_INVITES,
                    )
                })
                .filter(|space| {
                    let is_member = space
                        .members
                        .iter()
                        .flatten()
                        .any(|member| member.user_id == user_id)
                        || state
                            .searched_members
                            .get(&space.id)
                            .is_some_and(|members| members.contains_key(&user_id))
                        || state.member_list_windows.get(&space.id).is_some_and(|window| {
                            window.rows.iter().flatten().any(|row| {
                                matches!(row, MemberListRow::Member(member) if member.user_id == user_id)
                            })
                        });
                    if !is_member {
                        unknown_membership.push(space.id.clone());
                    }
                    !is_member
                })
                .map(|space| (space.id.clone(), space.name.clone()))
                .collect()
        };

        let mut read_group = Vec::new();
        if let Some((channel_id, is_unread, is_muted)) = dm_read {
            let read_channel = channel_id.clone();
            read_group.push(ContextMenuEntry::Item(
                self.user_menu_item(
                    &t("chat:contextMenu.markAsRead"),
                    cx,
                    move |chat, _window, cx| chat.mark_channel_read(read_channel.clone(), cx),
                )
                .disabled(!is_unread),
            ));
            read_group.push(ContextMenuEntry::Item(self.user_menu_item(
                &if is_muted {
                    t("chat:contextMenu.unmuteNotifications")
                } else {
                    t("chat:contextMenu.muteNotifications")
                },
                cx,
                move |chat, _window, cx| {
                    chat.patch_channel_read_state(
                        channel_id.clone(),
                        serde_json::json!({ "muted": !is_muted }),
                        cx,
                    )
                },
            )));
        }
        if let Some(channel_id) = dm_channel_id.as_deref() {
            read_group.extend(self.overlay_pin_entry(channel_id, cx));
        }

        let username = user.username.clone();
        let profile_space_id = target
            .space_member
            .as_ref()
            .map(|space_member| space_member.space_id.clone());
        let mut profile_group = vec![ContextMenuEntry::Item(self.user_menu_item(
            &t("chat:contextMenu.viewProfile"),
            cx,
            move |chat, window, cx| {
                chat.navigate(
                    AppRoute::UserProfile(username.clone(), profile_space_id.clone()),
                    window,
                    cx,
                )
            },
        ))];
        if !is_self && !target.inside_dms {
            let message_user = user_id.clone();
            profile_group.push(ContextMenuEntry::Item(
                self.user_menu_item(
                    &t("chat:contextMenu.message"),
                    cx,
                    move |chat, window, cx| {
                        chat.handle_friend_action(
                            FriendAction::Message,
                            message_user.clone(),
                            window,
                            cx,
                        )
                    },
                )
                .disabled(i_blocked_them || they_blocked_me || cannot_dm),
            ));
        }
        if is_self {
            profile_group.push(ContextMenuEntry::Item(self.user_menu_item(
                &t("chat:contextMenu.editProfile"),
                cx,
                |chat, window, cx| chat.navigate(AppRoute::ProfileEditor(None), window, cx),
            )));
            if let Some(space_member) = target.space_member.as_ref() {
                let space_id = space_member.space_id.clone();
                profile_group.push(ContextMenuEntry::Item(self.user_menu_item(
                    &t("space:spaceProfile.menuEdit"),
                    cx,
                    move |chat, window, cx| {
                        chat.navigate(AppRoute::ProfileEditor(Some(space_id.clone())), window, cx)
                    },
                )));
            }
        }
        let profile_url = mutualzz_client::app_url::build_profile_url(&user.username);
        profile_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:contextMenu.copyProfileLink"), move |_window, cx| {
                crate::components::copy_link::copy_link(&profile_url, cx)
            })
            .end_icon(IconName::Link, Weight::Fill),
        ));

        let in_same_voice_channel = {
            let state = self.state.read(cx);
            let current_channel_id = state
                .voice
                .target
                .as_ref()
                .map(|voice_target| voice_target.channel_id.as_str());
            state.voice_states.get(&user_id).is_some_and(|voice_state| {
                voice_state.channel_id.is_some()
                    && voice_state.channel_id.as_deref() == current_channel_id
            })
        };
        let (sharing_screen, watching_stream) = {
            let video = &self.state.read(cx).voice.video;
            (
                !is_self && video.is_remote_screen_sharing(&user_id),
                video.is_watching(&user_id),
            )
        };
        let mut voice_group = Vec::new();
        if !is_self && in_same_voice_channel {
            voice_group.extend(self.user_voice_mix_entries(&user_id, false, cx));
            if sharing_screen {
                if watching_stream {
                    let stop_user_id = user_id.clone();
                    voice_group.push(ContextMenuEntry::Item(self.user_menu_item(
                        &t("chat:voice.stopWatching"),
                        cx,
                        move |chat, _window, cx| chat.stop_watching_screen_share(&stop_user_id, cx),
                    )));
                    let mut stream_submenu = ContextSubmenu::new(t("chat:contextMenu.stream"));
                    stream_submenu.arrow = (IconName::ArrowLeft, Weight::Regular);
                    stream_submenu.elements = entries_as_elements(
                        self.user_voice_mix_entries(&user_id, true, cx),
                        "user-menu-stream",
                    );
                    voice_group.push(ContextMenuEntry::Submenu(stream_submenu));
                } else {
                    let watch_user_id = user_id.clone();
                    voice_group.push(ContextMenuEntry::Item(self.user_menu_item(
                        &t("chat:voice.watchStream"),
                        cx,
                        move |chat, _window, cx| {
                            chat.watch_screen_share(
                                &watch_user_id,
                                super::voice::WatchSource::ContextMenu,
                                cx,
                            )
                        },
                    )));
                }
            }
        }

        let mut social_group = Vec::new();
        let mut safety_group = Vec::new();
        if !is_self {
            let invite_items = invitable_spaces
                .iter()
                .map(|(space_id, space_name)| {
                    let space_id = space_id.clone();
                    let invited = user.clone();
                    let chat = cx.weak_entity();
                    ContextItem::new(space_name.clone(), move |window, cx| {
                        let _ = chat.update(cx, |chat, cx| {
                            chat.invite_user_to_space(space_id.clone(), invited.clone(), window, cx)
                        });
                    })
                })
                .collect();
            let mut invite_submenu = ContextSubmenu::new(t("chat:contextMenu.inviteToSpace"));
            invite_submenu.arrow = (IconName::ArrowLeft, Weight::Regular);
            invite_submenu.items = invite_items;
            invite_submenu.disabled = i_blocked_them || they_blocked_me || cannot_dm;
            invite_submenu.max_height = Some(INVITE_SUBMENU_MAX_HEIGHT);
            invite_submenu.empty_text =
                Some(SharedString::from(t("chat:contextMenu.noSpacesToInvite")));
            social_group.push(ContextMenuEntry::Submenu(invite_submenu));
            let relationship_item =
                |label: &str,
                 action: UserMenuAction,
                 disabled: bool,
                 chat: &ChatView,
                 cx: &mut Context<ChatView>| {
                    let target_user = user_id.clone();
                    ContextMenuEntry::Item(
                        chat.user_menu_item(label, cx, move |chat, _window, cx| {
                            chat.run_user_menu_action(action, target_user.clone(), cx)
                        })
                        .disabled(disabled),
                    )
                };
            if !is_friend && !is_incoming && !is_outgoing {
                social_group.push(relationship_item(
                    &t("auth:invite.addFriend"),
                    UserMenuAction::AddFriend,
                    i_blocked_them,
                    self,
                    cx,
                ));
            }
            if is_incoming {
                social_group.push(relationship_item(
                    &t("chat:contextMenu.acceptFriendRequest"),
                    UserMenuAction::AcceptFriend,
                    i_blocked_them,
                    self,
                    cx,
                ));
                social_group.push(relationship_item(
                    &t("chat:contextMenu.declineFriendRequest"),
                    UserMenuAction::DeclineFriend,
                    i_blocked_them,
                    self,
                    cx,
                ));
            }
            if is_outgoing {
                social_group.push(relationship_item(
                    &t("chat:contextMenu.cancelFriendRequest"),
                    UserMenuAction::DeclineFriend,
                    i_blocked_them,
                    self,
                    cx,
                ));
            }
            if is_friend {
                social_group.push(relationship_item(
                    &t("chat:contextMenu.removeFriend"),
                    UserMenuAction::RemoveFriend,
                    i_blocked_them,
                    self,
                    cx,
                ));
            }
            if let Some(channel_id) = dm_channel_id.clone() {
                social_group.push(ContextMenuEntry::Item(self.user_menu_item(
                    &t("chat:contextMenu.closeDm"),
                    cx,
                    move |chat, window, cx| {
                        chat.close_direct_message(channel_id.clone(), window, cx)
                    },
                )));
            }
            if let (true, Some(group_id)) = (can_remove_from_group, active_group_id) {
                let removed_user = user_id.clone();
                social_group.push(ContextMenuEntry::Item(
                    self.user_menu_item(
                        &t("chat:contextMenu.removeFromGroup"),
                        cx,
                        move |chat, _window, cx| {
                            chat.remove_group_recipient(group_id.clone(), removed_user.clone(), cx)
                        },
                    )
                    .color(Color::Danger)
                    .end_icon(IconName::UserMinus, Weight::Fill),
                ));
            }
            safety_group.push(if i_blocked_them {
                relationship_item(
                    &t("chat:contextMenu.unblock"),
                    UserMenuAction::Unblock,
                    false,
                    self,
                    cx,
                )
            } else {
                relationship_item(
                    &t("chat:contextMenu.block"),
                    UserMenuAction::Block,
                    false,
                    self,
                    cx,
                )
            });
            let reported_user = user_id.clone();
            safety_group.push(ContextMenuEntry::Item(
                self.user_menu_item(
                    &t("chat:contextMenu.reportUser"),
                    cx,
                    move |chat, _window, cx| chat.open_user_report(reported_user.clone(), cx),
                )
                .color(Color::Danger)
                .end_icon(IconName::Flag, Weight::Fill),
            ));
        }

        let mut space_group = Vec::new();
        if let Some(space_member) = target.space_member.as_ref() {
            if !is_self
                && member_permission(
                    self,
                    &user_id,
                    space_member,
                    PERMISSION_MANAGE_NICKNAMES,
                    cx,
                )
            {
                let space_id = space_member.space_id.clone();
                let nickname = space_member.nickname.clone();
                let member_user = user.clone();
                space_group.push(ContextMenuEntry::Item(self.user_menu_item(
                    &t("space:spaceProfile.changeNickname"),
                    cx,
                    move |chat, _window, cx| {
                        chat.open_member_modal(
                            MemberModal::Nickname {
                                space_id: space_id.clone(),
                                user: member_user.clone(),
                                nickname: nickname.clone(),
                            },
                            cx,
                        )
                    },
                )));
            }
            if let Some(roles) = self.roles_submenu(&user_id, space_member, cx) {
                space_group.push(ContextMenuEntry::Submenu(roles));
            }
            let voice_moderation =
                self.voice_moderation_entries(&user_id, &space_member.space_id, cx);
            let mut member_moderation = Vec::new();
            if member_timeout_allowed(self, &user_id, space_member, cx) {
                let space_id = space_member.space_id.clone();
                let timed_out = self
                    .state
                    .read(cx)
                    .member_timeout_ends_at(&space_id, &user_id)
                    .is_some();
                let member_user = user.clone();
                let label = if timed_out {
                    t("chat:contextMenu.removeTimeout")
                } else {
                    t_args(
                        "chat:contextMenu.timeoutMember",
                        &[("username", &user.username)],
                    )
                };
                member_moderation.push(ContextMenuEntry::Item(
                    ContextItem::new(label, {
                        let chat = cx.weak_entity();
                        move |_window, cx| {
                            let space_id = space_id.clone();
                            let member_user = member_user.clone();
                            let _ = chat.update(cx, |chat, cx| {
                                if timed_out {
                                    chat.remove_member_timeout(space_id, member_user, cx);
                                } else {
                                    chat.open_member_modal(
                                        MemberModal::Timeout {
                                            space_id,
                                            user: member_user,
                                        },
                                        cx,
                                    );
                                }
                            });
                        }
                    })
                    .color(Color::Danger),
                ));
            }
            if !is_self {
                for (permission, label, kick) in [
                    (PERMISSION_KICK_MEMBERS, "chat:contextMenu.kickMember", true),
                    (PERMISSION_BAN_MEMBERS, "chat:contextMenu.banMember", false),
                ] {
                    if !member_permission(self, &user_id, space_member, permission, cx) {
                        continue;
                    }
                    let space_id = space_member.space_id.clone();
                    let member_user = user.clone();
                    member_moderation.push(ContextMenuEntry::Item(
                        ContextItem::new(t_args(label, &[("username", &user.username)]), {
                            let chat = cx.weak_entity();
                            move |_window, cx| {
                                let modal = if kick {
                                    MemberModal::Kick {
                                        space_id: space_id.clone(),
                                        user: member_user.clone(),
                                    }
                                } else {
                                    MemberModal::Ban {
                                        space_id: space_id.clone(),
                                        user: member_user.clone(),
                                    }
                                };
                                let _ =
                                    chat.update(cx, |chat, cx| chat.open_member_modal(modal, cx));
                            }
                        })
                        .color(Color::Danger),
                    ));
                }
            }
            let moderation_entries = group_entries(vec![voice_moderation, member_moderation]);
            if !moderation_entries.is_empty() {
                let mut moderation_submenu = ContextSubmenu::new(t("chat:contextMenu.moderation"));
                moderation_submenu.arrow = (IconName::ArrowLeft, Weight::Regular);
                moderation_submenu.elements =
                    entries_as_elements(moderation_entries, "user-menu-moderation");
                space_group.push(ContextMenuEntry::Submenu(moderation_submenu));
            }
        }

        let mut staff_group = Vec::new();
        let viewer_is_staff = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(mutualzz_client::staff::is_staff);
        if viewer_is_staff && !is_self {
            let staff_user_id = user_id.clone();
            staff_group.push(ContextMenuEntry::Item(self.user_menu_item(
                &t("chat:contextMenu.openInStaffPanel"),
                cx,
                move |chat, window, cx| {
                    chat.navigate(
                        AppRoute::Staff(mutualzz_client::staff::StaffPage::User(
                            staff_user_id.clone(),
                        )),
                        window,
                        cx,
                    );
                },
            )));
        }

        let entries = group_entries(vec![
            read_group,
            profile_group,
            voice_group,
            social_group,
            space_group,
            safety_group,
            staff_group,
        ]);
        (entries, unknown_membership)
    }

    fn voice_moderation_entries(
        &self,
        user_id: &str,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Vec<ContextMenuEntry> {
        let state = self.state.read(cx);
        let in_voice = state
            .voice_states
            .get(user_id)
            .is_some_and(|voice_state| voice_state.space_id.as_deref() == Some(space_id));
        if !in_voice {
            return Vec::new();
        }
        let permissions = state.own_space_permissions(space_id);
        let mut entries = Vec::new();
        for (moderation, permission) in [
            (VoiceModeration::Mute, PERMISSION_MUTE_MEMBERS),
            (VoiceModeration::Deafen, PERMISSION_DEAFEN_MEMBERS),
        ] {
            if has_permission(permissions, permission) {
                entries.push(self.voice_moderation_entry(user_id, space_id, moderation, cx));
            }
        }
        if has_permission(permissions, PERMISSION_MOVE_MEMBERS) {
            let disconnect_user_id = user_id.to_owned();
            let disconnect_space_id = space_id.to_owned();
            entries.push(ContextMenuEntry::Item(
                self.user_menu_item(
                    &t("chat:voice.connection.disconnect"),
                    cx,
                    move |chat, _window, cx| {
                        chat.moderate_voice_member(
                            disconnect_space_id.clone(),
                            disconnect_user_id.clone(),
                            serde_json::json!({ "disconnect": true }),
                            cx,
                        )
                    },
                )
                .color(Color::Danger)
                .disabled(self.moderating_member.as_deref() == Some(user_id)),
            ));
        }
        entries
    }

    fn voice_moderation_entry(
        &self,
        user_id: &str,
        space_id: &str,
        moderation: VoiceModeration,
        cx: &mut Context<Self>,
    ) -> ContextMenuEntry {
        let chat = cx.weak_entity();
        let user_id = user_id.to_owned();
        let space_id = space_id.to_owned();
        ContextMenuEntry::Element(std::rc::Rc::new(move |menu, cx| {
            let (checked, moderating) = chat.upgrade().map_or((false, true), |chat| {
                let chat = chat.read(cx);
                (
                    chat.state
                        .read(cx)
                        .voice_states
                        .get(&user_id)
                        .is_some_and(|voice_state| moderation.is_on(voice_state)),
                    chat.moderating_member.as_deref() == Some(user_id.as_str()),
                )
            });
            let (id, check_id, label) = match moderation {
                VoiceModeration::Mute => (
                    "context-voice-space-mute",
                    "context-voice-space-mute-check",
                    "chat:voice.moderation.spaceMuteToggle",
                ),
                VoiceModeration::Deafen => (
                    "context-voice-space-deafen",
                    "context-voice-space-deafen-check",
                    "chat:voice.moderation.spaceDeafenToggle",
                ),
            };
            let danger = cx.theme().colors.danger;
            let click_chat = chat.clone();
            let click_user_id = user_id.clone();
            let click_space_id = space_id.clone();
            mutualzz_ui::Button::new(
                id,
                "",
                mutualzz_ui::ButtonProps {
                    variant: mutualzz_ui_core::Variant::Plain,
                    color: ButtonColor::from(Color::Danger),
                    size: SizeValue::Size(Size::Sm),
                    shape: mutualzz_ui_core::ShapeValue::Radius(VOICE_MIX_ITEM_RADIUS),
                    horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                    full_width: true,
                    disabled: moderating,
                    ..mutualzz_ui::ButtonProps::default()
                },
            )
            .content(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(danger)
                            .child(t(label)),
                    )
                    .child(mutualzz_ui::Checkbox::new(
                        check_id,
                        mutualzz_ui::CheckboxProps {
                            color: mutualzz_ui_core::ColorValue::Theme(Color::Neutral),
                            checked,
                            disabled: moderating,
                            ..mutualzz_ui::CheckboxProps::default()
                        },
                    )),
            )
            .on_click(move |_event, _window, cx| {
                let _ = click_chat.update(cx, |chat, cx| {
                    chat.moderate_voice_member(
                        click_space_id.clone(),
                        click_user_id.clone(),
                        moderation.patch(!checked),
                        cx,
                    )
                });
                menu.update(cx, |_menu, cx| cx.notify());
            })
            .into_any_element()
        }))
    }

    fn moderate_voice_member(
        &mut self,
        space_id: String,
        user_id: String,
        patch: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        self.moderating_member = Some(user_id.clone());
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_member_voice(&space_id, &user_id, &patch).await
        });
        cx.spawn(async move |chat, cx| {
            if let Err(error) = request.await {
                eprintln!("failed to moderate voice member: {error:#}");
            }
            let _ = chat.update(cx, |chat, cx| {
                chat.moderating_member = None;
                chat.user_menu.update(cx, |_menu, cx| cx.notify());
                cx.notify();
            });
        })
        .detach();
    }

    fn user_soundboard_mute_entry(
        &self,
        user_id: &str,
        cx: &mut Context<Self>,
    ) -> ContextMenuEntry {
        let chat = cx.weak_entity();
        let user_id = user_id.to_owned();
        ContextMenuEntry::Element(std::rc::Rc::new(move |menu, cx| {
            let muted = cx.global::<VoiceStore>().soundboard.is_user_muted(&user_id);
            let chat = chat.clone();
            let toggle_user_id = user_id.clone();
            voice_mix_item("context-voice-mute-soundboard", cx)
                .content(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .child(t("chat:voice.controls.muteSoundboard")),
                        )
                        .child(mutualzz_ui::Checkbox::new(
                            "context-voice-mute-soundboard-check",
                            mutualzz_ui::CheckboxProps {
                                color: mutualzz_ui_core::ColorValue::Theme(Color::Neutral),
                                checked: muted,
                                ..mutualzz_ui::CheckboxProps::default()
                            },
                        )),
                )
                .on_click(move |_event, _window, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.toggle_user_soundboard_muted(&toggle_user_id, cx)
                    });
                    menu.update(cx, |_menu, cx| cx.notify());
                })
                .into_any_element()
        }))
    }

    fn user_voice_mix_entries(
        &self,
        user_id: &str,
        stream: bool,
        cx: &mut Context<Self>,
    ) -> Vec<ContextMenuEntry> {
        let mute_chat = cx.weak_entity();
        let mute_user_id = user_id.to_owned();
        let mute_row = ContextMenuEntry::Element(std::rc::Rc::new(move |menu, cx| {
            let store = cx.global::<VoiceStore>();
            let muted = if stream {
                store.screen_mixes.is_muted(&mute_user_id)
            } else {
                store.mixes.is_muted(&mute_user_id)
            };
            let chat = mute_chat.clone();
            let user_id = mute_user_id.clone();
            voice_mix_item(
                if stream {
                    "context-voice-mute-stream"
                } else {
                    "context-voice-mute-user"
                },
                cx,
            )
            .content(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .items_center()
                    .justify_between()
                    .child(div().typography(TypographyLevel::BodyXs).child(if stream {
                        t("chat:voice.controls.muteStream")
                    } else {
                        t("chat:voice.controls.muteUser")
                    }))
                    .child(mutualzz_ui::Checkbox::new(
                        if stream {
                            "context-voice-mute-stream-check"
                        } else {
                            "context-voice-mute-user-check"
                        },
                        mutualzz_ui::CheckboxProps {
                            color: mutualzz_ui_core::ColorValue::Theme(Color::Neutral),
                            checked: muted,
                            ..mutualzz_ui::CheckboxProps::default()
                        },
                    )),
            )
            .on_click(move |_event, _window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    if stream {
                        chat.toggle_screen_stream_muted(&user_id, cx)
                    } else {
                        chat.toggle_user_voice_muted(&user_id, cx)
                    }
                });
                menu.update(cx, |_menu, cx| cx.notify());
            })
            .into_any_element()
        }));

        let volume_chat = cx.weak_entity();
        let volume_user_id = user_id.to_owned();
        let volume_row = ContextMenuEntry::Element(std::rc::Rc::new(move |menu, cx| {
            let store = cx.global::<VoiceStore>();
            let (muted, volume) = if stream {
                (
                    store.screen_mixes.is_muted(&volume_user_id),
                    store.screen_mixes.volume(&volume_user_id),
                )
            } else {
                (
                    store.mixes.is_muted(&volume_user_id),
                    store.mixes.volume(&volume_user_id),
                )
            };
            let muted_color = cx.theme().typography.colors.muted;
            let change_chat = volume_chat.clone();
            let change_user_id = volume_user_id.clone();
            let change_menu = menu.clone();
            let commit_chat = volume_chat.clone();
            let commit_user_id = volume_user_id.clone();
            div()
                .min_w(px(VOICE_VOLUME_ITEM_MIN_WIDTH))
                .child(
                    voice_mix_item(
                        if stream {
                            "context-voice-stream-volume"
                        } else {
                            "context-voice-user-volume"
                        },
                        cx,
                    )
                    .content(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(div().typography(TypographyLevel::BodyXs).child(
                                        if stream {
                                            t("chat:voice.controls.streamVolume")
                                        } else {
                                            t("chat:voice.controls.userVolume")
                                        },
                                    ))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(muted_color)
                                            .child(format!("{volume}%")),
                                    ),
                            )
                            .child(
                                mutualzz_ui::Slider::new(
                                    if stream {
                                        "context-voice-stream-volume-slider"
                                    } else {
                                        "context-voice-user-volume-slider"
                                    },
                                    mutualzz_ui::SliderProps {
                                        color: mutualzz_ui_core::ColorValue::Theme(Color::Neutral),
                                        min: 0.0,
                                        max: MAX_USER_VOICE_VOLUME as f32,
                                        disabled: muted,
                                        ..mutualzz_ui::SliderProps::default()
                                    },
                                    volume as f32,
                                )
                                .on_change(move |value, _window, cx| {
                                    let _ = change_chat.update(cx, |chat, cx| {
                                        if stream {
                                            chat.set_screen_stream_volume(
                                                &change_user_id,
                                                value,
                                                false,
                                                cx,
                                            )
                                        } else {
                                            chat.set_user_voice_volume(
                                                &change_user_id,
                                                value,
                                                false,
                                                cx,
                                            )
                                        }
                                    });
                                    change_menu.update(cx, |_menu, cx| cx.notify());
                                })
                                .on_change_committed(
                                    move |value, _window, cx| {
                                        let _ = commit_chat.update(cx, |chat, cx| {
                                            if stream {
                                                chat.set_screen_stream_volume(
                                                    &commit_user_id,
                                                    value,
                                                    true,
                                                    cx,
                                                )
                                            } else {
                                                chat.set_user_voice_volume(
                                                    &commit_user_id,
                                                    value,
                                                    true,
                                                    cx,
                                                )
                                            }
                                        });
                                    },
                                ),
                            ),
                    ),
                )
                .into_any_element()
        }));
        if stream {
            vec![mute_row, volume_row]
        } else {
            vec![
                mute_row,
                self.user_soundboard_mute_entry(user_id, cx),
                volume_row,
            ]
        }
    }

    fn roles_submenu(
        &self,
        user_id: &str,
        space_member: &MenuSpaceMember,
        cx: &mut Context<Self>,
    ) -> Option<ContextSubmenu> {
        let state = self.state.read(cx);
        let space = state
            .spaces
            .iter()
            .find(|space| space.id == space_member.space_id)?;
        let me = state.current_user.as_ref()?.id.clone();
        let my_role_ids = state
            .own_space_member(&space.id)
            .map(|member| member.role_ids())
            .unwrap_or_default();
        let my_permissions = state.own_space_permissions(&space.id);
        let mut target_role_ids = space_member.role_ids.clone();
        for (role_id, has_role) in &self.user_menu_role_overrides {
            target_role_ids.retain(|existing| existing != role_id);
            if *has_role {
                target_role_ids.push(role_id.clone());
            }
        }
        let can_manage_roles = can_manage_member(
            &ManageCheck {
                space,
                actor_id: &me,
                actor_role_ids: &my_role_ids,
                actor_permissions: my_permissions,
                target_id: user_id,
                target_role_ids: &target_role_ids,
            },
            PERMISSION_MANAGE_ROLES,
        );
        let hierarchy = RoleHierarchy::new(
            space,
            &me,
            &my_role_ids,
            has_permission(my_permissions, PERMISSION_ADMINISTRATOR),
        );
        let ordered = roles_by_hierarchy(space);
        let has_role = |role_id: &str| target_role_ids.iter().any(|id| id == role_id);
        let rows: Vec<(mutualzz_protocol::Role, bool, RoleRowMode)> = if can_manage_roles {
            let locked = ordered
                .iter()
                .filter(|role| has_role(&role.id) && !hierarchy.can_assign(role))
                .map(|role| ((*role).clone(), true, RoleRowMode::Locked));
            let manageable = ordered
                .iter()
                .filter(|role| hierarchy.can_assign(role))
                .map(|role| ((*role).clone(), has_role(&role.id), RoleRowMode::Toggle));
            locked.chain(manageable).collect()
        } else {
            ordered
                .iter()
                .filter(|role| has_role(&role.id))
                .map(|role| ((*role).clone(), true, RoleRowMode::Static))
                .collect()
        };
        let chat = cx.weak_entity();
        let space_id = space.id.clone();
        let target_user = user_id.to_owned();
        let elements: Vec<ContextMenuElement> = if rows.is_empty() && can_manage_roles {
            let create_chat = chat.clone();
            let create_space = space_id.clone();
            vec![Rc::new(move |menu, _cx: &mut App| {
                let create_chat = create_chat.clone();
                let create_space = create_space.clone();
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(1.25))
                    .h(px(ROLES_SUBMENU_HEIGHT))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(t("chat:contextMenu.noRolesToAssign")),
                    )
                    .child(
                        Button::new(
                            "context-create-role",
                            t("chat:contextMenu.createRole"),
                            ButtonProps {
                                color: ButtonColor::from(Color::Info),
                                size: SizeValue::Size(Size::Sm),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            let _ = create_chat.update(cx, |chat, cx| {
                                chat.create_space_role(create_space.clone(), window, cx)
                            });
                            menu.update(cx, |menu, cx| menu.hide(window, cx));
                        }),
                    )
                    .into_any_element()
            })]
        } else {
            rows.into_iter()
                .map(|(role, checked, mode)| {
                    let chat = chat.clone();
                    let space_id = space_id.clone();
                    let target_user = target_user.clone();
                    let element: ContextMenuElement = Rc::new(move |_menu, cx: &mut App| {
                        role_row(
                            &role,
                            checked,
                            mode,
                            {
                                let chat = chat.clone();
                                let space_id = space_id.clone();
                                let target_user = target_user.clone();
                                let role_id = role.id.clone();
                                move |cx: &mut App| {
                                    let _ = chat.update(cx, |chat, cx| {
                                        chat.toggle_member_role(
                                            space_id.clone(),
                                            target_user.clone(),
                                            role_id.clone(),
                                            !checked,
                                            cx,
                                        )
                                    });
                                }
                            },
                            cx,
                        )
                    });
                    element
                })
                .collect()
        };
        Some(ContextSubmenu {
            label: SharedString::from(t("chat:contextMenu.roles")),
            arrow: (IconName::ArrowLeft, Weight::Regular),
            items: Vec::new(),
            elements,
            disabled: false,
            max_height: Some(ROLES_SUBMENU_HEIGHT),
            empty_text: Some(SharedString::from(t("chat:contextMenu.noRolesAssigned"))),
            start_icon: None,
            on_click: None,
            divider_before: None,
            submenus: Vec::new(),
        })
    }

    pub(crate) fn open_member_timeout(
        &mut self,
        space_id: String,
        user: User,
        cx: &mut Context<Self>,
    ) {
        self.open_member_modal(MemberModal::Timeout { space_id, user }, cx);
    }

    pub(super) fn open_member_modal(&mut self, modal: MemberModal, cx: &mut Context<Self>) {
        self.member_modal = Some(modal);
        cx.notify();
    }

    pub(super) fn member_modal_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.member_modal.clone()?;
        let close_chat = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_chat.update(cx, |chat, cx| {
                chat.member_modal = None;
                cx.notify();
            });
        });
        let done_chat = cx.weak_entity();
        let on_done: crate::components::modals::modal_form::FormDone = Rc::new(move |cx| {
            let _ = done_chat.update(cx, |chat, cx| {
                chat.member_modal = None;
                cx.notify();
            });
        });
        let save_chat = cx.weak_entity();
        let on_save: crate::components::modals::member_nickname_modal::SaveSpaceProfile =
            Rc::new(move |space_id, fields, cx| {
                save_chat
                    .update(cx, |chat, cx| {
                        chat.update_space_member_profile(space_id, fields, cx)
                    })
                    .unwrap_or_else(|_| Task::ready(Err(String::new())))
            });
        let element = match modal {
            MemberModal::Nickname {
                space_id,
                user,
                nickname,
            } => crate::components::modals::member_nickname_modal::member_nickname_modal(
                crate::components::modals::member_nickname_modal::MemberNicknameProps {
                    space_id,
                    user_id: user.id.clone(),
                    name: user.display_name().to_owned(),
                    placeholder: user.display_name().to_owned(),
                    nickname,
                    on_save,
                    on_close,
                    on_done,
                },
                window,
                cx,
            ),
            MemberModal::Kick { space_id, user } => {
                crate::components::modals::member_kick::member_kick(
                    crate::components::modals::member_kick::MemberKickProps {
                        rest: self.rest.clone(),
                        space_id,
                        user_id: user.id.clone(),
                        username: user.username.clone(),
                        on_close,
                        on_done,
                    },
                    window,
                    cx,
                )
            }
            MemberModal::Timeout { space_id, user } => {
                crate::components::modals::member_timeout::member_timeout(
                    crate::components::modals::member_timeout::MemberTimeoutProps {
                        rest: self.rest.clone(),
                        space_id,
                        user_id: user.id.clone(),
                        name: user.display_name().to_owned(),
                        on_close,
                        on_done,
                    },
                    window,
                    cx,
                )
            }
            MemberModal::Ban { space_id, user } => {
                crate::components::modals::member_ban::member_ban(
                    crate::components::modals::member_ban::MemberBanProps {
                        rest: self.rest.clone(),
                        space_id,
                        user_id: user.id.clone(),
                        name: user.display_name().to_owned(),
                        on_close,
                        on_done,
                    },
                    window,
                    cx,
                )
            }
        };
        Some(element)
    }

    fn remove_member_timeout(&mut self, space_id: String, user: User, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let user_id = user.id.clone();
        let name = user.display_name().to_owned();
        let request = gpui_tokio::Tokio::spawn_result(cx, async move {
            rest.timeout_member(&space_id, &user_id, None, None).await
        });
        cx.spawn(async move |_chat, cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(_) => crate::components::toast::show_success(
                    t_args("space:moderation.timeoutRemoved", &[("name", &name)]),
                    cx,
                ),
                Err(error) => crate::components::toast::show_error(error.to_string(), cx),
            })
        })
        .detach();
    }

    fn toggle_member_role(
        &mut self,
        space_id: String,
        user_id: String,
        role_id: String,
        add: bool,
        cx: &mut Context<Self>,
    ) {
        self.user_menu_role_overrides.insert(role_id.clone(), add);
        self.refresh_user_menu(cx);
        let rest = self.rest.clone();
        let request_role = role_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            if add {
                rest.add_member_role(&space_id, &user_id, &request_role)
                    .await
            } else {
                rest.remove_member_role(&space_id, &user_id, &request_role)
                    .await
            }
        });
        cx.spawn(async move |chat, cx| {
            let Err(error) = request.await else {
                return;
            };
            let _ = chat.update(cx, |chat, cx| {
                chat.user_menu_role_overrides.insert(role_id, !add);
                chat.refresh_user_menu(cx);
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

    fn create_space_role(&mut self, space_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request_space = space_id.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.create_space_role(&request_space).await },
            );
        let window_handle = window.window_handle();
        cx.spawn(async move |chat, cx| {
            let Ok(role) = request.await else {
                return;
            };
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    chat.state.update(cx, |state, cx| {
                        state.upsert_role(role);
                        cx.notify();
                    });
                    chat.show_space_settings(space_id, Some("roles".to_owned()), window, cx);
                });
            });
        })
        .detach();
    }

    fn invite_user_to_space(
        &mut self,
        space_id: String,
        user: User,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let channel_id =
            self.selected_channel_id
                .as_ref()
                .filter(|channel_id| {
                    state.channels.get(*channel_id).is_some_and(|channel| {
                        channel.space_id.as_deref() == Some(space_id.as_str())
                    })
                })
                .cloned()
                .or_else(|| mutualzz_client::navigation::first_navigable_channel(state, &space_id));
        let existing_dm = state
            .direct_message_channel_with(&user.id)
            .map(|channel| channel.id.clone());
        let rest = self.rest.clone();
        let recipient_id = user.id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let invite = rest
                .create_space_invite(&space_id, channel_id.as_deref())
                .await?;
            let (dm_channel_id, opened) = match existing_dm {
                Some(channel_id) => (channel_id, None),
                None => {
                    let channel = rest.open_direct_message(&recipient_id).await?;
                    (channel.id.clone(), Some(channel))
                }
            };
            let nonce = mutualzz_client::generate_snowflake();
            rest.send_coded_links(&dm_channel_id, &nonce, &[(SPACE_INVITE_TYPE, &invite.code)])
                .await?;
            Ok(opened)
        });
        let display_name = user.display_name().to_owned();
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| match result {
                Ok(opened) => {
                    if let Some(channel) = opened {
                        chat.state
                            .update(cx, |state, _cx| state.add_channel(channel));
                    }
                    crate::components::toast::show_success(
                        t_args(
                            "chat:contextMenu.inviteSent",
                            &[("displayName", &display_name)],
                        ),
                        cx,
                    );
                }
                Err(_) => {
                    crate::components::toast::show_error(t("chat:contextMenu.inviteSendFailed"), cx)
                }
            });
        })
        .detach();
    }

    fn run_user_menu_action(
        &mut self,
        action: UserMenuAction,
        user_id: String,
        cx: &mut Context<Self>,
    ) {
        if let UserMenuAction::AddFriend = action {
            self.send_friend_request(user_id, cx);
            return;
        }
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            match action {
                UserMenuAction::AcceptFriend => rest.accept_friend_request(&user_id).await,
                UserMenuAction::DeclineFriend => rest.decline_friend_request(&user_id).await,
                UserMenuAction::RemoveFriend => rest.cancel_friend_request(&user_id).await,
                UserMenuAction::Block => rest.block_user(&user_id).await,
                UserMenuAction::Unblock => rest.unblock_user(&user_id).await,
                UserMenuAction::AddFriend => Ok(()),
            }
        });
        cx.spawn(async move |_chat, _cx| {
            let _ = request.await;
        })
        .detach();
    }

    fn close_direct_message(
        &mut self,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.update(cx, |state, cx| {
            state.remove_channel(&channel_id);
            cx.notify();
        });
        if self.selected_channel_id.as_deref() == Some(channel_id.as_str()) {
            self.navigate(AppRoute::DirectMessagesHome, window, cx);
        }
        let rest = self.rest.clone();
        Tokio::spawn(cx, async move {
            if let Err(error) = rest.close_direct_message(&channel_id).await {
                eprintln!("failed to close DM {channel_id}: {error:#}");
            }
        })
        .detach();
    }

    fn remove_group_recipient(
        &mut self,
        channel_id: String,
        user_id: String,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        Tokio::spawn(cx, async move {
            if let Err(error) = rest.remove_group_recipient(&channel_id, &user_id).await {
                eprintln!("failed to remove {user_id} from {channel_id}: {error:#}");
            }
        })
        .detach();
    }

    fn open_user_report(&mut self, user_id: String, cx: &mut Context<Self>) {
        self.open_report("user", user_id, &t("chat:contextMenu.reportAccount"), cx);
    }

    pub(crate) fn open_report(
        &mut self,
        target_type: &'static str,
        target_id: String,
        content_label: &str,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let modal =
            cx.new(|cx| ReportContentModal::new(target_type, target_id, content_label, rest, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, _event: &ReportClosed, cx| {
            chat.user_report_modal = None;
            cx.notify();
        });
        self.user_report_modal = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn user_report_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (modal, _subscription) = self.user_report_modal.as_ref()?;
        let close = cx.weak_entity();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("report-user-modal"),
                Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| {
                        chat.user_report_modal = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }
}
