use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, Pixels, Point};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::permissions::{
    PERMISSION_CREATE_INVITES, PERMISSION_MANAGE_CHANNELS, has_permission,
};
use mutualzz_ui_core::Color;

use super::*;
use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu, group_entries};

const MENU_ELEVATION: i8 = 1;
const MENU_ELEVATION_EMBOSSED: i8 = 5;

#[derive(Clone)]
pub(super) struct ChannelDeleteState {
    channel_id: String,
    space_id: String,
    name: String,
    category_with_children: bool,
    pending: bool,
}

pub fn open_channel_menu(
    space_id: String,
    channel_id: String,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_channel_menu(space_id, channel_id, position, window, cx)
    });
}

pub fn open_channel_message(
    channel_id: String,
    message_id: Option<String>,
    can_reopen_direct_message: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.open_channel_message(
            &channel_id,
            message_id,
            can_reopen_direct_message,
            window,
            cx,
        )
    });
}

pub fn open_channel_settings(
    space_id: String,
    channel_id: String,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_channel_settings(space_id, channel_id, window, cx)
    });
}

pub fn open_channel_create(
    space_id: String,
    parent_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_channel_create(space_id, parent_id, window, cx)
    });
}

pub fn open_channel_list_menu(
    space_id: String,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_channel_list_menu(space_id, position, window, cx)
    });
}

impl ChatView {
    fn show_channel_menu(
        &mut self,
        space_id: String,
        channel_id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(channel) = state.channels.get(&channel_id) else {
            return;
        };
        let can_modify = state.has_channel_permission(&channel_id, PERMISSION_MANAGE_CHANNELS);
        let can_open_settings = can_modify
            || state.has_channel_permission(
                &channel_id,
                mutualzz_client::permissions::PERMISSION_MANAGE_ROLES,
            );
        let can_invite = state.has_channel_permission(&channel_id, PERMISSION_CREATE_INVITES);
        let is_category = channel.channel_type == ChannelType::Category;
        let can_pin_to_overlay =
            matches!(channel.channel_type, ChannelType::Text | ChannelType::Voice);
        let has_children = state
            .channels
            .values()
            .any(|candidate| candidate.parent_id.as_deref() == Some(channel_id.as_str()));
        let has_read_state = state.read_states.contains_key(&channel_id);
        let name = channel.name.clone().unwrap_or_default();
        let read_group = if has_read_state {
            self.read_state_entries(&channel_id, cx)
        } else {
            Vec::new()
        };
        let overlay_group: Vec<ContextMenuEntry> = if can_pin_to_overlay {
            self.overlay_pin_entry(&channel_id, cx)
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        let mut manage_group = Vec::new();
        if !is_category && can_invite {
            let invite_space = space_id.clone();
            let invite_channel = channel_id.clone();
            let invite_chat = cx.weak_entity();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.inviteToChannel"), move |_window, cx| {
                    let invite_space = invite_space.clone();
                    let invite_channel = invite_channel.clone();
                    let _ = invite_chat.update(cx, |chat, cx| {
                        chat.open_space_invite(invite_space, Some(invite_channel), cx)
                    });
                })
                .end_icon(IconName::PaperPlaneTilt, Weight::Fill),
            ));
        }
        if can_open_settings {
            let settings_space = space_id.clone();
            let settings_channel = channel_id.clone();
            let settings_chat = cx.weak_entity();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(
                    if is_category {
                        t("chat:contextMenu.editCategory")
                    } else {
                        t("chat:contextMenu.editChannel")
                    },
                    move |window, cx| {
                        let space_id = settings_space.clone();
                        let channel_id = settings_channel.clone();
                        let _ = settings_chat.update(cx, |chat, cx| {
                            chat.show_channel_settings(space_id, channel_id, window, cx)
                        });
                    },
                )
                .end_icon(IconName::Gear, Weight::Fill),
            ));
        }
        let mut copy_group = Vec::new();
        if !is_category {
            let url = mutualzz_client::app_url::build_channel_url(&space_id, &channel_id);
            let mut copy_submenu = ContextSubmenu::new(t("chat:actions.copy"));
            copy_submenu.items = vec![
                ContextItem::new(t("chat:contextMenu.copyLink"), move |_window, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                })
                .end_icon(IconName::Link, Weight::Fill),
            ];
            copy_group.push(ContextMenuEntry::Submenu(copy_submenu));
        }
        let mut danger_group = Vec::new();
        if can_modify {
            let delete_chat = cx.weak_entity();
            let delete_state = ChannelDeleteState {
                channel_id: channel_id.clone(),
                space_id: space_id.clone(),
                name,
                category_with_children: is_category && has_children,
                pending: false,
            };
            danger_group.push(ContextMenuEntry::Item(
                ContextItem::new(
                    if is_category {
                        t("chat:contextMenu.deleteCategory")
                    } else {
                        t("chat:contextMenu.deleteChannel")
                    },
                    move |_window, cx| {
                        let delete_state = delete_state.clone();
                        let _ = delete_chat.update(cx, |chat, cx| {
                            chat.channel_delete = Some(delete_state);
                            cx.notify();
                        });
                    },
                )
                .color(Color::Danger)
                .end_icon(IconName::Trash, Weight::Fill),
            ));
        }
        let mut follow_group =
            vec![self.channel_follow_entry(&space_id, &channel_id, is_category, cx)];
        if is_category {
            follow_group.extend(self.show_all_channels_entries(&space_id, cx));
        }
        let entries = group_entries(vec![
            read_group,
            follow_group,
            overlay_group,
            manage_group,
            copy_group,
            danger_group,
        ]);
        if entries.is_empty() {
            return;
        }
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    fn show_channel_create(
        &mut self,
        space_id: String,
        parent_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::components::channel::channel_create_modal::{
            ChannelCreateEvent, ChannelCreateModal,
        };
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let parent_name = parent_id.as_deref().and_then(|parent_id| {
            self.state
                .read(cx)
                .channels
                .get(parent_id)
                .and_then(|parent| parent.name.clone())
        });
        let modal = cx.new(|cx| {
            ChannelCreateModal::new(
                rest,
                client_state,
                space_id,
                parent_id,
                parent_name,
                window,
                cx,
            )
        });
        let subscription = cx.subscribe_in(
            &modal,
            window,
            |chat, _modal, event: &ChannelCreateEvent, window, cx| {
                if let ChannelCreateEvent::Created {
                    space_id,
                    channel_id,
                    navigable: true,
                } = event
                {
                    chat.navigate(
                        AppRoute::SpaceChannel {
                            space_id: space_id.clone(),
                            channel_id: channel_id.clone(),
                        },
                        window,
                        cx,
                    );
                }
                chat.channel_create = None;
                cx.notify();
            },
        );
        self.channel_create = Some((modal, subscription));
        cx.notify();
    }

    fn show_channel_list_menu(
        &mut self,
        space_id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let permissions = self.state.read(cx).own_space_permissions(&space_id);
        let mut create_group = Vec::new();
        if has_permission(permissions, PERMISSION_MANAGE_CHANNELS) {
            let channel_space = space_id.clone();
            create_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.createChannel"), move |window, cx| {
                    open_channel_create(channel_space.clone(), None, window, cx);
                })
                .end_icon(IconName::Hash, Weight::Regular),
            ));
            let create_chat = cx.weak_entity();
            let create_space = space_id.clone();
            create_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.createCategory"), move |_window, cx| {
                    let create_space = create_space.clone();
                    let _ = create_chat.update(cx, |chat, cx| {
                        chat.category_create = Some(create_space);
                        cx.notify();
                    });
                })
                .end_icon(IconName::Clipboard, Weight::Fill),
            ));
        }
        let mut invite_group = Vec::new();
        if has_permission(permissions, PERMISSION_CREATE_INVITES) {
            let invite_chat = cx.weak_entity();
            let invite_space = space_id.clone();
            invite_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.inviteToSpace"), move |_window, cx| {
                    let invite_space = invite_space.clone();
                    let _ = invite_chat.update(cx, |chat, cx| {
                        chat.open_space_invite(invite_space, None, cx)
                    });
                })
                .end_icon(IconName::PaperPlaneTilt, Weight::Fill),
            ));
        }
        let channels_group = self.show_all_channels_entries(&space_id, cx);
        let entries = group_entries(vec![channels_group, create_group, invite_group]);
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    fn delete_channel(&mut self, parent_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(delete) = self.channel_delete.as_mut() else {
            return;
        };
        delete.pending = true;
        let channel_id = delete.channel_id.clone();
        let space_id = delete.space_id.clone();
        let is_category = delete.category_with_children;
        cx.notify();
        let rest = self.rest.clone();
        let request_channel = channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_channel(&request_channel, parent_only, Some(&space_id))
                .await
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |chat, cx| {
            let succeeded = request.await.is_ok();
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    if succeeded {
                        chat.channel_delete = None;
                        if !is_category
                            && chat.selected_channel_id.as_deref() == Some(channel_id.as_str())
                        {
                            chat.navigate(AppRoute::SpacesList, window, cx);
                        }
                    } else if let Some(delete) = chat.channel_delete.as_mut() {
                        delete.pending = false;
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub(super) fn overlay_pin_entry(&self, channel_id: &str, cx: &App) -> Option<ContextMenuEntry> {
        if !crate::main_process::overlay::is_supported() {
            return None;
        }
        let pinned = cx
            .global::<crate::stores::app_store::AppStore>()
            .overlay_settings
            .chat_channel_id
            .as_deref()
            == Some(channel_id);
        let channel_id = channel_id.to_owned();
        Some(ContextMenuEntry::Item(
            ContextItem::new(
                if pinned {
                    t("chat:contextMenu.unpinFromOverlay")
                } else {
                    t("chat:contextMenu.pinToOverlay")
                },
                move |window, cx| {
                    let next = (!pinned).then(|| channel_id.clone());
                    cx.update_global::<crate::stores::app_store::AppStore, _>(|store, _cx| {
                        store.update_overlay_settings(|settings| settings.chat_channel_id = next)
                    });
                    crate::main_process::overlay::sync_settings(cx);
                    window.refresh();
                },
            )
            .end_icon(IconName::PushPin, Weight::Fill),
        ))
    }

    pub(super) fn read_state_entries(
        &self,
        channel_id: &str,
        cx: &mut Context<Self>,
    ) -> Vec<ContextMenuEntry> {
        let is_unread = {
            let state = self.state.read(cx);
            state
                .channels
                .get(channel_id)
                .is_some_and(|channel| state.channel_is_unread(channel))
        };
        let channel_id = channel_id.to_owned();
        let mut entries = Vec::new();
        let read_channel = channel_id.clone();
        let read_chat = cx.weak_entity();
        entries.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:contextMenu.markAsRead"), move |_window, cx| {
                let read_channel = read_channel.clone();
                let _ = read_chat.update(cx, |chat, cx| chat.mark_channel_read(read_channel, cx));
            })
            .disabled(!is_unread),
        ));
        let patch_item = |label: &str, body: serde_json::Value, cx: &mut Context<Self>| {
            let chat = cx.weak_entity();
            let channel_id = channel_id.clone();
            ContextItem::new(label, move |_window, cx| {
                let body = body.clone();
                let channel_id = channel_id.clone();
                let _ = chat.update(cx, |chat, cx| {
                    chat.patch_channel_read_state(channel_id, body, cx)
                });
            })
        };
        let items = vec![
            patch_item(
                &t("chat:contextMenu.useSpaceDefault"),
                serde_json::json!({ "useSpaceDefault": true }),
                cx,
            ),
            patch_item(
                &t("chat:contextMenu.notificationAll"),
                serde_json::json!({
                    "notificationLevel": mutualzz_client::NOTIFICATION_LEVEL_ALL,
                    "useSpaceDefault": false,
                }),
                cx,
            ),
            patch_item(
                &t("chat:contextMenu.notificationMentions"),
                serde_json::json!({
                    "notificationLevel": mutualzz_client::NOTIFICATION_LEVEL_MENTIONS,
                    "useSpaceDefault": false,
                }),
                cx,
            ),
            patch_item(
                &t("chat:contextMenu.notificationNothing"),
                serde_json::json!({
                    "notificationLevel": mutualzz_client::NOTIFICATION_LEVEL_NOTHING,
                    "useSpaceDefault": false,
                }),
                cx,
            ),
            patch_item(
                &t("chat:contextMenu.muteChannel"),
                serde_json::json!({ "muteDuration": "forever" }),
                cx,
            ),
            patch_item(
                &t("chat:contextMenu.unmuteChannel"),
                serde_json::json!({ "muteDuration": "off" }),
                cx,
            ),
        ];
        entries.push(ContextMenuEntry::Submenu(ContextSubmenu {
            label: t("chat:contextMenu.notificationSettings").into(),
            arrow: (IconName::ArrowRight, Weight::Fill),
            items,
            elements: Vec::new(),
            disabled: false,
            max_height: None,
            empty_text: None,
            start_icon: None,
            on_click: None,
            divider_before: None,
            submenus: Vec::new(),
        }));
        entries
    }

    pub(super) fn show_channel_settings(
        &mut self,
        space_id: String,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocked_by_lockdown(cx) {
            return;
        }
        use crate::components::channel_settings::{ChannelSettingsEvent, ChannelSettingsModal};
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| {
            ChannelSettingsModal::new(rest, client_state, space_id, channel_id, window, cx)
        });
        let subscription =
            cx.subscribe(&modal, |chat, _modal, event: &ChannelSettingsEvent, cx| {
                let ChannelSettingsEvent::Close = event;
                chat.channel_settings = None;
                cx.notify();
            });
        self.channel_settings = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn channel_modals_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((modal, _subscription)) = self.channel_create.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("create-channel-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.channel_create = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some(delete) = self.channel_delete.clone() {
            let close = cx.weak_entity();
            let confirm = cx.weak_entity();
            let props = crate::components::modals::channel_action_confirm::ChannelDeleteProps {
                channel_name: delete.name.clone(),
                pending: delete.pending,
                on_delete: Rc::new(move |parent_only, window, cx| {
                    let _ =
                        confirm.update(cx, |chat, cx| chat.delete_channel(parent_only, window, cx));
                }),
                on_close: Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| {
                        chat.channel_delete = None;
                        cx.notify();
                    });
                }),
            };
            elements.push(if delete.category_with_children {
                crate::components::modals::channel_action_confirm::category_delete_modal(
                    props, window, cx,
                )
            } else {
                crate::components::modals::channel_action_confirm::channel_action_confirm(
                    props, window, cx,
                )
            });
        }
        if let Some(space_id) = self.category_create.clone() {
            let close = cx.weak_entity();
            let done = cx.weak_entity();
            elements.push(
                crate::components::channel::category_create_modal::category_create_modal(
                    crate::components::channel::category_create_modal::CategoryCreateProps {
                        rest: self.rest.clone(),
                        client_state: self.state.clone(),
                        space_id,
                        on_close: Rc::new(move |_window, cx| {
                            let _ = close.update(cx, |chat, cx| {
                                chat.category_create = None;
                                cx.notify();
                            });
                        }),
                        on_done: Rc::new(move |cx| {
                            let _ = done.update(cx, |chat, cx| {
                                chat.category_create = None;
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
}
