use super::*;
use mutualzz_i18n::t;

const FORBIDDEN_STATUS: u16 = 403;

impl ChatView {
    pub(crate) fn handle_messages_action(
        &mut self,
        action: MessagesAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            MessagesAction::Patch(patch) => {
                let messages = self.state.update(cx, |state, _cx| {
                    state.message_preferences.apply(&patch);
                    state.message_preferences.clone()
                });
                account_settings_store::set_messages(messages, cx);
                for pane in self.message_pane.iter().chain(self.thread_pane.iter()) {
                    pane.update(cx, |pane, cx| pane.remeasure_messages(cx));
                }
                match serde_json::to_value(&patch) {
                    Ok(body) => self.save_settings(body, cx),
                    Err(error) => eprintln!("failed to encode settings: {error:#}"),
                }
            }
            MessagesAction::ClearRecentEmojis => {
                cx.update_global::<RecentEmojiStore, _>(|store, _cx| store.clear());
                self.toast_host.update(cx, |host, cx| {
                    host.show_success(t("settings:composer.clearRecentEmojisDone"), cx);
                });
            }
        }
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn privacy_values(&self, cx: &App) -> PrivacyValues {
        let state = self.state.read(cx);
        let blocked = state
            .relationships
            .iter()
            .filter(|relationship| {
                relationship.relationship_type == mutualzz_protocol::RELATIONSHIP_BLOCKED
            })
            .filter_map(|relationship| {
                let user_id = state.relationship_other_user_id(relationship)?.to_owned();
                Some(BlockedUser {
                    relationship_id: relationship.id.clone(),
                    user: state.users.get(&user_id).cloned(),
                    user_id,
                })
            })
            .collect();
        PrivacyValues {
            preferences: state.privacy_preferences.clone(),
            send_typing_indicators: state.message_preferences.send_typing_indicators,
            blocked,
            nsfw_enabled: state.nsfw_enabled,
            age_verification_pending: state.age_verification_pending,
            age_verification_checking: state.age_verification_checking,
            nsfw_confirm: self.nsfw_confirm,
        }
    }

    pub(super) fn nsfw_lock_kind(
        &self,
        cx: &App,
    ) -> Option<crate::components::nsfw_locked_notice::NsfwLockedKind> {
        use crate::components::nsfw_locked_notice::NsfwLockedKind;
        let Section::Space(space_id) = &self.selected_section else {
            return None;
        };
        let state = self.state.read(cx);
        if state.space_is_nsfw_locked(space_id) {
            return Some(NsfwLockedKind::Space);
        }
        self.selected_channel_id
            .as_deref()
            .filter(|channel_id| state.channel_is_nsfw_locked(channel_id))
            .map(|_channel_id| NsfwLockedKind::Channel)
    }

    pub(super) fn nsfw_locked_element(
        &self,
        kind: crate::components::nsfw_locked_notice::NsfwLockedKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let settings_chat = cx.weak_entity();
        crate::components::nsfw_locked_notice::nsfw_locked_notice(
            kind,
            Rc::new(move |_window, cx| {
                let _ = settings_chat.update(cx, |chat, cx| {
                    chat.user_settings_initial_address = "privacy/general";
                    chat.user_settings_open = true;
                    cx.notify();
                });
            }),
            cx,
        )
    }

    fn show_settings_error(&self, message: String, cx: &mut Context<Self>) {
        self.toast_host
            .update(cx, |host, cx| host.show_error(message, cx));
    }

    fn set_nsfw_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.set_nsfw_enabled(enabled).await });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                match result {
                    Ok(()) => chat.state.update(cx, |state, cx| {
                        state.nsfw_enabled = enabled;
                        if enabled {
                            state.age_verification_pending = false;
                        }
                        cx.notify();
                    }),
                    Err(error)
                        if enabled
                            && mutualzz_client::rest_status(&error) == Some(FORBIDDEN_STATUS) =>
                    {
                        chat.nsfw_confirm = Some(false);
                    }
                    Err(error) => chat.show_settings_error(
                        mutualzz_client::format_rest_error(
                            &error,
                            &t("settings:privacy.nsfwFailed"),
                        ),
                        cx,
                    ),
                }
                cx.refresh_windows();
                cx.notify();
            });
        })
        .detach();
    }

    fn start_age_verification(&mut self, cx: &mut Context<Self>) {
        self.nsfw_confirm = Some(true);
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.start_age_verification().await });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                match result {
                    Ok(started) => {
                        chat.nsfw_confirm = None;
                        if started.status == "verified" {
                            chat.set_nsfw_enabled(true, cx);
                        } else {
                            if started.status == "pending" {
                                chat.state.update(cx, |state, cx| {
                                    state.age_verification_pending = true;
                                    cx.notify();
                                });
                            }
                            if let Some(url) = started.url {
                                cx.open_url(&url);
                            }
                        }
                    }
                    Err(error) => {
                        chat.nsfw_confirm = Some(false);
                        chat.show_settings_error(
                            mutualzz_client::format_rest_error(
                                &error,
                                &t("settings:privacy.nsfwFailed"),
                            ),
                            cx,
                        );
                    }
                }
                cx.refresh_windows();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn check_age_verification(&mut self, cx: &mut Context<Self>) {
        let already_checking = self.state.update(cx, |state, cx| {
            let already_checking = state.age_verification_checking;
            state.age_verification_checking = true;
            cx.notify();
            already_checking
        });
        if already_checking {
            return;
        }
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.check_age_verification().await });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                let status = match &result {
                    Ok(checked) => checked.status.as_str(),
                    Err(_) => "",
                };
                chat.state.update(cx, |state, cx| {
                    state.age_verification_checking = false;
                    if result.is_ok() && status != "pending" {
                        state.age_verification_pending = false;
                    }
                    cx.notify();
                });
                match (&result, status) {
                    (Ok(_), "verified") => chat.toast_host.update(cx, |host, cx| {
                        host.show_success(t("settings:privacy.nsfwVerified"), cx)
                    }),
                    (Ok(_), "failed") => {
                        chat.show_settings_error(t("settings:privacy.nsfwFailed"), cx)
                    }
                    (Err(error), _) => chat.show_settings_error(
                        mutualzz_client::format_rest_error(
                            error,
                            &t("settings:privacy.nsfwFailed"),
                        ),
                        cx,
                    ),
                    _ => {}
                }
                cx.refresh_windows();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn handle_privacy_action(&mut self, action: PrivacyAction, cx: &mut Context<Self>) {
        match action {
            PrivacyAction::Patch(patch) => {
                let privacy = self.state.update(cx, |state, _cx| {
                    state.privacy_preferences.apply(&patch);
                    state.privacy_preferences.clone()
                });
                account_settings_store::set_privacy(privacy, cx);
                match serde_json::to_value(&patch) {
                    Ok(body) => self.save_settings(body, cx),
                    Err(error) => eprintln!("failed to encode settings: {error:#}"),
                }
            }
            PrivacyAction::PatchMessages(patch) => {
                self.handle_messages_action(MessagesAction::Patch(patch), cx);
            }
            PrivacyAction::SetNsfw(enabled) => self.set_nsfw_enabled(enabled, cx),
            PrivacyAction::CloseNsfwConfirm => self.nsfw_confirm = None,
            PrivacyAction::StartAgeVerification => self.start_age_verification(cx),
            PrivacyAction::CheckAgeVerification => self.check_age_verification(cx),
            PrivacyAction::Unblock(user_id) => {
                let rest = self.rest.clone();
                let request =
                    Tokio::spawn_result(cx, async move { rest.unblock_user(&user_id).await });
                cx.spawn(async move |_chat, _cx| {
                    if let Err(error) = request.await {
                        eprintln!("failed to unblock user: {error:#}");
                    }
                })
                .detach();
            }
        }
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn notifications_values(&self, cx: &App) -> NotificationsValues {
        let store = cx.global::<AppStore>();
        NotificationsValues {
            preferences: self.state.read(cx).notification_preferences,
            desktop_notifications_enabled: store.desktop_notifications_enabled,
            sounds_enabled: store.sounds_enabled,
            sound_toggles: store.sound_toggles.clone(),
            idle_threshold_ms: store.idle_threshold_ms,
        }
    }

    pub(crate) fn handle_notifications_action(
        &mut self,
        action: NotificationsAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            NotificationsAction::Patch(patch) => {
                self.state.update(cx, |state, _cx| {
                    state.notification_preferences.apply(&patch);
                });
                match serde_json::to_value(&patch) {
                    Ok(body) => self.save_settings(body, cx),
                    Err(error) => eprintln!("failed to encode settings: {error:#}"),
                }
            }
            NotificationsAction::SetDesktopNotifications(enabled) => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.desktop_notifications_enabled = enabled;
                    store.save();
                });
            }
            NotificationsAction::SetSoundsEnabled(enabled) => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.sounds_enabled = enabled;
                    store.save();
                });
                if !enabled {
                    sound_store::stop_all(cx);
                }
            }
            NotificationsAction::SetSoundToggle(toggle_id, enabled) => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.set_sound_toggle(toggle_id, enabled);
                });
            }
            NotificationsAction::PreviewSound(toggle_id) => sound_store::preview(toggle_id, cx),
            NotificationsAction::SetIdleThreshold(milliseconds) => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.idle_threshold_ms = milliseconds;
                    store.save();
                });
                self.auto_idle.reevaluate();
                self.check_idle(cx);
            }
            NotificationsAction::ClearActivityHistory(done) => {
                let rest = self.rest.clone();
                let request =
                    Tokio::spawn_result(cx, async move { rest.clear_activity_history().await });
                cx.spawn(async move |chat, cx| {
                    let succeeded = request.await.is_ok();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.toast_host.update(cx, |host, cx| {
                            if succeeded {
                                host.show_success(
                                    t("settings:notifications.clearRecentActivityDone"),
                                    cx,
                                );
                            } else {
                                host.show_error(
                                    t("settings:notifications.clearRecentActivityError"),
                                    cx,
                                );
                            }
                        });
                        done(succeeded, cx);
                    });
                })
                .detach();
            }
        }
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn appearance_values(&self, cx: &App) -> AppearanceValues {
        let state = self.state.read(cx);
        let account_id = state.current_user.as_ref().map(|user| user.id.as_str());
        let is_own = |theme: &mutualzz_protocol::ApiTheme| {
            account_id.is_some()
                && theme.author_id.as_deref() == account_id
                && theme.space_id.is_none()
        };
        AppearanceValues {
            current_theme_id: state.current_theme_id.clone(),
            user_themes: state
                .custom_themes
                .iter()
                .filter(|theme| is_own(theme))
                .map(crate::stores::theme_store::build_custom_theme)
                .collect(),
            removed_theme_ids: state
                .custom_themes
                .iter()
                .filter(|theme| theme.is_removed() && is_own(theme))
                .map(|theme| theme.id.clone())
                .collect(),
            saved_themes: state
                .custom_themes
                .iter()
                .filter(|theme| {
                    let selected_library_theme = state.current_theme_id.as_deref()
                        == Some(theme.id.as_str())
                        && theme.author_id.is_some();
                    !theme.is_removed()
                        && !is_own(theme)
                        && (state.is_theme_saved(&theme.id) || selected_library_theme)
                })
                .map(crate::stores::theme_store::build_custom_theme)
                .collect(),
            icon_themes: state
                .custom_themes
                .iter()
                .filter(|theme| theme.author_id.is_some())
                .map(crate::stores::theme_store::build_custom_theme)
                .collect(),
            prefer_embossed: state.prefer_embossed,
            current_icon: state.current_icon.clone(),
            default_member_list_visible: state.default_member_list_visible,
            dont_show_link_warning: cx.global::<AppStore>().dont_show_link_warning,
            reduced_motion: state.reduced_motion,
            cosmetic_animation: state.cosmetic_animation,
            high_contrast: state.high_contrast,
            ui_density: UiDensityScale::from_setting(
                state.ui_density.as_deref().unwrap_or_default(),
            ),
        }
    }

    pub(super) fn save_settings(&self, patch: serde_json::Value, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.patch_settings(&patch).await });
        cx.spawn(async move |chat, cx| {
            if let Err(error) = request.await {
                eprintln!("failed to save settings: {error:#}");
                let _ = chat.update(cx, |_chat, cx| {
                    crate::components::toast::show_error(t("settings:syncFailed"), cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn handle_appearance_action(
        &mut self,
        action: AppearanceAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            AppearanceAction::SelectTheme(theme_id) => self.set_theme(theme_id, cx),
            AppearanceAction::DeleteTheme(theme_id) => self.delete_user_theme(theme_id, cx),
            AppearanceAction::CreateTheme => self.open_theme_creator(None, false, window, cx),
            AppearanceAction::BrowseThemes => {
                crate::stores::theme_creator_store::update(cx, |state| {
                    state.set_start_page(Some(
                        mutualzz_client::theme_creator::ThemeCreatorPage::Library,
                    ))
                });
                self.open_theme_creator(None, false, window, cx)
            }
            AppearanceAction::SetPreferEmbossed(value) => self.set_prefer_embossed(value, cx),
            AppearanceAction::SelectIcon(icon) => {
                self.state
                    .update(cx, |state, _cx| state.current_icon = icon.clone());
                let custom_themes = self.state.read(cx).custom_themes.clone();
                logo::set_current_icon(icon.clone(), &custom_themes, cx);
                self.save_settings(serde_json::json!({ "currentIcon": icon }), cx);
            }
            AppearanceAction::SetDefaultMemberListVisible(value) => {
                self.state
                    .update(cx, |state, _cx| state.default_member_list_visible = value);
                cx.update_global::<AppStore, _>(|store, _cx| store.set_member_list_visible(value));
                self.save_settings(serde_json::json!({ "defaultMemberListVisible": value }), cx);
                self.subscribe_member_list(cx);
            }
            AppearanceAction::ResetChannelListWidth => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.reset_list_width(ListColumn::Spaces)
                });
            }
            AppearanceAction::ResetDmChannelListWidth => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.reset_list_width(ListColumn::DirectMessages)
                });
            }
            AppearanceAction::ResetFeedSidebarWidth => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.reset_list_width(ListColumn::Feed)
                });
            }
            AppearanceAction::ResetCollapsedCategories => {
                cx.update_global::<ChannelStore, _>(|store, _cx| {
                    store.reset_collapsed_categories();
                });
            }
            AppearanceAction::ResetSpaceOrder => {
                let mut space_ids: Vec<String> = self
                    .state
                    .read(cx)
                    .spaces
                    .iter()
                    .map(|space| space.id.clone())
                    .collect();
                space_ids.sort();
                self.state
                    .update(cx, |state, _cx| state.space_positions = space_ids.clone());
                self.save_settings(serde_json::json!({ "spacePositions": space_ids }), cx);
            }
            AppearanceAction::SetDontShowLinkWarning(value) => {
                cx.update_global::<AppStore, _>(|store, _cx| {
                    store.set_dont_show_link_warning(value);
                });
            }
            AppearanceAction::SetReducedMotion(value) => {
                self.state
                    .update(cx, |state, _cx| state.reduced_motion = value);
                mutualzz_ui::set_reduced_motion(value);
                self.save_settings(serde_json::json!({ "reducedMotion": value }), cx);
            }
            AppearanceAction::SetCosmeticAnimation(mode) => {
                self.state
                    .update(cx, |state, _cx| state.cosmetic_animation = mode);
                crate::components::cosmetics::cosmetic_motion::set_cosmetic_animation(mode);
                self.save_settings(serde_json::json!({ "cosmeticAnimation": mode.value() }), cx);
            }
            AppearanceAction::SetUiDensity(density) => {
                let value = density.setting_value().to_owned();
                self.state
                    .update(cx, |state, _cx| state.ui_density = Some(value.clone()));
                apply_ui_density(density);
                for pane in self.message_pane.iter().chain(self.thread_pane.iter()) {
                    pane.update(cx, |pane, cx| pane.remeasure_messages(cx));
                }
                self.save_settings(serde_json::json!({ "uiDensity": value }), cx);
            }
            AppearanceAction::SetHighContrast(value) => {
                self.state
                    .update(cx, |state, _cx| state.high_contrast = value);
                mutualzz_ui::set_high_contrast(value);
                self.save_settings(serde_json::json!({ "highContrast": value }), cx);
            }
        }
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn set_prefer_embossed(&mut self, prefer_embossed: bool, cx: &mut Context<Self>) {
        self.state.update(cx, |state, _cx| {
            state.prefer_embossed = prefer_embossed;
        });
        paper::set_prefer_embossed(prefer_embossed);
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_prefer_embossed(prefer_embossed).await
        });
        cx.spawn(async move |_chat, _cx| {
            if let Err(error) = request.await {
                eprintln!("failed to save prefer embossed: {error:#}");
            }
        })
        .detach();
        cx.refresh_windows();
        cx.notify();
    }

    fn delete_user_theme(&mut self, theme_id: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request_id = theme_id.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.delete_user_theme(&request_id).await });
        cx.spawn(async move |chat, cx| {
            if request.await.is_err() {
                return;
            }
            let _ = chat.update(cx, |chat, cx| {
                let deleting_current =
                    chat.state.read(cx).current_theme_id.as_deref() == Some(theme_id.as_str());
                chat.state.update(cx, |state, cx| {
                    state.remove_custom_theme(&theme_id);
                    cx.notify();
                });
                if deleting_current {
                    let fallback = if cx.window_appearance() == gpui::WindowAppearance::Dark
                        || cx.window_appearance() == gpui::WindowAppearance::VibrantDark
                    {
                        "baseDark"
                    } else {
                        "baseLight"
                    };
                    chat.set_theme(Some(fallback.to_owned()), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn set_theme(&mut self, theme_id: Option<String>, cx: &mut Context<Self>) {
        self.state.update(cx, |state, _cx| {
            state.set_current_theme_id(theme_id.clone());
        });
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_current_theme(theme_id.as_deref()).await
        });
        cx.spawn(async move |_chat, _cx| {
            if let Err(error) = request.await {
                eprintln!("failed to save the theme: {error:#}");
            }
        })
        .detach();
        cx.notify();
    }
}

impl ChatView {
    pub(crate) fn handle_connections_connected(&mut self, cx: &mut Context<Self>) {
        crate::stores::query_client::invalidate(
            crate::components::user_settings::pages::app::app_connections_settings::USER_CONNECTIONS_QUERY_KEY,
            cx,
        );
        self.toast_host.update(cx, |host, cx| {
            host.show_success(t("settings:connections.accountConnectedToast"), cx)
        });
    }

    pub(crate) fn handle_discord_linked(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.me().await });
        cx.spawn(async move |chat, cx| {
            let Ok(user) = request.await else {
                return;
            };
            let _ = chat.update(cx, |chat, cx| {
                let user_id = user.id.clone();
                chat.state.update(cx, |state, cx| {
                    state.set_current_user(user);
                    cx.notify();
                });
                crate::stores::profile_store::resolve(&user_id, &chat.rest, cx);
                if !chat.user_settings_open {
                    chat.user_settings_initial_address = "connections";
                    chat.user_settings_open = true;
                }
                chat.toast_host.update(cx, |host, cx| {
                    host.show_success(t("settings:discord.linkedToast"), cx)
                });
                cx.notify();
            });
        })
        .detach();
    }
}

impl ChatView {
    pub(crate) fn update_space_member_profile(
        &mut self,
        space_id: String,
        mut fields: serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let nonce = mutualzz_client::generate_snowflake();
        let receiver = crate::stores::gateway_requests::register(&nonce, cx);
        if let Some(object) = fields.as_object_mut() {
            object.insert("spaceId".to_owned(), serde_json::Value::String(space_id));
        }
        let _ = self.gateway_commands.send(GatewayCommand::Request {
            opcode: mutualzz_protocol::Opcode::SpaceMemberProfileUpdate,
            nonce: nonce.clone(),
            fields,
        });
        let client_state = self.state.clone();
        cx.spawn(async move |_chat, cx| {
            let ack = crate::stores::gateway_requests::await_ack(
                nonce,
                receiver,
                crate::stores::gateway_requests::REQUEST_TIMEOUT,
                cx,
            )
            .await?;
            let member = ack
                .get("member")
                .filter(|member| !member.is_null())
                .and_then(|member| {
                    serde_json::from_value::<mutualzz_protocol::SpaceMember>(member.clone()).ok()
                });
            if let Some(member) = member {
                cx.update(|cx| {
                    client_state.update(cx, |state, cx| {
                        state.update_space_member(member);
                        cx.notify();
                    });
                });
            }
            Ok(())
        })
    }
}

impl ChatView {
    pub(crate) fn handle_discord_import_return(
        &mut self,
        guild_id: String,
        cx: &mut Context<Self>,
    ) {
        crate::components::user_settings::pages::user::discord_import_settings::set_pending_guild(
            guild_id, cx,
        );
        if let Some((view, _subscription)) = &self.onboarding_view {
            view.update(cx, |view, cx| view.show_import(cx));
            cx.notify();
            return;
        }
        if !self.user_settings_open {
            self.user_settings_initial_address = "connections/discord-import";
            self.user_settings_open = true;
        }
        cx.notify();
    }

    pub(crate) fn run_discord_import(
        &mut self,
        fields: serde_json::Value,
        on_progress: crate::stores::gateway_requests::ProgressListener,
        cx: &mut Context<Self>,
    ) -> Task<Result<serde_json::Value, String>> {
        let nonce = mutualzz_client::generate_snowflake();
        let receiver = crate::stores::gateway_requests::register(&nonce, cx);
        crate::stores::gateway_requests::listen_progress(&nonce, on_progress, cx);
        let _ = self.gateway_commands.send(GatewayCommand::Request {
            opcode: mutualzz_protocol::Opcode::DiscordImportExecute,
            nonce: nonce.clone(),
            fields,
        });
        cx.spawn(async move |_chat, cx| {
            let result = crate::stores::gateway_requests::await_ack(
                nonce.clone(),
                receiver,
                DISCORD_IMPORT_TIMEOUT,
                cx,
            )
            .await;
            cx.update(|cx| crate::stores::gateway_requests::stop_listening(&nonce, cx));
            result
        })
    }

    pub(crate) fn open_imported_space(
        &mut self,
        space_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.user_settings_open = false;
        self.navigate(AppRoute::SpaceHome(space_id), window, cx);
    }
}

const DISCORD_IMPORT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5 * 60);
