use mutualzz_client::threads::thread_label_key;
use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{App, Pixels, Point};
use gpui_phosphor::{IconName, Weight};
use mutualzz_ui_core::Color;

use super::*;
use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, group_entries};
use crate::components::thread::create_thread_modal::{CreateThreadEvent, CreateThreadModal};
use crate::components::thread::thread_add_members_modal::{
    ThreadAddMembersEvent, ThreadAddMembersModal,
};
use crate::components::thread::thread_error_message;
use crate::components::thread::thread_members_modal::{ThreadMembersEvent, ThreadMembersModal};
use crate::components::thread::thread_settings_modal::{ThreadSettingsEvent, ThreadSettingsModal};

const MENU_ELEVATION: i8 = 1;
const MENU_ELEVATION_EMBOSSED: i8 = 5;

pub fn open_thread_menu(
    thread_id: String,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_thread_menu(thread_id, position, window, cx)
    });
}

pub fn open_thread_panel(thread_id: String, window: &mut Window, cx: &mut App) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.open_thread_in_panel(thread_id, window, cx)
    });
}

pub fn open_thread_full_view(thread_id: String, window: &mut Window, cx: &mut App) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.open_thread_full_view(&thread_id, window, cx)
    });
}

pub fn close_thread_panel(cx: &mut App) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| chat.close_thread_panel(cx));
}

pub fn open_create_thread(
    parent_id: String,
    starter_message: Option<(String, Option<String>)>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.show_create_thread(parent_id, starter_message, window, cx)
    });
}

pub fn join_thread(thread_id: String, cx: &mut App) {
    let Some(chat) = space_menu::opener_chat(cx) else {
        return;
    };
    chat.update(cx, |chat, cx| {
        chat.set_thread_membership(thread_id, true, cx)
    });
}

pub fn thread_action_pending(thread_id: &str, cx: &App) -> bool {
    space_menu::opener_chat(cx)
        .is_some_and(|chat| chat.read(cx).thread_actions_pending.contains(thread_id))
}

impl ChatView {
    pub(crate) fn open_thread_full_view(
        &mut self,
        thread_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_thread_panel(cx);
        self.open_thread(thread_id, window, cx);
    }

    pub(crate) fn open_thread_in_panel(
        &mut self,
        thread_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_thread_id = Some(thread_id.clone());
        cx.notify();
        if self.state.read(cx).channels.contains_key(&thread_id) {
            self.ensure_thread_pane(window, cx);
            return;
        }
        let rest = self.rest.clone();
        let request_thread_id = thread_id.clone();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.get_channel(&request_thread_id).await },
        );
        cx.spawn_in(window, async move |chat, cx| {
            let result = request.await;
            let _ = chat.update_in(cx, |chat, window, cx| {
                if chat.open_thread_id.as_deref() != Some(thread_id.as_str()) {
                    return;
                }
                match result {
                    Ok(thread) => {
                        chat.state
                            .update(cx, |state, _cx| state.upsert_channel(thread));
                        chat.ensure_thread_pane(window, cx);
                    }
                    Err(_) => chat.close_thread_panel(cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_thread_id(&self) -> Option<&str> {
        self.open_thread_id.as_deref()
    }

    pub(crate) fn close_thread_panel(&mut self, cx: &mut Context<Self>) {
        self.open_thread_id = None;
        if let Some(pane) = self.thread_pane.take() {
            pane.update(cx, |pane, cx| pane.stash(cx));
        }
        cx.notify();
    }

    fn ensure_thread_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread_id) = self.open_thread_id.clone() else {
            return;
        };
        if self
            .thread_pane
            .as_ref()
            .is_some_and(|pane| pane.read(cx).channel_id() == thread_id)
        {
            return;
        }
        if let Some(pane) = self.thread_pane.take() {
            pane.update(cx, |pane, cx| pane.stash(cx));
        }
        let state = self.state.read(cx);
        let Some(thread) = state.channels.get(&thread_id) else {
            return;
        };
        let label = SharedString::from(state.channel_label(thread));
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let rest = self.rest.clone();
        let chat_view = cx.weak_entity();
        let client_state = self.state.clone();
        self.thread_pane = Some(cx.new(|cx| {
            let mut pane = MessagePane::new(
                OpenChannel {
                    id: thread_id.clone(),
                    label,
                    topic: None,
                },
                current_user_id,
                rest,
                chat_view,
                client_state,
                window,
                cx,
            );
            pane.set_thread_panel(true);
            pane
        }));
        self.mark_channel_read(thread_id, cx);
        cx.notify();
    }

    pub(super) fn sync_thread_panel(&mut self, cx: &mut Context<Self>) {
        let Some(thread_id) = self.open_thread_id.clone() else {
            return;
        };
        let state = self.state.read(cx);
        let keep = match state.channels.get(&thread_id) {
            Some(thread) => {
                thread.parent_id.as_deref() == self.selected_channel_id.as_deref()
                    && state.can_view_channel(&thread_id)
            }
            None => self.thread_pane.is_none(),
        };
        if !keep {
            self.close_thread_panel(cx);
        }
    }

    pub(crate) fn thread_pane_for(
        &self,
        channel_id: &str,
        cx: &App,
    ) -> Option<Entity<MessagePane>> {
        let thread_id = self.open_thread_id.as_deref()?;
        let state = self.state.read(cx);
        let thread = state.channels.get(thread_id)?;
        if thread.parent_id.as_deref() != Some(channel_id) || !state.can_view_channel(thread_id) {
            return None;
        }
        self.thread_pane.clone()
    }

    pub(super) fn channel_thread_entries(
        &self,
        parent_id: &str,
        cx: &App,
    ) -> Vec<crate::components::thread::channel_thread_rows::ChannelThreadEntry> {
        let state = self.state.read(cx);
        let parent_active = self.selected_channel_id.as_deref() == Some(parent_id);
        state
            .joined_active_threads_for_parent(parent_id)
            .into_iter()
            .map(
                |thread| crate::components::thread::channel_thread_rows::ChannelThreadEntry {
                    id: thread.id.clone(),
                    name: thread.name.clone().unwrap_or_default(),
                    is_forum_post: state.is_forum_post(&thread.id),
                    is_unread: state.channel_is_unread(thread),
                    mention_count: state.channel_unread(thread).display_mention_count,
                    active: self.selected_channel_id.as_deref() == Some(thread.id.as_str()),
                    open_in_panel: parent_active
                        && self.open_thread_id.as_deref() == Some(thread.id.as_str()),
                },
            )
            .collect()
    }

    pub(super) fn mark_open_thread_read(&mut self, cx: &mut Context<Self>) {
        if self.thread_pane.is_none() {
            return;
        }
        if let Some(thread_id) = self.open_thread_id.clone() {
            self.mark_channel_read(thread_id, cx);
        }
    }

    pub(super) fn show_create_thread(
        &mut self,
        parent_id: String,
        starter_message: Option<(String, Option<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| {
            CreateThreadModal::new(rest, client_state, parent_id, starter_message, window, cx)
        });
        let subscription = cx.subscribe_in(
            &modal,
            window,
            |chat, _modal, event: &CreateThreadEvent, window, cx| {
                if let CreateThreadEvent::Created(thread_id) = event {
                    chat.open_thread_in_panel(thread_id.clone(), window, cx);
                }
                chat.thread_create = None;
                cx.notify();
            },
        );
        self.thread_create = Some((modal, subscription));
        cx.notify();
    }

    fn show_thread_settings(
        &mut self,
        thread_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal =
            cx.new(|cx| ThreadSettingsModal::new(rest, client_state, thread_id, window, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, event: &ThreadSettingsEvent, cx| {
            let ThreadSettingsEvent::Close = event;
            chat.thread_settings = None;
            cx.notify();
        });
        self.thread_settings = Some((modal, subscription));
        cx.notify();
    }

    fn show_thread_members(&mut self, thread_id: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal_thread_id = thread_id.clone();
        let modal = cx.new(|cx| ThreadMembersModal::new(rest, client_state, modal_thread_id, cx));
        let subscription = cx.subscribe(
            &modal,
            move |chat, _modal, event: &ThreadMembersEvent, cx| match event {
                ThreadMembersEvent::Close => {
                    chat.thread_members = None;
                    cx.notify();
                }
                ThreadMembersEvent::AddMembers => {
                    chat.show_thread_add_members(thread_id.clone(), cx)
                }
            },
        );
        self.thread_members = Some((modal, subscription));
        cx.notify();
    }

    fn show_thread_add_members(&mut self, thread_id: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| ThreadAddMembersModal::new(rest, client_state, thread_id, cx));
        let subscription =
            cx.subscribe(&modal, |chat, _modal, event: &ThreadAddMembersEvent, cx| {
                let ThreadAddMembersEvent::Close = event;
                chat.thread_add_members = None;
                cx.notify();
            });
        self.thread_add_members = Some((modal, subscription));
        cx.notify();
    }

    fn update_thread(
        &mut self,
        thread_id: String,
        patch: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        if !self.thread_actions_pending.insert(thread_id.clone()) {
            return;
        }
        let rest = self.rest.clone();
        let request_thread_id = thread_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_thread(&request_thread_id, &patch).await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.thread_actions_pending.remove(&thread_id);
                match result {
                    Ok(thread) => chat
                        .state
                        .update(cx, |state, _cx| state.upsert_channel(thread)),
                    Err(error) => {
                        crate::components::toast::show_error(thread_error_message(&error), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn set_thread_membership(
        &mut self,
        thread_id: String,
        join: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.thread_actions_pending.insert(thread_id.clone()) {
            return;
        }
        cx.notify();
        let rest = self.rest.clone();
        let request_thread_id = thread_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            if join {
                rest.join_thread(&request_thread_id).await
            } else {
                rest.leave_thread(&request_thread_id).await
            }
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.thread_actions_pending.remove(&thread_id);
                match result {
                    Ok(()) => chat
                        .state
                        .update(cx, |state, _cx| state.set_thread_joined(&thread_id, join)),
                    Err(error) => {
                        crate::components::toast::show_error(thread_error_message(&error), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_thread(&mut self, thread_id: String, cx: &mut Context<Self>) -> Task<bool> {
        let rest = self.rest.clone();
        let request_thread_id = thread_id.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.delete_thread(&request_thread_id).await },
            );
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            chat.update(cx, |chat, cx| match result {
                Ok(()) => {
                    if chat.open_thread_id.as_deref() == Some(thread_id.as_str()) {
                        chat.close_thread_panel(cx);
                    }
                    chat.state
                        .update(cx, |state, _cx| state.remove_thread(&thread_id));
                    cx.notify();
                    true
                }
                Err(error) => {
                    crate::components::toast::show_error(thread_error_message(&error), cx);
                    false
                }
            })
            .unwrap_or(false)
        })
    }

    fn show_thread_menu(
        &mut self,
        thread_id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(thread) = state.channels.get(&thread_id) else {
            return;
        };
        let can_manage = state.can_manage_threads(&thread_id);
        let can_add_members = state.can_add_thread_members(&thread_id);
        let can_see_members = thread.is_private_thread() && state.can_view_channel(&thread_id);
        let is_owner = state.is_thread_owner(&thread_id);
        let can_edit_basics = can_manage || is_owner;
        let archived = thread.thread_archived();
        let locked = thread.thread_locked();
        let joined = thread.thread_joined();
        let is_private = thread.is_private_thread();
        let can_unarchive = can_manage || (is_owner && !locked);
        let has_space = thread.space_id.is_some();
        let name = thread.name.clone().unwrap_or_default();
        let has_read_state = state.read_states.contains_key(&thread_id);
        let is_unread = state.channel_is_unread(thread);
        let is_active = self.selected_channel_id.as_deref() == Some(thread_id.as_str());
        let pending = self.thread_actions_pending.contains(&thread_id);
        let is_forum_post = state.is_forum_post(&thread_id);
        let is_pinned_post = thread.is_pinned_post();
        let label = move |key: &str| t(&thread_label_key(is_forum_post, key));

        let mut open_group = Vec::new();
        if has_space && !is_active {
            let chat = cx.weak_entity();
            let open_thread_id = thread_id.clone();
            open_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:threads.openFullView"), move |window, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.open_thread_full_view(&open_thread_id, window, cx)
                    });
                })
                .end_icon(IconName::ArrowsOutSimple, Weight::Bold),
            ));
        }

        let mut read_group = Vec::new();
        if has_read_state {
            let chat = cx.weak_entity();
            let read_thread_id = thread_id.clone();
            read_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:contextMenu.markAsRead"), move |_window, cx| {
                    let read_thread_id = read_thread_id.clone();
                    let _ = chat.update(cx, |chat, cx| chat.mark_channel_read(read_thread_id, cx));
                })
                .disabled(!is_unread),
            ));
        }

        let mut manage_group = Vec::new();
        if can_see_members {
            let chat = cx.weak_entity();
            let members_thread_id = thread_id.clone();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:threads.members"), move |_window, cx| {
                    let members_thread_id = members_thread_id.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.show_thread_members(members_thread_id, cx)
                    });
                })
                .end_icon(IconName::Users, Weight::Fill),
            ));
        }
        if can_add_members {
            let chat = cx.weak_entity();
            let add_members_thread_id = thread_id.clone();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:threads.addMembers"), move |_window, cx| {
                    let add_members_thread_id = add_members_thread_id.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.show_thread_add_members(add_members_thread_id, cx)
                    });
                })
                .end_icon(IconName::UserPlus, Weight::Fill),
            ));
        }
        if can_edit_basics {
            let chat = cx.weak_entity();
            let settings_thread_id = thread_id.clone();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(label("settings"), move |window, cx| {
                    let settings_thread_id = settings_thread_id.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.show_thread_settings(settings_thread_id, window, cx)
                    });
                })
                .end_icon(IconName::GearSix, Weight::Fill),
            ));
            if !archived || can_unarchive {
                let chat = cx.weak_entity();
                let archive_thread_id = thread_id.clone();
                manage_group.push(ContextMenuEntry::Item(
                    ContextItem::new(
                        if archived {
                            label("unarchive")
                        } else {
                            label("archive")
                        },
                        move |_window, cx| {
                            let archive_thread_id = archive_thread_id.clone();
                            let _ = chat.update(cx, |chat, cx| {
                                chat.update_thread(
                                    archive_thread_id,
                                    serde_json::json!({ "archived": !archived }),
                                    cx,
                                )
                            });
                        },
                    )
                    .disabled(pending)
                    .end_icon(IconName::Archive, Weight::Fill),
                ));
            }
        }
        if can_manage {
            let chat = cx.weak_entity();
            let lock_thread_id = thread_id.clone();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(
                    if locked {
                        label("unlock")
                    } else {
                        label("lock")
                    },
                    move |_window, cx| {
                        let lock_thread_id = lock_thread_id.clone();
                        let _ = chat.update(cx, |chat, cx| {
                            chat.update_thread(
                                lock_thread_id,
                                serde_json::json!({ "locked": !locked }),
                                cx,
                            )
                        });
                    },
                )
                .disabled(pending)
                .end_icon(
                    if locked {
                        IconName::LockSimpleOpen
                    } else {
                        IconName::LockSimple
                    },
                    Weight::Fill,
                ),
            ));
        }

        if can_manage && is_forum_post {
            let chat = cx.weak_entity();
            let pin_thread_id = thread_id.clone();
            manage_group.push(ContextMenuEntry::Item(
                ContextItem::new(
                    if is_pinned_post {
                        t("chat:forum.unpinPost")
                    } else {
                        t("chat:forum.pinPost")
                    },
                    move |_window, cx| {
                        let pin_thread_id = pin_thread_id.clone();
                        let _ = chat.update(cx, |chat, cx| {
                            chat.update_thread(
                                pin_thread_id,
                                serde_json::json!({ "pinned": !is_pinned_post }),
                                cx,
                            )
                        });
                    },
                )
                .disabled(pending)
                .end_icon(
                    if is_pinned_post {
                        IconName::PushPinSlash
                    } else {
                        IconName::PushPin
                    },
                    Weight::Fill,
                ),
            ));
        }

        let mut danger_group = Vec::new();
        if joined || !is_private {
            let chat = cx.weak_entity();
            let membership_thread_id = thread_id.clone();
            let mut item = ContextItem::new(
                if joined {
                    label("leave")
                } else {
                    t("chat:threads.join")
                },
                move |_window, cx| {
                    let membership_thread_id = membership_thread_id.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.set_thread_membership(membership_thread_id, !joined, cx)
                    });
                },
            )
            .disabled(pending);
            if joined {
                item = item
                    .color(Color::Danger)
                    .end_icon(IconName::SignOut, Weight::Fill);
            }
            danger_group.push(ContextMenuEntry::Item(item));
        }
        if can_manage {
            let chat = cx.weak_entity();
            let delete_thread_id = thread_id.clone();
            danger_group.push(ContextMenuEntry::Item(
                ContextItem::new(label("delete"), move |window, cx| {
                    let delete_thread_id = delete_thread_id.clone();
                    let chat = chat.clone();
                    crate::components::modals::delete_confirm::confirm_delete(
                        crate::components::modals::delete_confirm::DeleteRequest {
                            modal_id: format!("delete-thread-{delete_thread_id}"),
                            title: label("deleteTitle").into(),
                            description: t_args(
                                &thread_label_key(is_forum_post, "deleteBody"),
                                &[("name", &name)],
                            )
                            .into(),
                            on_confirm: Rc::new(move |_window, cx| {
                                let delete_thread_id = delete_thread_id.clone();
                                chat.update(cx, |chat, cx| chat.delete_thread(delete_thread_id, cx))
                                    .unwrap_or_else(|_| Task::ready(false))
                            }),
                        },
                        window,
                        cx,
                    );
                })
                .color(Color::Danger)
                .disabled(pending)
                .end_icon(IconName::Trash, Weight::Fill),
            ));
        }

        let entries = group_entries(vec![open_group, read_group, manage_group, danger_group]);
        if entries.is_empty() {
            return;
        }
        let elevation = crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION);
        self.space_menu.update(cx, |menu, cx| {
            menu.show(position, elevation, entries, window, cx)
        });
    }

    pub(super) fn thread_modals_element(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some((modal, _subscription)) = self.thread_create.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("create-thread-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.thread_create = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.thread_settings.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("thread-settings-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.thread_settings = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.thread_members.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("thread-members-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.thread_members = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        if let Some((modal, _subscription)) = self.thread_add_members.as_ref() {
            let close = cx.weak_entity();
            elements.push(
                mutualzz_ui::Modal::new(
                    SharedString::from("thread-add-members-modal"),
                    Rc::new(move |_window, cx| {
                        let _ = close.update(cx, |chat, cx| {
                            chat.thread_add_members = None;
                            cx.notify();
                        });
                    }),
                    modal.clone(),
                )
                .show_close_button(false)
                .into_any_element(),
            );
        }
        elements
    }
}
