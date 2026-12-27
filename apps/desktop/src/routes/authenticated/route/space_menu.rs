use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, Bounds, Global, Pixels, Point, WeakEntity, point, px};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::permissions::{PERMISSION_CREATE_INVITES, has_permission};

use super::*;
use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu, group_entries};
use crate::components::modals::space_action_confirm::SpaceConfirmAction;
use crate::components::space::space_invite_to_space_modal::SpaceInviteToSpaceModal;
use mutualzz_ui_core::Color;

const MENU_ELEVATION: i8 = 1;
const MENU_ELEVATION_EMBOSSED: i8 = 5;
const HEADER_MENU_CENTER_OFFSET: f32 = 70.0;
const HEADER_MENU_GAP: f32 = 5.0;
const HEADER_REOPEN_GUARD: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Clone)]
pub(super) struct SpaceActionState {
    action: SpaceConfirmAction,
    space_id: String,
    space_name: String,
    pending: bool,
}

pub enum SpaceMenuAnchor {
    Mouse(Point<Pixels>),
    Header(Bounds<Pixels>),
}

struct SpaceMenuOpener(WeakEntity<ChatView>);

impl Global for SpaceMenuOpener {}

pub(super) fn install_space_menu(chat: WeakEntity<ChatView>, cx: &mut App) {
    cx.set_global(SpaceMenuOpener(chat));
}

pub(super) fn opener_chat(cx: &App) -> Option<gpui::Entity<ChatView>> {
    cx.try_global::<SpaceMenuOpener>()
        .and_then(|opener| opener.0.upgrade())
}

pub fn open_space_menu(
    space_id: String,
    from_sidebar: bool,
    anchor: SpaceMenuAnchor,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = cx
        .try_global::<SpaceMenuOpener>()
        .and_then(|opener| opener.0.upgrade())
    else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_space_menu(space_id, from_sidebar, anchor, window, cx)
    });
}

pub fn toggle_space_header_menu(
    space_id: String,
    header: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = cx
        .try_global::<SpaceMenuOpener>()
        .and_then(|opener| opener.0.upgrade())
    else {
        return;
    };
    chat.update(cx, |chat, cx| {
        if chat.space_menu.read(cx).is_open() {
            chat.space_menu.update(cx, |menu, cx| menu.hide(window, cx));
            return;
        }
        if chat.space_menu.read(cx).hidden_within(HEADER_REOPEN_GUARD) {
            return;
        }
        chat.show_space_menu(space_id, false, SpaceMenuAnchor::Header(header), window, cx);
    });
}

pub fn open_space_create(window: &mut Window, cx: &mut App) {
    let Some(chat) = opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| chat.open_space_invite_modal(window, cx));
}

pub fn custom_emoji_context(
    cx: &App,
) -> Option<(
    mutualzz_client::RestClient,
    gpui::Entity<mutualzz_client::ClientState>,
    Option<String>,
)> {
    let chat = opener_chat(cx)?;
    let chat = chat.read(cx);
    Some((
        chat.rest.clone(),
        chat.state.clone(),
        chat.selected_channel_id.clone(),
    ))
}

pub fn open_context_entries(
    position: Point<Pixels>,
    entries: Vec<ContextMenuEntry>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        chat.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    });
}

pub fn patch_message_preferences(patch: mutualzz_protocol::MessagePreferencesPatch, cx: &mut App) {
    let Some(chat) = opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.handle_messages_action(
            crate::components::user_settings::pages::app::app_messages_settings::MessagesAction::Patch(
                patch,
            ),
            cx,
        )
    });
}

pub fn open_group_dm_menu(
    channel_id: String,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_group_dm_menu(channel_id, position, window, cx)
    });
}

pub fn open_group_dm_add_recipient(channel_id: String, cx: &mut App) {
    let Some(chat) = opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_group_dm_add_recipient(channel_id, cx)
    });
}

pub fn open_space_invite(space_id: String, channel_id: Option<String>, cx: &mut App) {
    let Some(chat) = cx
        .try_global::<SpaceMenuOpener>()
        .and_then(|opener| opener.0.upgrade())
    else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.open_space_invite(space_id, channel_id, cx)
    });
}

impl ChatView {
    pub(crate) fn space_menu_open(&self, cx: &App) -> bool {
        self.space_menu.read(cx).is_open()
    }

    fn show_space_menu(
        &mut self,
        space_id: String,
        from_sidebar: bool,
        anchor: SpaceMenuAnchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(space) = state.spaces.iter().find(|space| space.id == space_id) else {
            return;
        };
        let vanity_code =
            mutualzz_client::space_flags::active_vanity_code(space).map(str::to_owned);
        let link_displays =
            mutualzz_client::space_profile::space_link_displays(space.visible_links());
        let is_owner = state.owns_space(&space_id);
        let can_invite = has_permission(
            state.own_space_permissions(&space_id),
            PERMISSION_CREATE_INVITES,
        );
        let is_member = state.own_space_member(&space_id).is_some();
        let space_channels = state.channels_in_space(&space_id);
        let has_unread = state.space_has_unread(&space_id);
        let channel_ids: Vec<String> = space_channels
            .into_iter()
            .map(|channel| channel.id.clone())
            .collect();
        let mut read_group = Vec::new();
        if from_sidebar {
            let read_ids = channel_ids.clone();
            let chat = cx.weak_entity();
            read_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.markAsRead"), move |_window, cx| {
                    let read_ids = read_ids.clone();
                    let _ = chat.update(cx, |chat, cx| chat.mark_space_read(read_ids, cx));
                })
                .disabled(!has_unread),
            ));
        }
        let mut member_group = Vec::new();
        if can_invite {
            let invite_space = space_id.clone();
            let chat = cx.weak_entity();
            member_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.inviteToSpace"), move |_window, cx| {
                    let invite_space = invite_space.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.open_space_invite(invite_space, None, cx)
                    });
                })
                .end_icon(IconName::PaperPlaneTilt, Weight::Fill),
            ));
        }
        if is_member {
            let profile_space = space_id.clone();
            let chat = cx.weak_entity();
            member_group.push(ContextMenuEntry::Item(ContextItem::new(
                t("space:spaceProfile.menuEdit"),
                move |window, cx| {
                    let profile_space = profile_space.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.navigate(
                            mutualzz_client::navigation::AppRoute::ProfileEditor(Some(
                                profile_space,
                            )),
                            window,
                            cx,
                        )
                    });
                },
            )));
        }
        let mut links_group = Vec::new();
        if !link_displays.is_empty() {
            let mut links_submenu = ContextSubmenu::new(t("space:menu.links"));
            links_submenu.items = link_displays
                .into_iter()
                .map(|display| {
                    let url = display.url.clone();
                    ContextItem::new(display.label, move |window, cx| {
                        crate::components::open_link::open_link(&url, window, cx)
                    })
                    .end_icon(
                        crate::components::profile::blocks::links::kind_icon(display.kind),
                        Weight::Regular,
                    )
                })
                .collect();
            links_group.push(ContextMenuEntry::Submenu(links_submenu));
        }
        let mut settings_group = self.space_notification_entries(&space_id, cx);
        if let Some(settings_submenu) = self.space_settings_submenu(&space_id, cx) {
            settings_group.push(ContextMenuEntry::Submenu(settings_submenu));
        }
        let space_url = mutualzz_client::app_url::build_space_url(&space_id);
        let mut copy_items = vec![
            ContextItem::new(t("chat:contextMenu.copyLink"), move |_window, cx| {
                crate::components::copy_link::copy_link(&space_url, cx);
            })
            .end_icon(IconName::Link, Weight::Bold),
        ];
        if let Some(vanity_code) = vanity_code {
            copy_items.push(
                ContextItem::new(t("space:vanity.copyLink"), move |_window, cx| {
                    crate::components::invite_table::copy_invite_url(&vanity_code, cx);
                    crate::components::toast::show_success(
                        t("space:invites.copiedToClipboard"),
                        cx,
                    );
                })
                .end_icon(IconName::Link, Weight::Bold),
            );
        }
        let mut copy_submenu = ContextSubmenu::new(t("chat:actions.copy"));
        copy_submenu.items = copy_items;
        let copy_group = vec![ContextMenuEntry::Submenu(copy_submenu)];
        let mut danger_group = Vec::new();
        if !is_owner {
            let report_space = space_id.clone();
            let report_chat = cx.weak_entity();
            danger_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.reportSpace"), move |_window, cx| {
                    let report_space = report_space.clone();
                    let _ = report_chat.update(cx, |chat, cx| {
                        chat.open_report(
                            "space",
                            report_space,
                            &t("chat:contextMenu.reportSpaceLabel"),
                            cx,
                        )
                    });
                })
                .color(Color::Danger)
                .end_icon(IconName::Flag, Weight::Fill),
            ));
            let leave_chat = cx.weak_entity();
            let leave_space = space_id.clone();
            danger_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.leaveSpace"), move |_window, cx| {
                    let leave_space = leave_space.clone();
                    let _ = leave_chat.update(cx, |chat, cx| {
                        chat.confirm_space_action(SpaceConfirmAction::Leave, leave_space, cx)
                    });
                })
                .color(Color::Danger)
                .end_icon(IconName::DoorOpen, Weight::Regular),
            ));
        }
        let channels_group = if is_member {
            self.show_all_channels_entries(&space_id, cx)
        } else {
            Vec::new()
        };
        let entries = group_entries(vec![
            read_group,
            member_group,
            links_group,
            channels_group,
            settings_group,
            copy_group,
            danger_group,
        ]);
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        let position = match anchor {
            SpaceMenuAnchor::Mouse(position) => position,
            SpaceMenuAnchor::Header(bounds) => point(
                bounds.left() + bounds.size.width / 2.0 - px(HEADER_MENU_CENTER_OFFSET),
                bounds.bottom() + px(HEADER_MENU_GAP),
            ),
        };
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    fn space_settings_submenu(
        &self,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Option<ContextSubmenu> {
        use crate::components::space_settings::space_settings_categories::space_settings_categories;
        let (permissions, is_owner) = {
            let state = self.state.read(cx);
            (
                state.own_space_permissions(space_id),
                state.owns_space(space_id),
            )
        };
        let categories = space_settings_categories(permissions, is_owner);
        let first_page = categories.first()?.pages.first()?.id;
        let category_submenus = categories
            .into_iter()
            .map(|category| {
                let category_first_page = category.pages[0].id;
                let items = category
                    .pages
                    .iter()
                    .map(|page| {
                        let chat = cx.weak_entity();
                        let page_space = space_id.to_owned();
                        let page_id = page.id;
                        ContextItem::new(t(page.title_key), move |window, cx| {
                            let space_id = page_space.clone();
                            let _ = chat.update(cx, |chat, cx| {
                                chat.show_space_settings(
                                    space_id,
                                    Some(page_id.to_owned()),
                                    window,
                                    cx,
                                )
                            });
                        })
                        .end_icon(page.icon, Weight::Fill)
                    })
                    .collect();
                let mut category_submenu =
                    ContextSubmenu::new(category.title_key.map(t).unwrap_or_default());
                category_submenu.items = items;
                category_submenu.on_click =
                    Some(self.open_space_settings_action(space_id, category_first_page, cx));
                category_submenu
            })
            .collect();
        let mut settings_submenu = ContextSubmenu::new(t("space:menu.spaceSettings"));
        settings_submenu.submenus = category_submenus;
        settings_submenu.on_click = Some(self.open_space_settings_action(space_id, first_page, cx));
        Some(settings_submenu)
    }

    fn open_space_settings_action(
        &self,
        space_id: &str,
        page_id: &'static str,
        cx: &mut Context<Self>,
    ) -> crate::components::context_item::ContextItemAction {
        let chat = cx.weak_entity();
        let space_id = space_id.to_owned();
        Rc::new(move |window, cx| {
            let space_id = space_id.clone();
            let _ = chat.update(cx, |chat, cx| {
                chat.show_space_settings(space_id, Some(page_id.to_owned()), window, cx)
            });
        })
    }

    fn space_notification_entries(
        &self,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Vec<ContextMenuEntry> {
        use mutualzz_client::{
            NOTIFICATION_LEVEL_ALL, NOTIFICATION_LEVEL_MENTIONS, NOTIFICATION_LEVEL_NOTHING,
            is_notification_mute_active,
        };
        let settings = self
            .state
            .read(cx)
            .space_notification_settings
            .get(space_id)
            .cloned();
        let is_muted = is_notification_mute_active(
            settings
                .as_ref()
                .and_then(|settings| settings.muted_until.as_deref()),
            chrono::Utc::now(),
        );
        let level = self.state.read(cx).space_notification_level(space_id);
        let suppress_everyone = settings
            .as_ref()
            .is_some_and(|settings| settings.suppress_everyone);
        let suppress_roles = settings
            .as_ref()
            .is_some_and(|settings| settings.suppress_roles);
        let patch_item = |label: &str, body: serde_json::Value, cx: &mut Context<Self>| {
            let chat = cx.weak_entity();
            let space_id = space_id.to_owned();
            ContextItem::new(label, move |_window, cx| {
                let body = body.clone();
                let space_id = space_id.clone();
                let _ = chat.update(cx, |chat, cx| {
                    chat.patch_space_notifications(space_id, body, cx)
                });
            })
        };
        let mut entries = Vec::new();
        if is_muted {
            entries.push(ContextMenuEntry::Item(
                patch_item(
                    &t("chat:contextMenu.unmuteSpace"),
                    serde_json::json!({ "muteDuration": "off" }),
                    cx,
                )
                .end_icon(IconName::Bell, Weight::Fill),
            ));
        } else {
            let durations = [
                (t("chat:contextMenu.muteDuration1h"), "1h"),
                (t("chat:contextMenu.muteDuration8h"), "8h"),
                (t("chat:contextMenu.muteDuration24h"), "24h"),
                (t("chat:contextMenu.muteDuration1w"), "1w"),
                (t("chat:contextMenu.muteUntilTurnBackOn"), "forever"),
            ];
            let items = durations
                .into_iter()
                .map(|(label, duration)| {
                    patch_item(&label, serde_json::json!({ "muteDuration": duration }), cx)
                })
                .collect();
            let forever_chat = cx.weak_entity();
            let forever_space = space_id.to_owned();
            entries.push(ContextMenuEntry::Submenu(ContextSubmenu {
                label: t("chat:contextMenu.muteSpace").into(),
                arrow: (IconName::ArrowRight, Weight::Fill),
                items,
                elements: Vec::new(),
                disabled: false,
                max_height: None,
                empty_text: None,
                start_icon: None,
                on_click: Some(Rc::new(move |_window, cx| {
                    let space_id = forever_space.clone();
                    let _ = forever_chat.update(cx, |chat, cx| {
                        chat.patch_space_notifications(
                            space_id,
                            serde_json::json!({ "muteDuration": "forever" }),
                            cx,
                        )
                    });
                })),
                divider_before: None,
                submenus: Vec::new(),
            }));
        }
        let settings_items = vec![
            patch_item(
                &t("chat:contextMenu.notificationAll"),
                serde_json::json!({ "level": NOTIFICATION_LEVEL_ALL }),
                cx,
            )
            .end_check(level == NOTIFICATION_LEVEL_ALL),
            patch_item(
                &t("chat:contextMenu.notificationMentions"),
                serde_json::json!({ "level": NOTIFICATION_LEVEL_MENTIONS }),
                cx,
            )
            .end_check(level == NOTIFICATION_LEVEL_MENTIONS),
            patch_item(
                &t("chat:contextMenu.notificationNothing"),
                serde_json::json!({ "level": NOTIFICATION_LEVEL_NOTHING }),
                cx,
            )
            .end_check(level == NOTIFICATION_LEVEL_NOTHING),
            patch_item(
                &t("chat:contextMenu.suppressEveryone"),
                serde_json::json!({ "suppressEveryone": !suppress_everyone }),
                cx,
            )
            .end_check(suppress_everyone),
            patch_item(
                &t("chat:contextMenu.suppressRoles"),
                serde_json::json!({ "suppressRoles": !suppress_roles }),
                cx,
            )
            .end_check(suppress_roles),
        ];
        entries.push(ContextMenuEntry::Submenu(ContextSubmenu {
            label: t("chat:contextMenu.notificationSettings").into(),
            arrow: (IconName::ArrowRight, Weight::Fill),
            items: settings_items,
            elements: Vec::new(),
            disabled: false,
            max_height: None,
            empty_text: None,
            start_icon: None,
            on_click: None,
            divider_before: Some(3),
            submenus: Vec::new(),
        }));
        entries
    }

    fn patch_space_notifications(
        &mut self,
        space_id: String,
        body: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.patch_space_notification_settings(&space_id, body)
                .await
        });
        let state = self.state.clone();
        cx.spawn(async move |_chat, cx| {
            let Ok(settings) = request.await else {
                return;
            };
            cx.update(|cx| {
                state.update(cx, |state, cx| {
                    state
                        .space_notification_settings
                        .insert(settings.space_id.clone(), settings);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub(super) fn patch_channel_read_state(
        &mut self,
        channel_id: String,
        body: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.patch_read_state(&channel_id, body).await },
            );
        let state = self.state.clone();
        cx.spawn(async move |_chat, cx| {
            let Ok(payload) = request.await else {
                return;
            };
            cx.update(|cx| {
                state.update(cx, |state, cx| {
                    state.merge_read_state(payload);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn mark_space_read(&mut self, channel_ids: Vec<String>, cx: &mut Context<Self>) {
        let read_states = self.state.update(cx, |state, cx| {
            let read_states = state.mark_channels_read(&channel_ids);
            cx.notify();
            read_states
        });
        if read_states.is_empty() {
            return;
        }
        let rest = self.rest.clone();
        Tokio::spawn(cx, async move {
            if let Err(error) = rest.ack_bulk(&read_states).await {
                eprintln!("failed to mark the space as read: {error:#}");
            }
        })
        .detach();
    }

    pub(crate) fn open_space_invite(
        &mut self,
        space_id: String,
        channel_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let channel_id = channel_id.or_else(|| {
            self.selected_channel_id.clone().filter(|selected| {
                self.state
                    .read(cx)
                    .channels
                    .get(selected)
                    .is_some_and(|channel| channel.space_id.as_deref() == Some(space_id.as_str()))
            })
        });
        let modal =
            cx.new(|cx| SpaceInviteToSpaceModal::new(rest, client_state, space_id, channel_id, cx));
        self.space_invite_modal = Some(modal);
        cx.notify();
    }

    fn open_space_invite_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.blocked_by_lockdown(cx) {
            return;
        }
        self.show_space_invite_modal(false, window, cx);
    }

    pub(crate) fn open_space_create_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_space_invite_modal(true, window, cx);
    }

    fn show_space_invite_modal(
        &mut self,
        create_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::components::space::space_invite_modal::{
            SpaceInviteModal, SpaceInviteModalEvent,
        };
        let rest = self.rest.clone();
        let display_name = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.display_name().to_owned());
        let client_state = self.state.clone();
        let modal = cx.new(|cx| {
            SpaceInviteModal::new(rest, client_state, display_name, create_only, window, cx)
        });
        let subscription = cx.subscribe_in(
            &modal,
            window,
            |chat, _modal, event: &SpaceInviteModalEvent, window, cx| {
                match event {
                    SpaceInviteModalEvent::GoToSpace(space_id) => {
                        chat.navigate(
                            mutualzz_client::navigation::AppRoute::SpaceHome(space_id.clone()),
                            window,
                            cx,
                        );
                    }
                    SpaceInviteModalEvent::Close => {}
                    SpaceInviteModalEvent::Joined {
                        space_id,
                        channel_id,
                    } => {
                        if let Some(channel_id) = channel_id {
                            chat.pending_join = Some((space_id.clone(), Some(channel_id.clone())));
                        }
                    }
                    SpaceInviteModalEvent::FriendInvite(code) => chat.open_invite(code.clone(), cx),
                    SpaceInviteModalEvent::OpenDiscordImport => {
                        chat.user_settings_initial_address = "connections/discord-import";
                        chat.user_settings_open = true;
                    }
                }
                chat.space_invite_create = None;
                cx.notify();
            },
        );
        self.space_invite_create = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn space_modals_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((modal, _subscription)) = self.group_dm_edit.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("group-dm-edit"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.group_dm_edit = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.group_dm_add_recipient.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("group-dm-add-recipient"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.group_dm_add_recipient = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.space_invite_create.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("space-create-join-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_invite_create = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some(modal) = self.space_invite_modal.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("space-invite-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.space_invite_modal = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some(confirm) = self.space_action_confirm.clone() {
            let close = cx.weak_entity();
            let run = cx.weak_entity();
            let SpaceActionState {
                action,
                space_id,
                space_name,
                pending,
            } = confirm;
            elements.push(
                crate::components::modals::space_action_confirm::space_action_confirm(
                    crate::components::modals::space_action_confirm::SpaceActionProps {
                        action,
                        space_name,
                        pending,
                        on_confirm: Rc::new(move |window, cx| {
                            let space_id = space_id.clone();
                            let _ = run.update(cx, |chat, cx| {
                                chat.run_space_action(action, space_id, window, cx)
                            });
                        }),
                        on_close: Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.space_action_confirm = None;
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

    fn show_group_dm_menu(
        &mut self,
        channel_id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(channel) = state.channels.get(&channel_id) else {
            return;
        };
        let is_owner = channel.owner_id.is_some()
            && channel.owner_id.as_deref()
                == state.current_user.as_ref().map(|user| user.id.as_str());
        let has_read_state = state.read_states.contains_key(&channel_id);
        let pending = self.group_dm_pending;
        let mut read_group = if has_read_state {
            self.read_state_entries(&channel_id, cx)
        } else {
            Vec::new()
        };
        read_group.extend(self.overlay_pin_entry(&channel_id, cx));
        let mut manage_group = Vec::new();
        if is_owner {
            let edit_channel = channel_id.clone();
            let edit_chat = cx.weak_entity();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.editGroup"), move |window, cx| {
                    let edit_channel = edit_channel.clone();
                    let _ = edit_chat.update(cx, |chat, cx| {
                        chat.show_group_dm_edit(edit_channel, window, cx)
                    });
                })
                .end_icon(IconName::NotePencil, Weight::Fill),
            ));
        }
        let leave_channel = channel_id.clone();
        let leave_chat = cx.weak_entity();
        let mut danger_group = vec![ContextMenuEntry::Item(
            ContextItem::new(t("chat:contextMenu.leaveGroup"), move |window, cx| {
                let leave_channel = leave_channel.clone();
                let _ = leave_chat.update(cx, |chat, cx| {
                    chat.leave_or_delete_group_dm(leave_channel, false, window, cx)
                });
            })
            .disabled(pending)
            .color(Color::Danger)
            .end_icon(IconName::SignOut, Weight::Fill),
        )];
        if is_owner {
            let delete_channel = channel_id.clone();
            let delete_chat = cx.weak_entity();
            danger_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.deleteGroup"), move |window, cx| {
                    let delete_channel = delete_channel.clone();
                    let _ = delete_chat.update(cx, |chat, cx| {
                        chat.leave_or_delete_group_dm(delete_channel, true, window, cx)
                    });
                })
                .disabled(pending)
                .color(Color::Danger)
                .end_icon(IconName::Trash, Weight::Fill),
            ));
        }
        let entries = group_entries(vec![read_group, manage_group, danger_group]);
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    fn show_group_dm_edit(
        &mut self,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::components::dm_channel::group_dm_edit::{GroupDmEditEvent, GroupDmEditModal};
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| GroupDmEditModal::new(rest, client_state, channel_id, window, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, event: &GroupDmEditEvent, cx| {
            let GroupDmEditEvent::Close = event;
            chat.group_dm_edit = None;
            cx.notify();
        });
        self.group_dm_edit = Some((modal, subscription));
        cx.notify();
    }

    fn leave_or_delete_group_dm(
        &mut self,
        channel_id: String,
        delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.group_dm_pending {
            return;
        }
        self.group_dm_pending = true;
        let rest = self.rest.clone();
        let request_channel = channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            if delete {
                rest.delete_group_dm(&request_channel).await
            } else {
                rest.leave_group_dm(&request_channel).await
            }
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |chat, cx| {
            let succeeded = request.await.is_ok();
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    chat.group_dm_pending = false;
                    if succeeded {
                        chat.state.update(cx, |state, cx| {
                            state.remove_channel(&channel_id);
                            cx.notify();
                        });
                        chat.navigate(
                            mutualzz_client::navigation::AppRoute::DirectMessagesHome,
                            window,
                            cx,
                        );
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn show_group_dm_add_recipient(&mut self, channel_id: String, cx: &mut Context<Self>) {
        use crate::components::dm_channel::group_dm_add_recipient::{
            GroupDmAddRecipientEvent, GroupDmAddRecipientModal,
        };
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| GroupDmAddRecipientModal::new(rest, client_state, channel_id, cx));
        let subscription = cx.subscribe(
            &modal,
            |chat, _modal, event: &GroupDmAddRecipientEvent, cx| {
                let GroupDmAddRecipientEvent::Close = event;
                chat.group_dm_add_recipient = None;
                cx.notify();
            },
        );
        self.group_dm_add_recipient = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn confirm_space_action(
        &mut self,
        action: SpaceConfirmAction,
        space_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(space_name) = self
            .state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| space.name.clone())
        else {
            return;
        };
        self.space_action_confirm = Some(SpaceActionState {
            action,
            space_id,
            space_name,
            pending: false,
        });
        cx.notify();
    }

    fn run_space_action(
        &mut self,
        action: SpaceConfirmAction,
        space_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(confirm) = self.space_action_confirm.as_mut() {
            confirm.pending = true;
        }
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            match action {
                SpaceConfirmAction::Leave => rest.leave_space(&space_id).await,
                SpaceConfirmAction::Delete => rest.delete_space(&space_id).await,
            }
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |chat, cx| {
            let succeeded = request.await.is_ok();
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    if succeeded {
                        chat.space_action_confirm = None;
                        chat.close_space_settings();
                        chat.navigate_to_resume_route(window, cx);
                    } else if let Some(confirm) = chat.space_action_confirm.as_mut() {
                        confirm.pending = false;
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }
}
