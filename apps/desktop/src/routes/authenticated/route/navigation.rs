use super::*;

impl ChatView {
    pub(super) fn apply_message_event(&mut self, event: MessageEvent, cx: &mut Context<Self>) {
        super::game_overlay::apply_overlay_message_event(&event, &self.state, cx);
        if let MessageEvent::Deleted(payload) = &event {
            let loaded = match self
                .message_pane
                .iter()
                .chain(self.thread_pane.iter())
                .find(|pane| pane.read(cx).channel_id() == payload.channel_id)
            {
                Some(pane) => pane.read(cx).has_message(&payload.id),
                None => {
                    crate::stores::message_store::has_message(&payload.channel_id, &payload.id, cx)
                }
            };
            if loaded {
                let channel_id = payload.channel_id.clone();
                self.state.update(cx, |state, _cx| {
                    state.note_thread_message_deleted(&channel_id)
                });
            }
        }
        if let Some(pane) = self
            .message_pane
            .iter()
            .chain(self.thread_pane.iter())
            .find(|pane| pane.read(cx).channel_id() == event.channel_id())
        {
            pane.update(cx, |pane, cx| pane.apply_event(event, cx));
            return;
        }
        let current_user_id = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone());
        crate::stores::message_store::apply(event, current_user_id.as_deref(), cx);
    }

    pub(super) fn stash_open_channel(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.message_pane.take() {
            pane.update(cx, |pane, cx| pane.stash(cx));
        }
    }

    pub(super) fn reload_open_channel(&mut self, cx: &mut Context<Self>) {
        for pane in self.message_pane.iter().chain(self.thread_pane.iter()) {
            pane.update(cx, |pane, cx| pane.reload(cx));
        }
    }

    pub(super) fn open_channel(
        &mut self,
        channel_id: String,
        channel_label: SharedString,
        channel_topic: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.friends_open = false;
        if self.selected_channel_id.as_deref() == Some(channel_id.as_str()) {
            return;
        }
        self.stash_open_channel(cx);
        let rest = self.rest.clone();
        let chat_view = cx.weak_entity();
        let client_state = self.state.clone();
        self.selected_channel_id = Some(channel_id.clone());
        self.voice_chat_open = false;
        self.message_pane = Some(cx.new(|cx| {
            MessagePane::new(
                OpenChannel {
                    id: channel_id,
                    label: channel_label,
                    topic: channel_topic,
                },
                self.state
                    .read(cx)
                    .current_user
                    .as_ref()
                    .map(|user| user.id.clone()),
                rest,
                chat_view,
                client_state,
                window,
                cx,
            )
        }));
        self.sync_thread_panel(cx);
        self.mark_open_channel_read(cx);
        self.subscribe_member_list(cx);
        cx.notify();
    }

    pub(crate) fn open_channel_by_id(
        &mut self,
        channel_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(channel) = self.state.read(cx).channels.get(channel_id) else {
            return;
        };
        let route = match &channel.space_id {
            Some(space_id) => AppRoute::SpaceChannel {
                space_id: space_id.clone(),
                channel_id: channel_id.to_owned(),
            },
            None => AppRoute::DirectMessage(channel_id.to_owned()),
        };
        self.navigate(route, window, cx);
    }

    pub(crate) fn open_thread(
        &mut self,
        thread_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.read(cx).channels.contains_key(thread_id) {
            self.open_channel_by_id(thread_id, window, cx);
            return;
        }
        let rest = self.rest.clone();
        let request_thread_id = thread_id.to_owned();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.get_channel(&request_thread_id).await },
        );
        cx.spawn_in(window, async move |chat, cx| {
            let Ok(thread) = request.await else {
                return;
            };
            let _ = chat.update_in(cx, |chat, window, cx| {
                let thread_id = thread.id.clone();
                chat.state
                    .update(cx, |state, _cx| state.upsert_channel(thread));
                chat.open_channel_by_id(&thread_id, window, cx);
            });
        })
        .detach();
    }

    pub(crate) fn open_channel_message(
        &mut self,
        channel_id: &str,
        message_id: Option<String>,
        can_reopen_direct_message: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let channel_type = self
            .state
            .read(cx)
            .channels
            .get(channel_id)
            .map(|channel| channel.channel_type);
        let Some(channel_type) = channel_type else {
            if can_reopen_direct_message {
                self.reopen_direct_message(channel_id.to_owned(), message_id, window, cx);
            }
            return;
        };
        let opens_voice_chat = message_id.is_some() && channel_type == ChannelType::Voice;
        self.jump_to_message(channel_id, message_id, window, cx);
        if opens_voice_chat && self.selected_channel_id.as_deref() == Some(channel_id) {
            self.voice_chat_open = true;
            cx.notify();
        }
    }

    fn reopen_direct_message(
        &mut self,
        channel_id: String,
        message_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.reopen_direct_message(&channel_id).await },
            );
        cx.spawn_in(window, async move |chat, cx| {
            let result = request.await;
            let _ = chat.update_in(cx, |chat, window, cx| match result {
                Ok(channel) => {
                    let channel_id = channel.id.clone();
                    chat.state.update(cx, |state, cx| {
                        state.upsert_channel(channel);
                        cx.notify();
                    });
                    chat.jump_to_message(&channel_id, message_id, window, cx);
                }
                Err(error) => {
                    eprintln!("failed to reopen direct message: {error:#}");
                    crate::components::toast::show_error(
                        mutualzz_i18n::t("chat:message.jumpFailed"),
                        cx,
                    );
                    chat.navigate(AppRoute::DirectMessagesHome, window, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn show_channel(
        &mut self,
        channel_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.read(cx);
        let Some(channel) = state.channels.get(channel_id) else {
            return;
        };
        let channel_label = SharedString::from(state.channel_label(channel));
        let channel_topic = channel
            .topic
            .clone()
            .filter(|topic| !topic.is_empty())
            .map(SharedString::from);
        self.open_channel(
            channel_id.to_owned(),
            channel_label,
            channel_topic,
            window,
            cx,
        );
    }

    pub(super) fn clear_open_channel(&mut self, cx: &mut Context<Self>) {
        self.friends_open = false;
        self.selected_channel_id = None;
        self.stash_open_channel(cx);
        self.close_thread_panel(cx);
    }

    pub(super) fn route_memory_space(&self, cx: &App) -> Option<String> {
        cx.global::<SpaceStore>().most_recent_space_id.clone()
    }

    pub(super) fn resolve_route(&self, route: AppRoute, cx: &App) -> Option<AppRoute> {
        let state = self.state.read(cx);
        let most_recent_space_id = self.route_memory_space(cx);
        let memory = RouteMemory {
            most_recent_space_id: most_recent_space_id.as_deref(),
            most_recent_by_space: &self.most_recent_by_space,
        };
        let space_home = |space_id: String| {
            if !state.spaces.iter().any(|space| space.id == space_id) {
                return None;
            }
            Some(
                match preferred_channel_for_space(state, &memory, &space_id) {
                    Some(channel_id) => AppRoute::SpaceChannel {
                        space_id,
                        channel_id,
                    },
                    None => AppRoute::SpaceHome(space_id),
                },
            )
        };
        match route {
            AppRoute::Feed(tab) => Some(AppRoute::Feed(tab)),
            AppRoute::Explore(tab) => Some(AppRoute::Explore(tab)),
            AppRoute::FeedPost(post_id) => Some(AppRoute::FeedPost(post_id)),
            AppRoute::SpacesList => Some(resolve_mode_route(state, &memory, ModeKey::Spaces)),
            AppRoute::Changelog(_)
            | AppRoute::DirectMessageJump { .. }
            | AppRoute::SpaceChannelJump { .. } => None,
            AppRoute::Friends => Some(AppRoute::Friends),
            AppRoute::DirectMessagesHome => Some(match preferred_direct_message(state, &memory) {
                Some(channel_id) => AppRoute::DirectMessage(channel_id),
                None => AppRoute::DirectMessagesHome,
            }),
            AppRoute::DirectMessage(channel_id) => {
                let is_direct_message = state
                    .channels
                    .get(&channel_id)
                    .is_some_and(|channel| channel.space_id.is_none());
                if is_direct_message {
                    Some(AppRoute::DirectMessage(channel_id))
                } else {
                    Some(AppRoute::DirectMessagesHome)
                }
            }
            AppRoute::SpaceHome(space_id) => space_home(space_id),
            AppRoute::SpaceBrowse(space_id) => state
                .spaces
                .iter()
                .any(|space| space.id == space_id)
                .then_some(AppRoute::SpaceBrowse(space_id)),
            AppRoute::SpaceGuide(space_id) => state
                .spaces
                .iter()
                .any(|space| space.id == space_id)
                .then_some(AppRoute::SpaceGuide(space_id)),
            AppRoute::SpaceChannel {
                space_id,
                channel_id,
            } => {
                let valid = state.channels.get(&channel_id).is_some_and(|channel| {
                    channel.space_id.as_deref() == Some(space_id.as_str())
                        && channel.channel_type != ChannelType::Category
                });
                if valid {
                    Some(AppRoute::SpaceChannel {
                        space_id,
                        channel_id,
                    })
                } else {
                    space_home(space_id)
                }
            }
            AppRoute::SpaceBridge {
                space_id,
                bridge_id,
            } => Some(if state.spaces.iter().any(|space| space.id == space_id) {
                AppRoute::SpaceBridge {
                    space_id,
                    bridge_id,
                }
            } else {
                AppRoute::MeBridges(Some(bridge_id))
            }),
            AppRoute::MeBridges(bridge_id) => Some(AppRoute::MeBridges(bridge_id)),
            AppRoute::Avatar(method) => Some(AppRoute::Avatar(method)),
            AppRoute::UserProfile(username, space_id) => {
                Some(AppRoute::UserProfile(username, space_id))
            }
            AppRoute::ProfileEditor(space_id) => Some(AppRoute::ProfileEditor(space_id)),
            AppRoute::ThemeCreator => Some(AppRoute::ThemeCreator),
            AppRoute::CosmeticCreator => Some(AppRoute::CosmeticCreator),
            AppRoute::Onboarding => Some(AppRoute::Onboarding),
            AppRoute::Status => Some(AppRoute::Status),
            AppRoute::Support => Some(AppRoute::Support),
            AppRoute::SupportTickets => Some(AppRoute::SupportTickets),
            AppRoute::SupportNewTicket => Some(AppRoute::SupportNewTicket),
            AppRoute::SupportTicket(ticket_id) => Some(AppRoute::SupportTicket(ticket_id)),
            AppRoute::Staff(page) => state
                .current_user
                .as_ref()
                .and_then(|user| mutualzz_client::staff::resolve_staff_page(user, page))
                .map(AppRoute::Staff),
        }
    }

    pub(super) fn apply_route(
        &mut self,
        route: &AppRoute,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.avatar_method = match route {
            AppRoute::Avatar(method) => Some(*method),
            _ => None,
        };
        self.selected_bridge_id = match route {
            AppRoute::SpaceBridge { bridge_id, .. } | AppRoute::MeBridges(Some(bridge_id)) => {
                Some(bridge_id.clone())
            }
            _ => None,
        };
        self.me_bridges_index = matches!(route, AppRoute::MeBridges(None));
        let browse_space_id = match route {
            AppRoute::SpaceBrowse(space_id) => Some(space_id.clone()),
            _ => None,
        };
        if browse_space_id != self.browse_space_id {
            self.channels_roles_tab = channels_roles::ChannelsRolesTab::Customize;
            self.inline_profile = None;
        }
        self.browse_space_id = browse_space_id;
        self.guide_rules_modal = None;
        self.guide_space_id = match route {
            AppRoute::SpaceGuide(space_id) => Some(space_id.clone()),
            _ => None,
        };
        let keeps_bridge_pane = self
            .bridge_pane
            .as_ref()
            .zip(self.selected_bridge_id.as_ref())
            .is_some_and(|(pane, bridge_id)| pane.read(cx).bridge_id() == bridge_id);
        if !keeps_bridge_pane {
            self.bridge_pane = self.selected_bridge_id.clone().map(|bridge_id| {
                let rest = self.rest.clone();
                let client_state = self.state.clone();
                let chat_view = cx.weak_entity();
                cx.new(|cx| {
                    crate::components::views::bridge_chat_view::BridgeChatView::new(
                        bridge_id,
                        rest,
                        client_state,
                        chat_view,
                        cx,
                    )
                })
            });
        }
        self.apply_feed_route(route, cx);
        self.apply_explore_route(route, cx);
        self.profile_username = match route {
            AppRoute::UserProfile(username, _space_id) => Some(username.clone()),
            _ => None,
        };
        let profile_space_id = match route {
            AppRoute::UserProfile(_username, space_id) => space_id.clone(),
            _ => None,
        };
        let viewer_matches = self
            .profile_viewer
            .as_ref()
            .zip(self.profile_username.as_ref())
            .is_some_and(|(viewer, username)| &viewer.read(cx).username == username);
        if !viewer_matches {
            self.profile_viewer = self.profile_username.clone().map(|username| {
                let rest = self.rest.clone();
                let gateway_commands = self.gateway_commands.clone();
                let client_state = self.state.clone();
                let space_id = profile_space_id.clone();
                cx.new(|cx| {
                    crate::components::profile::viewer::profile_viewer_state::ProfileViewerState::new(
                        username,
                        rest,
                        gateway_commands,
                        &client_state,
                        cx,
                    )
                    .with_space(space_id)
                })
            });
        } else if let Some(viewer) = self.profile_viewer.clone() {
            viewer.update(cx, |viewer, cx| {
                viewer.set_space(profile_space_id.clone(), cx)
            });
        }
        self.onboarding_active = matches!(route, AppRoute::Onboarding);
        self.apply_staff_route(route, cx);
        self.apply_status_route(route, cx);
        self.apply_support_route(route, cx);
        self.apply_theme_creator_route(route, window, cx);
        self.apply_cosmetic_creator_route(route, window, cx);
        self.profile_preview = std::mem::take(&mut self.profile_preview_requested)
            && matches!(route, AppRoute::UserProfile(..));
        let editor_space_id = match route {
            AppRoute::ProfileEditor(space_id) => Some(space_id.clone()),
            _ => None,
        };
        let wants_editor = editor_space_id.is_some();
        let editor_matches_route = self
            .profile_editor
            .as_ref()
            .zip(editor_space_id.as_ref())
            .is_some_and(|(editor, space_id)| &editor.read(cx).route_space_id == space_id);
        if wants_editor && !editor_matches_route {
            self.profile_editor = None;
        }
        if wants_editor && self.profile_editor.is_none() {
            let route_space_id = editor_space_id.clone().flatten();
            let initial_space_id = route_space_id.clone().or_else(|| {
                self.current_user_id(cx).and_then(|owner_id| {
                    crate::components::profile::editor::utils::profile_editor::preview_space_id(
                        &owner_id, cx,
                    )
                })
            });
            let rest = self.rest.clone();
            let chat = cx.weak_entity();
            let patcher: crate::components::profile::editor::profile_editor_page::MessagesPatcher =
                std::rc::Rc::new(move |patch, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.handle_messages_action(
                            crate::routes::authenticated::route::MessagesAction::Patch(patch),
                            cx,
                        )
                    });
                });
            let cosmetic_chat = cx.weak_entity();
            let on_open_cosmetic_creator: crate::components::cosmetic_creator::cosmetics_field::OpenCosmeticCreator =
                std::rc::Rc::new(move |kind, window, cx| {
                    let _ = cosmetic_chat.update(cx, |chat, cx| {
                        chat.open_cosmetic_creator_from_profile(kind, window, cx)
                    });
                });
            self.profile_editor = Some(cx.new(|cx| {
                crate::components::profile::editor::profile_editor_page::ProfileEditorState::new(
                    rest, cx,
                )
                .with_messages_patcher(patcher)
                .with_cosmetic_creator(on_open_cosmetic_creator)
                .with_space(initial_space_id, route_space_id)
            }));
            let guard_chat = cx.weak_entity();
            let prompt_chat = cx.weak_entity();
            crate::main_process::windows::set_unload_guard(
                Some(crate::main_process::windows::UnloadGuard {
                    is_blocking: std::rc::Rc::new(move |cx: &App| {
                        let Some(chat) = guard_chat.upgrade() else {
                            return false;
                        };
                        let chat = chat.read(cx);
                        let (Some(editor), Some(owner_id)) =
                            (chat.profile_editor.as_ref(), chat.current_user_id(cx))
                        else {
                            return false;
                        };
                        let profile = super::profile_editor::own_profile(&owner_id, cx);
                        editor.read(cx).is_dirty(&profile, cx)
                    }),
                    prompt: std::rc::Rc::new(move |cx: &mut App| {
                        let Some(editor) = prompt_chat
                            .upgrade()
                            .and_then(|chat| chat.read(cx).profile_editor.clone())
                        else {
                            return false;
                        };
                        editor.update(cx, |editor, cx| {
                            editor.confirm = Some(
                                crate::components::profile::editor::profile_editor_page::EditorConfirm::Leave,
                            );
                            cx.notify();
                        });
                        true
                    }),
                }),
                cx,
            );
        } else if !wants_editor && self.profile_editor.take().is_some() {
            crate::main_process::windows::set_unload_guard(None, cx);
        }
        let was_channel_covered = std::mem::replace(&mut self.channel_covered, false);
        let previous_channel_id = self.selected_channel_id.clone();
        match route {
            AppRoute::Feed(_)
            | AppRoute::FeedPost(_)
            | AppRoute::Explore(_)
            | AppRoute::Changelog(_)
            | AppRoute::DirectMessageJump { .. }
            | AppRoute::SpaceChannelJump { .. }
            | AppRoute::Avatar(_)
            | AppRoute::UserProfile(..)
            | AppRoute::ProfileEditor(_)
            | AppRoute::ThemeCreator
            | AppRoute::CosmeticCreator
            | AppRoute::Onboarding
            | AppRoute::Staff(_)
            | AppRoute::Status
            | AppRoute::Support
            | AppRoute::SupportTickets
            | AppRoute::SupportNewTicket
            | AppRoute::SupportTicket(_) => self.channel_covered = true,
            AppRoute::MeBridges(_) => {
                self.set_section(Section::DirectMessages);
                self.clear_open_channel(cx);
            }
            AppRoute::DirectMessagesHome => {
                self.set_section(Section::DirectMessages);
                self.clear_open_channel(cx);
            }
            AppRoute::Friends => {
                self.set_section(Section::DirectMessages);
                self.open_friends(cx);
            }
            AppRoute::DirectMessage(channel_id) => {
                self.set_section(Section::DirectMessages);
                self.most_recent_by_space
                    .insert(DMS_SPACE_KEY.to_owned(), channel_id.clone());
                self.show_channel(channel_id, window, cx);
            }
            AppRoute::SpacesList => {
                self.set_section(Section::SpacesList);
                self.clear_open_channel(cx);
            }
            AppRoute::SpaceHome(space_id)
            | AppRoute::SpaceBrowse(space_id)
            | AppRoute::SpaceGuide(space_id) => {
                self.set_section(Section::Space(space_id.clone()));
                self.clear_open_channel(cx);
            }
            AppRoute::SpaceChannel {
                space_id,
                channel_id,
            } => {
                self.set_section(Section::Space(space_id.clone()));
                cx.update_global::<SpaceStore, _>(|store, _cx| {
                    store.set_most_recent_space(space_id)
                });
                let remembered_channel_id = self
                    .state
                    .read(cx)
                    .channels
                    .get(channel_id)
                    .filter(|channel| channel.is_thread())
                    .and_then(|channel| channel.parent_id.clone())
                    .unwrap_or_else(|| channel_id.clone());
                self.most_recent_by_space
                    .insert(space_id.clone(), remembered_channel_id);
                self.show_channel(channel_id, window, cx);
            }
            AppRoute::SpaceBridge { space_id, .. } => {
                self.set_section(Section::Space(space_id.clone()));
                self.clear_open_channel(cx);
            }
        }
        if was_channel_covered
            && !self.channel_covered
            && self.selected_channel_id == previous_channel_id
        {
            self.mark_open_channel_read(cx);
        }
    }

    pub(super) fn visible_channel_id(&self) -> Option<&str> {
        self.selected_channel_id
            .as_deref()
            .filter(|_channel_id| !self.channel_covered)
    }

    fn redirect_me_bridges(&self, bridge_id: Option<String>, cx: &mut App) -> Option<AppRoute> {
        let state = self.state.read(cx);
        let Some(bridge_id) = bridge_id else {
            let most_recent_space_id = self.route_memory_space(cx);
            let space_id = most_recent_space_id
                .filter(|space_id| state.spaces.iter().any(|space| &space.id == space_id))
                .or_else(|| state.spaces.first().map(|space| space.id.clone()))?;
            return Some(AppRoute::SpaceHome(space_id));
        };
        let space_id = state
            .bridge_chat
            .space_id_for(&bridge_id)
            .map(str::to_owned)
            .or_else(|| {
                crate::stores::bridge_queries::bridges(cx)
                    .iter()
                    .find(|bridge| bridge.id == bridge_id)
                    .map(|bridge| bridge.space_id.clone())
            })?;
        Some(AppRoute::SpaceBridge {
            space_id,
            bridge_id,
        })
    }

    pub(crate) fn navigate(
        &mut self,
        route: AppRoute,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let route = match route {
            AppRoute::MeBridges(bridge_id) => self
                .redirect_me_bridges(bridge_id.clone(), cx)
                .unwrap_or(AppRoute::MeBridges(bridge_id)),
            AppRoute::SpaceChannelJump {
                channel_id,
                message_id,
                ..
            } => {
                self.open_channel_message(&channel_id, Some(message_id), false, window, cx);
                return;
            }
            AppRoute::DirectMessageJump {
                channel_id,
                message_id,
            } => {
                self.open_channel_message(&channel_id, Some(message_id), true, window, cx);
                return;
            }
            AppRoute::Changelog(changelog_id) => {
                self.open_whats_new(Some(changelog_id), cx);
                return;
            }
            route => route,
        };
        if let AppRoute::SpaceHome(space_id) = &route {
            let space_id = space_id.clone();
            cx.update_global::<SpaceStore, _>(|store, _cx| store.set_most_recent_space(&space_id));
        }
        let Some(resolved) = self.resolve_route(route, cx) else {
            return;
        };
        self.apply_route(&resolved, window, cx);
        let path = resolved.to_path();
        cx.update_global::<NavigationStore, _>(|store, _cx| store.record(&path));
        cx.notify();
    }

    pub(crate) fn navigate_to_mode(
        &mut self,
        mode: ModeKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let most_recent_space_id = self.route_memory_space(cx);
        let memory = RouteMemory {
            most_recent_space_id: most_recent_space_id.as_deref(),
            most_recent_by_space: &self.most_recent_by_space,
        };
        let route = resolve_mode_route(self.state.read(cx), &memory, mode);
        self.navigate(route, window, cx);
    }

    pub(crate) fn can_navigate_back(&self, cx: &App) -> bool {
        cx.global::<NavigationStore>().history.can_back()
    }

    pub(crate) fn can_navigate_forward(&self, cx: &App) -> bool {
        cx.global::<NavigationStore>().history.can_forward()
    }

    pub(crate) fn navigate_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let href = cx.update_global::<NavigationStore, _>(|store, _cx| store.back());
        if let Some(route) = href.as_deref().and_then(AppRoute::parse) {
            self.navigate(route, window, cx);
        }
    }

    pub(crate) fn navigate_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let href = cx.update_global::<NavigationStore, _>(|store, _cx| store.forward());
        if let Some(route) = href.as_deref().and_then(AppRoute::parse) {
            self.navigate(route, window, cx);
        }
    }

    pub(crate) fn navigate_to_resume_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last_route = cx.global::<NavigationStore>().history.last_route.clone();
        let most_recent_space_id = self.route_memory_space(cx);
        let memory = RouteMemory {
            most_recent_space_id: most_recent_space_id.as_deref(),
            most_recent_by_space: &self.most_recent_by_space,
        };
        let route = resolve_resume_route(self.state.read(cx), &memory, last_route.as_deref());
        self.navigate(route, window, cx);
    }

    pub(super) fn resume_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resume_pending = false;
        if self.route_resumed {
            return;
        }
        self.route_resumed = true;
        let last_route = cx.global::<NavigationStore>().history.last_route.clone();
        let most_recent_space_id = self.route_memory_space(cx);
        let memory = RouteMemory {
            most_recent_space_id: most_recent_space_id.as_deref(),
            most_recent_by_space: &self.most_recent_by_space,
        };
        let route = resolve_resume_route(self.state.read(cx), &memory, last_route.as_deref());
        self.navigate(route, window, cx);
    }

    pub(super) fn apply_space_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(space_id) = self
            .state
            .update(cx, |state, _cx| state.take_created_space())
            && !self.onboarding_visible()
        {
            self.navigate(AppRoute::SpaceHome(space_id), window, cx);
        }
        let Some((space_id, channel_id)) = self.pending_join.clone() else {
            return;
        };
        let has_space = self
            .state
            .read(cx)
            .spaces
            .iter()
            .any(|space| space.id == space_id);
        if !has_space {
            return;
        }
        self.pending_join = None;
        let route = match channel_id {
            Some(channel_id) => AppRoute::SpaceChannel {
                space_id,
                channel_id,
            },
            None => AppRoute::SpaceHome(space_id),
        };
        self.navigate(route, window, cx);
    }
}
