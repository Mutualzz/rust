use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::App;
use mutualzz_protocol::SpaceBan;

use super::*;
use crate::components::modals::space_action_confirm::SpaceConfirmAction;
use crate::components::settings::state::guarded;
use crate::components::space_settings::{SpaceSettingsEvent, SpaceSettingsModal};

#[derive(Clone)]
pub(super) struct RoleDeleteState {
    space_id: String,
    role_id: String,
    role_name: String,
    pending: bool,
}

#[derive(Clone)]
pub(super) struct SpaceUnbanState {
    ban: SpaceBan,
    revoking: bool,
}

pub fn open_space_settings(
    space_id: String,
    redirect_to: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_space_settings(space_id, redirect_to, window, cx)
    });
}

impl ChatView {
    pub(super) fn show_space_settings(
        &mut self,
        space_id: String,
        redirect_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocked_by_lockdown(cx) {
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let event_space_id = space_id.clone();
        let modal = cx.new(|cx| {
            SpaceSettingsModal::new(rest, client_state, space_id, redirect_to, window, cx)
        });
        let subscription = cx.subscribe_in(
            &modal,
            window,
            move |chat, _modal, event: &SpaceSettingsEvent, window, cx| {
                match event {
                    SpaceSettingsEvent::Close => chat.close_space_settings(),
                    SpaceSettingsEvent::CreateTheme => {
                        chat.open_theme_creator(Some(event_space_id.clone()), true, window, cx)
                    }
                    SpaceSettingsEvent::BrowseThemes => {
                        crate::stores::theme_creator_store::update(cx, |state| {
                            state.set_start_page(Some(
                                mutualzz_client::theme_creator::ThemeCreatorPage::Library,
                            ))
                        });
                        chat.open_theme_creator(Some(event_space_id.clone()), true, window, cx)
                    }
                    SpaceSettingsEvent::DeleteSpace => chat.confirm_space_action(
                        SpaceConfirmAction::Delete,
                        event_space_id.clone(),
                        cx,
                    ),
                    SpaceSettingsEvent::Unban(ban) => {
                        chat.space_unban = Some(SpaceUnbanState {
                            ban: ban.as_ref().clone(),
                            revoking: false,
                        });
                    }
                    SpaceSettingsEvent::DeleteRole { role_id, role_name } => {
                        chat.role_delete = Some(RoleDeleteState {
                            space_id: event_space_id.clone(),
                            role_id: role_id.clone(),
                            role_name: role_name.clone(),
                            pending: false,
                        });
                    }
                    SpaceSettingsEvent::RoleMenu { role_id, position } => chat.show_role_menu(
                        event_space_id.clone(),
                        role_id.clone(),
                        *position,
                        window,
                        cx,
                    ),
                    SpaceSettingsEvent::AddRoleMembers { role_id } => {
                        chat.show_role_add_members(event_space_id.clone(), role_id.clone(), cx)
                    }
                    SpaceSettingsEvent::EditExpression(pending) => {
                        chat.space_expression_editor = Some(pending.as_ref().clone());
                    }
                    SpaceSettingsEvent::PreviewOnboarding => {
                        chat.close_space_settings();
                        chat.navigate(AppRoute::SpaceHome(event_space_id.clone()), window, cx);
                    }
                }
                cx.notify();
            },
        );
        self.space_settings = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn close_space_settings(&mut self) {
        self.space_settings = None;
        self.space_unban = None;
        self.role_delete = None;
        self.role_add_members = None;
        self.space_expression_editor = None;
    }

    fn show_role_menu(
        &mut self,
        space_id: String,
        role_id: String,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if role_id == space_id {
            return;
        }
        let role = self
            .state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .and_then(|space| space.roles.as_ref())
            .and_then(|roles| roles.iter().find(|role| role.id == role_id))
            .cloned();
        let can_edit =
            self.space_settings.as_ref().zip(role.as_ref()).is_some_and(
                |((modal, _subscription), role)| modal.read(cx).can_edit_role(role, cx),
            );
        let Some(role_name) = role.map(|role| role.name).filter(|_name| can_edit) else {
            return;
        };
        let chat = cx.weak_entity();
        let entries = vec![crate::components::context_menu::ContextMenuEntry::Item(
            crate::components::context_item::ContextItem::new(
                t("chat:contextMenu.deleteRole"),
                move |_window, cx| {
                    let space_id = space_id.clone();
                    let role_id = role_id.clone();
                    let role_name = role_name.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.role_delete = Some(RoleDeleteState {
                            space_id,
                            role_id,
                            role_name,
                            pending: false,
                        });
                        cx.notify();
                    });
                },
            )
            .color(mutualzz_ui_core::Color::Danger)
            .end_icon(gpui_phosphor::IconName::Trash, gpui_phosphor::Weight::Fill),
        )];
        let elevation = crate::components::paper::embossed(5, 1);
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    fn show_role_add_members(&mut self, space_id: String, role_id: String, cx: &mut Context<Self>) {
        use crate::components::space_settings::role_add_members::{
            RoleAddMembersEvent, SpaceRoleAddMembersModal,
        };
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal =
            cx.new(|cx| SpaceRoleAddMembersModal::new(rest, client_state, space_id, role_id, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, event: &RoleAddMembersEvent, cx| {
            let RoleAddMembersEvent::Close = event;
            chat.role_add_members = None;
            cx.notify();
        });
        self.role_add_members = Some((modal, subscription));
        cx.notify();
    }

    fn delete_role(&mut self, cx: &mut Context<Self>) {
        let Some(delete) = self.role_delete.as_mut() else {
            return;
        };
        if delete.pending {
            return;
        }
        delete.pending = true;
        let space_id = delete.space_id.clone();
        let role_id = delete.role_id.clone();
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_space_role(&space_id, &role_id).await
        });
        cx.spawn(async move |chat, cx| {
            let succeeded = request.await.is_ok();
            let _ = chat.update(cx, |chat, cx| {
                if succeeded {
                    chat.role_delete = None;
                } else if let Some(delete) = chat.role_delete.as_mut() {
                    delete.pending = false;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn role_modals_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some(target) = self.space_expression_editor.clone() {
            let close = cx.weak_entity();
            elements.push(
                crate::components::settings::expressions::expressions_settings_page::expression_editor_modal(
                    target,
                    self.rest.clone(),
                    self.state.clone(),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_expression_editor = None;
                            cx.notify();
                        });
                    }),
                    window,
                    cx,
                ),
            );
        }
        if let Some((modal, _subscription)) = self.role_add_members.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("add-members-roles"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.role_add_members = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some(delete) = self.role_delete.clone() {
            let close = cx.weak_entity();
            let confirm = cx.weak_entity();
            elements.push(
                crate::components::modals::role_action_confirm::role_action_confirm(
                    crate::components::modals::role_action_confirm::RoleDeleteProps {
                        role_name: delete.role_name,
                        pending: delete.pending,
                        on_confirm: Rc::new(move |_window, cx| {
                            let _ = confirm.update(cx, |chat, cx| chat.delete_role(cx));
                        }),
                        on_close: Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.role_delete = None;
                                cx.notify();
                            });
                        }),
                    },
                    window,
                    cx,
                ),
            );
        }
        elements
    }

    fn revoke_ban(&mut self, cx: &mut Context<Self>) {
        let Some(unban) = self.space_unban.as_mut() else {
            return;
        };
        if unban.revoking {
            return;
        }
        unban.revoking = true;
        let ban = unban.ban.clone();
        cx.notify();
        let rest = self.rest.clone();
        let space_id = ban.space_id.clone();
        let user_id = ban.user_id.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.unban_member(&space_id, &user_id).await },
            );
        cx.spawn(async move |chat, cx| {
            let succeeded = request.await.is_ok();
            let _ = chat.update(cx, |chat, cx| {
                if succeeded {
                    let name = ban
                        .user
                        .as_ref()
                        .map(|user| user.display_name().to_owned())
                        .unwrap_or_default();
                    crate::components::toast::show_success(
                        t_args("space:bans.unbanSuccess", &[("name", &name)]),
                        cx,
                    );
                    chat.space_unban = None;
                } else if let Some(unban) = chat.space_unban.as_mut() {
                    unban.revoking = false;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn settings_modals_element(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((modal, _subscription)) = self.space_settings.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("space-settings-modal"),
                    guarded(
                        modal.read(cx).settings(),
                        Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.close_space_settings();
                                cx.notify();
                            });
                        }),
                    ),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.channel_settings.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("channel-settings-modal"),
                    guarded(
                        modal.read(cx).settings(),
                        Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.channel_settings = None;
                                cx.notify();
                            });
                        }),
                    ),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        elements
    }

    pub(super) fn space_unban_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let unban = self.space_unban.clone()?;
        let close = cx.weak_entity();
        let revoke = cx.weak_entity();
        Some(
            crate::components::modals::space_member_unban::space_member_unban(
                crate::components::modals::space_member_unban::SpaceMemberUnbanProps {
                    ban: unban.ban,
                    revoking: unban.revoking,
                    on_revoke: Rc::new(move |_window, cx| {
                        let _ = revoke.update(cx, |chat, cx| chat.revoke_ban(cx));
                    }),
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_unban = None;
                            cx.notify();
                        });
                    }),
                },
                &self.rest,
                window,
                cx,
            ),
        )
    }
}
