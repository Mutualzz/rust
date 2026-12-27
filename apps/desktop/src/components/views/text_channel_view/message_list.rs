use super::*;
use crate::components::channel::channel_icon::{ChannelCustomIcon, channel_custom_icon_element};
use crate::components::channel::channel_name::{ChannelNameInTextLook, channel_name_in_text};
use crate::stores::announcer_store;
use mutualzz_i18n::{t, t_args};

fn announce_after(task: Task<bool>, text: String, cx: &mut Context<MessagePane>) {
    cx.spawn(async move |_pane, cx| {
        if task.await {
            cx.update(|cx| announcer_store::announce(text, cx));
        }
    })
    .detach();
}

impl MessagePane {
    pub fn remeasure_messages(&mut self, cx: &mut Context<Self>) {
        self.list_state.remeasure();
        cx.notify();
    }

    fn load_older_if_near_top(&mut self, cx: &mut Context<Self>) {
        self._fill_task = cx.spawn(async move |pane, cx| {
            cx.background_executor().timer(FILL_DELAY).await;
            let _ = pane.update(cx, |pane, cx| {
                let is_laid_out = pane.list_state.viewport_bounds().size.height > px(0.0);
                let scroll_top = -pane.list_state.scroll_px_offset_for_scrollbar().y;
                if is_laid_out && scroll_top < px(LOAD_OLDER_DISTANCE) {
                    pane.load_older(cx);
                }
            });
        });
    }

    pub(super) fn sync_blocked_users(&mut self, cx: &mut Context<Self>) {
        let blocked_user_ids = self.client_state.read(cx).blocked_user_ids();
        if blocked_user_ids != self.blocked_user_ids {
            self.blocked_user_ids = blocked_user_ids;
            self.list_state.remeasure();
            self.load_older_if_near_top(cx);
        }
    }

    pub(super) fn toggle_blocked(&mut self, first_message_id: &str, cx: &mut Context<Self>) {
        let Some(run) = self
            .messages
            .toggle_blocked(first_message_id, &self.blocked_user_ids)
        else {
            return;
        };
        self.list_state.pause_following_tail();
        self.list_state.remeasure_items(run.range());
        self.load_older_if_near_top(cx);
        cx.notify();
    }

    pub fn jump_to_message(&mut self, message_id: String, cx: &mut Context<Self>) {
        self.messages.expand_blocked(&message_id);
        self.pending_jump = Some(PendingJump {
            message_id,
            pages_loaded: 0,
        });
        self.continue_jump(cx);
    }

    pub(super) fn continue_jump(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.load_state, LoadState::Loaded) || self.is_loading_older {
            return;
        }
        let Some(pending) = &mut self.pending_jump else {
            return;
        };
        if let Some(index) = self.messages.message_index(&pending.message_id) {
            let message_id = pending.message_id.clone();
            self.pending_jump = None;
            self.list_state.scroll_to_reveal_item(index);
            self.highlight = Some((message_id, Instant::now()));
            cx.notify();
            return;
        }
        if pending.pages_loaded >= JUMP_MAX_HISTORY_PAGES || !self.messages.has_more_history() {
            self.fail_jump(cx);
            return;
        }
        pending.pages_loaded += 1;
        self.load_older(cx);
    }

    fn fail_jump(&mut self, cx: &mut Context<Self>) {
        if self.pending_jump.take().is_some() {
            crate::components::toast::show_error(t("chat:message.jumpFailed"), cx);
        }
    }

    pub(super) fn highlight_color(
        &mut self,
        message_id: &str,
        window: &mut Window,
        cx: &App,
    ) -> Option<Hsla> {
        let (highlighted_id, started_at) = self.highlight.as_ref()?;
        if highlighted_id != message_id {
            return None;
        }
        let progress = started_at.elapsed().as_secs_f32() / JUMP_HIGHLIGHT_DURATION.as_secs_f32();
        if progress >= 1.0 {
            self.highlight = None;
            return None;
        }
        window.request_animation_frame();
        let remaining = 1.0 - ease_out(progress);
        Some(with_alpha(
            cx.theme().colors.info,
            (JUMP_HIGHLIGHT_ALPHA as f32 * remaining).round() as u8,
        ))
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.messages = ChannelMessages::new(self.channel_id.clone());
        self.list_state.reset(0);
        self.load_state = LoadState::Loading;
        self.is_loading_older = false;
        self.emoji_picker = None;
        self.revealed_spoilers.clear();
        self.editing_message_id = None;
        self.replying_to_id = None;
        self._older_task = Task::ready(());
        self.start_loading(cx);
        cx.notify();
    }

    pub(super) fn can_read_history(&self, cx: &App) -> bool {
        let state = self.client_state.read(cx);
        let Some(channel) = state.channels.get(&self.channel_id) else {
            return true;
        };
        if channel.space_id.is_none() {
            return true;
        }
        state.has_channel_permission(
            &self.channel_id,
            mutualzz_client::permissions::PERMISSION_READ_MESSAGE_HISTORY,
        )
    }

    pub(super) fn is_nsfw_locked(&self, cx: &App) -> bool {
        self.client_state
            .read(cx)
            .channel_is_nsfw_locked(&self.channel_id)
    }

    pub(super) fn start_loading(&mut self, cx: &mut Context<Self>) {
        if self.is_nsfw_locked(cx) {
            self.waiting_for_nsfw = true;
            return;
        }
        if !self.can_read_history(cx) {
            self.messages.load_history(Vec::new());
            self.list_state.reset(self.messages.messages().len());
            self.load_state = LoadState::Loaded;
            cx.notify();
            return;
        }
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let fetch =
            Tokio::spawn_result(
                cx,
                async move { rest.channel_messages(&channel_id, None).await },
            );

        self._load_task = cx.spawn(async move |pane, cx| {
            let result = fetch.await;
            let _ = pane.update(cx, |pane, cx| {
                match result {
                    Ok(history) => {
                        pane.messages.load_history(history);
                        pane.list_state.reset(pane.messages.messages().len());
                        pane.list_state.scroll_to_end();
                        pane.load_state = LoadState::Loaded;
                        pane.load_older_if_near_top(cx);
                    }
                    Err(error) => pane.load_state = LoadState::Failed(format!("{error:#}").into()),
                }
                pane.continue_jump(cx);
                cx.notify();
            });
        });
    }

    pub(super) fn start_refreshing(&mut self, cx: &mut Context<Self>) {
        if !self.can_read_history(cx) || self.is_nsfw_locked(cx) {
            return;
        }
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let fetch_started = generate_snowflake();
        let fetch =
            Tokio::spawn_result(
                cx,
                async move { rest.channel_messages(&channel_id, None).await },
            );
        self._load_task = cx.spawn(async move |pane, cx| {
            let Ok(latest) = fetch.await else {
                return;
            };
            let _ = pane.update(cx, |pane, cx| {
                let anchor = pane.scroll_anchor();
                pane.messages.merge_latest(latest, &fetch_started);
                pane.list_state.reset(pane.messages.messages().len());
                pane.restore_scroll(anchor.as_ref());
                pane.load_older_if_near_top(cx);
                pane.continue_jump(cx);
                cx.notify();
            });
        });
    }

    pub(super) fn load_older(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.load_state, LoadState::Loaded)
            || self.is_loading_older
            || !self.messages.has_more_history()
        {
            return;
        }
        let Some(before_message_id) = self.messages.oldest_message_id().map(str::to_owned) else {
            return;
        };

        self.is_loading_older = true;
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let fetch = Tokio::spawn_result(cx, async move {
            rest.channel_messages(&channel_id, Some(&before_message_id))
                .await
        });

        self._older_task = cx.spawn(async move |pane, cx| {
            let result = fetch.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.is_loading_older = false;
                match result {
                    Ok(older) => {
                        let inserted_count = pane.messages.prepend_history(older);
                        pane.list_state.splice(0..0, inserted_count);
                        pane.load_older_if_near_top(cx);
                    }
                    Err(error) => {
                        eprintln!("failed to load older messages: {error:#}");
                        pane.fail_jump(cx);
                    }
                }
                pane.continue_jump(cx);
                cx.notify();
            });
        });
    }
}

pub(super) fn space_end_message(
    channel_name: &str,
    can_read_history: bool,
    is_thread: bool,
    is_forum_post: bool,
    custom_icon: Option<ChannelCustomIcon>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let secondary = cx.theme().typography.colors.secondary;
    let primary = cx.theme().typography.colors.primary;
    let welcome = if is_thread {
        div()
            .typography(TypographyLevel::H1)
            .font_weight(gpui::FontWeight::BOLD)
            .child(channel_name.to_owned())
            .into_any_element()
    } else {
        channel_name_in_text(
            "space-end-welcome",
            |name| t_args("chat:empty.channel.welcome", &[("channel", &name)]),
            channel_name,
            ChannelNameInTextLook {
                level: Some(TypographyLevel::H1),
                text_color: primary,
                bold: true,
            },
            window,
            cx,
        )
    };
    let start = if can_read_history && is_thread {
        div()
            .text_color(secondary)
            .child(if is_forum_post {
                t("chat:forum.topic.start")
            } else {
                t("chat:empty.thread.start")
            })
            .into_any_element()
    } else if can_read_history {
        channel_name_in_text(
            "space-end-start",
            |name| t_args("chat:empty.channel.start", &[("channel", &name)]),
            channel_name,
            ChannelNameInTextLook {
                level: None,
                text_color: secondary,
                bold: false,
            },
            window,
            cx,
        )
    } else {
        div()
            .text_color(secondary)
            .child(t("chat:empty.channel.noHistory").to_owned())
            .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .mt(theme_spacing(4.0))
        .mx(theme_spacing(4.0))
        .child(
            paper(
                PaperProps {
                    elevation: WELCOME_ICON_ELEVATION,
                    ..paper::default_props()
                },
                cx,
            )
            .shadow_none()
            .size(px(WELCOME_ICON_BOX))
            .p(theme_spacing(3.0))
            .rounded_full()
            .items_center()
            .justify_center()
            .child(match &custom_icon {
                Some(icon) => channel_custom_icon_element(icon, WELCOME_CUSTOM_ICON_SIZE),
                None => if is_forum_post {
                    Icon::new(IconName::ChatTeardropText).weight(Weight::Fill)
                } else if is_thread {
                    Icon::new(IconName::ChatsCircle).weight(Weight::Fill)
                } else {
                    Icon::new(IconName::Hash)
                }
                .size(px(WELCOME_ICON_SIZE))
                .into_any_element(),
            }),
        )
        .child(div().my(theme_spacing(2.0)).child(welcome))
        .child(start)
}

pub(super) fn dm_end_message(data: &DmViewData, cx: &App) -> impl IntoElement {
    let secondary = cx.theme().typography.colors.secondary;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .mt(theme_spacing(4.0))
        .mx(theme_spacing(4.0))
        .child(dm_avatar(
            data,
            if data.is_group {
                DM_END_GROUP_AVATAR_SIZE
            } else {
                DM_END_AVATAR_SIZE
            },
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::H1)
                .font_weight(gpui::FontWeight::BOLD)
                .my(theme_spacing(2.0))
                .child(if data.is_group {
                    data.conversation.clone()
                } else {
                    t_args(
                        "chat:empty.dm.firstMessage",
                        &[(
                            "name",
                            &(data
                                .recipient
                                .as_ref()
                                .map(|user| user.display_name())
                                .unwrap_or_default()),
                        )],
                    )
                }),
        )
        .child(div().text_color(secondary).child(t_args(
            "chat:empty.dm.beginning",
            &[("conversation", &data.conversation)],
        )))
}

pub(crate) fn message_date_separator(label: String, cx: &App) -> impl IntoElement {
    divider_with_text(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        DividerText {
            text: label.into(),
            color: DividerColor::Typography(TypographyColor::Accent),
            padding: DATE_SEPARATOR_TEXT_PADDING,
            level: TypographyLevel::BodySm,
            font_weight: gpui::FontWeight::NORMAL,
        },
        cx,
    )
    .flex_none()
    .w_full()
    .my(theme_spacing(2.0))
    .px(theme_spacing(4.0))
    .opacity(DATE_SEPARATOR_OPACITY)
}

pub(super) fn local_timestamp(created_at: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(created_at)
        .ok()
        .map(|timestamp| timestamp.with_timezone(&Local))
}

pub(super) fn ease_out(progress: f32) -> f32 {
    let bezier = |control_one: f32, control_two: f32, parameter: f32| {
        let inverse = 1.0 - parameter;
        3.0 * inverse * inverse * parameter * control_one
            + 3.0 * inverse * parameter * parameter * control_two
            + parameter * parameter * parameter
    };
    let mut parameter = progress;
    for _ in 0..8 {
        let estimate = bezier(EASE_OUT_X1, EASE_OUT_X2, parameter) - progress;
        let inverse = 1.0 - parameter;
        let slope = 3.0 * inverse * inverse * EASE_OUT_X1
            + 6.0 * inverse * parameter * (EASE_OUT_X2 - EASE_OUT_X1)
            + 3.0 * parameter * parameter * (1.0 - EASE_OUT_X2);
        if slope.abs() < 1e-6 {
            break;
        }
        parameter = (parameter - estimate / slope).clamp(0.0, 1.0);
    }
    bezier(EASE_OUT_Y1, EASE_OUT_Y2, parameter)
}

pub(super) fn is_same_local_day(previous: &str, current: &str) -> bool {
    match (local_timestamp(previous), local_timestamp(current)) {
        (Some(previous), Some(current)) => previous.date_naive() == current.date_naive(),
        _ => false,
    }
}

pub(crate) fn date_separator_label(created_at: &str, today: NaiveDate) -> Option<String> {
    let date = local_timestamp(created_at)?.date_naive();
    if date == today {
        return Some(t("chat:dateSeparator.today").to_owned());
    }
    if today.pred_opt() == Some(date) {
        return Some(t("chat:dateSeparator.yesterday").to_owned());
    }
    Some(mutualzz_client::date_format::format_naive_date(
        "MMMM D, YYYY",
        date,
    ))
}

const KEYBOARD_MENU_OFFSET_X: f32 = 48.0;

impl MessagePane {
    fn keyboard_message_indices(&self) -> Vec<usize> {
        self.messages
            .messages()
            .iter()
            .enumerate()
            .filter(|(index, message)| {
                matches!(
                    message.message_type,
                    MESSAGE_TYPE_DEFAULT | MESSAGE_TYPE_REPLY
                ) && !self
                    .messages
                    .blocked_run(*index, &self.blocked_user_ids)
                    .is_some_and(|run| run.hides(*index))
            })
            .map(|(index, _message)| index)
            .collect()
    }

    pub(super) fn focus_message_with_mouse(
        &mut self,
        message_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing_message_id.is_some() {
            return;
        }
        self.focused_message_id = Some(message_id);
        self.focus_visible = false;
        window.focus(&self.message_list_focus, cx);
        cx.notify();
    }

    fn focus_message_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(message) = self.messages.messages().get(index) else {
            return;
        };
        self.focused_message_id = Some(message.id.clone());
        self.focus_visible = true;
        self.list_state.scroll_to_reveal_item(index);
        cx.notify();
    }

    fn run_message_action(
        &mut self,
        event: &gpui::KeyDownEvent,
        message_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.editing_message_id.as_deref() == Some(message_id) {
            return false;
        }
        let Some(message) = self
            .messages
            .messages()
            .iter()
            .find(|message| message.id == message_id)
            .cloned()
        else {
            return false;
        };
        let keystroke = &event.keystroke;
        let is_own = self.current_user_id.is_some()
            && self.current_user_id.as_deref() == message.author_id.as_deref();
        let is_sent = self.messages.queued_status(&message.id).is_none();
        if keystroke.key == "menu" || (keystroke.modifiers.shift && keystroke.key == "f10") {
            let Some(bounds) = self.focused_message_bounds.get() else {
                return false;
            };
            let position = gpui::point(
                bounds.left() + px(KEYBOARD_MENU_OFFSET_X),
                bounds.top() + bounds.size.height / 2.0,
            );
            self.show_message_context_menu(
                MessageMenuTarget {
                    id: message.id.clone(),
                    content: message.content.clone().unwrap_or_default(),
                    is_own,
                    quick_reactions: Vec::new(),
                    can_delete: false,
                    can_pin: false,
                    pinned: message.pinned,
                    is_pinned_notice: message.message_type
                        == mutualzz_protocol::MESSAGE_TYPE_CHANNEL_PINNED
                        || mutualzz_client::system_channel::is_member_join_message(&message),
                    link: None,
                    thread_action: None,
                },
                position,
                window,
                cx,
            );
            return true;
        }
        if keystroke.key_char.as_deref() == Some("+")
            || keystroke.key == "+"
            || event.code == Some("NumpadAdd")
        {
            if !(is_sent && self.channel_allows(PERMISSION_ADD_REACTIONS, cx)) {
                return false;
            }
            let bounds = self.focused_message_bounds.get();
            self.toggle_emoji_picker(message.id.clone(), bounds, window, cx);
            return true;
        }
        let action_key = match event.code {
            Some("KeyR") => "r",
            Some("KeyE") => "e",
            Some("KeyB") => "b",
            Some("KeyP") => "p",
            Some(_) => "",
            None => keystroke.key.as_str(),
        };
        match action_key {
            "r" => {
                self.begin_reply(message.id.clone(), cx);
                let author_name = message
                    .author
                    .as_ref()
                    .map(|author| author.display_name().to_owned())
                    .unwrap_or_default();
                announcer_store::announce(
                    t_args("chat:announce.replyingTo", &[("name", &author_name)]),
                    cx,
                );
                true
            }
            "e" => {
                if !is_own {
                    return false;
                }
                self.begin_edit(
                    message.id.clone(),
                    message.content.clone().unwrap_or_default(),
                    window,
                    cx,
                );
                true
            }
            "b" => {
                if let Some(chat) = self.chat_view.upgrade() {
                    let client_state = chat.read(cx).client_state().clone();
                    let was_bookmarked = client_state.read(cx).inbox.bookmarks.has(&message.id);
                    let toggled =
                        crate::stores::inbox_store::toggle_bookmark(&client_state, &message.id, cx);
                    let key = if was_bookmarked {
                        "chat:announce.bookmarkRemoved"
                    } else {
                        "chat:announce.bookmarked"
                    };
                    announce_after(toggled, t(key), cx);
                }
                true
            }
            "p" => {
                if !self.channel_allows(PERMISSION_PIN_MESSAGES, cx) {
                    return false;
                }
                let pinned = !message.pinned;
                let toggled = self.toggle_pinned(message.id.clone(), pinned, cx);
                let key = if pinned {
                    "chat:announce.pinned"
                } else {
                    "chat:announce.unpinned"
                };
                announce_after(toggled, t(key), cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn handle_list_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.alt || modifiers.control || modifiers.platform {
            return;
        }
        let indices = self.keyboard_message_indices();
        if indices.is_empty() {
            return;
        }
        let current = self.focused_message_id.as_ref().and_then(|focused_id| {
            indices
                .iter()
                .position(|index| &self.messages.messages()[*index].id == focused_id)
        });
        if let (Some(position), Some(focused_id)) = (current, self.focused_message_id.clone()) {
            if modifiers.shift && event.keystroke.key == "delete" {
                let message = &self.messages.messages()[indices[position]];
                let is_own = self.current_user_id.is_some()
                    && self.current_user_id.as_deref() == message.author_id.as_deref();
                let can_delete = (is_own
                    && mutualzz_client::system_channel::author_can_delete(message))
                    || self.channel_permissions(cx).is_some_and(|permissions| {
                        has_permission(permissions, PERMISSION_MANAGE_MESSAGES)
                    });
                if !can_delete {
                    return;
                }
                cx.stop_propagation();
                let next = position
                    .checked_sub(1)
                    .or_else(|| (position + 1 < indices.len()).then_some(position + 1));
                if let Some(next) = next {
                    self.focus_message_at(indices[next], cx);
                }
                let deleted = self.delete_message(focused_id, cx);
                announce_after(deleted, t("chat:announce.deleted"), cx);
                return;
            }
            if self.run_message_action(event, &focused_id, window, cx) {
                cx.stop_propagation();
                return;
            }
        }
        let newest = indices.len() - 1;
        let next = match event.keystroke.key.as_str() {
            "up" => current.map_or(newest, |position| position.saturating_sub(1)),
            "down" => current.map_or(newest, |position| (position + 1).min(newest)),
            "home" => 0,
            "end" => newest,
            _ => return,
        };
        cx.stop_propagation();
        self.focus_message_at(indices[next], cx);
    }
}
