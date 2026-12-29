use mutualzz_i18n::{t, t_args};
use mutualzz_ui::FocusOnMouseDown;
use std::path::PathBuf;

use mutualzz_client::chat_attachments::{combine_chat_files, is_accepted_chat_file_type};
use mutualzz_client::permissions::{
    PERMISSION_ATTACH_FILES, PERMISSION_SEND_MESSAGES, PERMISSION_VIEW_CHANNEL,
};

use crate::stores::query_client;
use mutualzz_client::posts::{format_bytes, post_file_mime};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::upload_quota::{
    UPLOAD_QUOTA_QUERY, UPLOAD_QUOTA_STALE_TIME, UploadQuota, UploadQuotaLine, upload_quota_key,
};

use super::*;
use crate::components::channel::channel_name::channel_name_plain;
use crate::components::context_item::ContextItem;
use crate::components::context_menu::ContextMenuEntry;
use mutualzz_client::reminders::{
    MESSAGE_SCHEDULE_PRESETS, resolve_message_schedule_preset, schedule_preset_label,
};

const TIMEOUT_DATE_FORMAT: &str = "MMM D, YYYY h:mm A";
const SMALL_ICON_SIZE: f32 = 16.0;
const UPLOAD_PREVIEW_SIZE: f32 = 64.0;
const MAX_STICKERS: usize = 3;
const TRAY_STICKER_SIZE: f32 = 80.0;
const TRAY_STICKER_REMOVE_OFFSET: f32 = -4.0;
const UPLOAD_PREVIEW_RADIUS: f32 = 8.0;
const UPLOAD_CARD_MIN_WIDTH: f32 = 120.0;
const UPLOAD_CARD_MAX_WIDTH: f32 = 160.0;
const UPLOAD_FILE_ICON_SIZE: f32 = 16.0;
const UPLOAD_ACTION_SIZE: f32 = 16.0;
const UPLOAD_ACTION_ICON_SIZE: f32 = 8.0;
const UPLOAD_REMOVE_RIGHT: f32 = -2.0;

#[derive(Clone)]
pub(super) struct PendingFile {
    path: PathBuf,
    name: String,
    size: u64,
    is_image: bool,
    is_video: bool,
    spoiler: bool,
}

const DRAFT_SAVE_DELAY: std::time::Duration = std::time::Duration::from_millis(300);
const UPLOAD_PROGRESS_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

fn pending_attachment(file: &PendingFile) -> PendingAttachment {
    let content_type = post_file_mime(&file.path).unwrap_or_default();
    let preview_path = file.is_image.then(|| file.path.clone());
    let preview_size = preview_path
        .as_ref()
        .and_then(|path| crate::utils::local_image::file_dimensions(path));
    PendingAttachment {
        name: file.name.clone(),
        size: file.size,
        content_type,
        preview_path,
        preview_size,
    }
}

impl MessagePane {
    fn draft_snapshot(&self, cx: &App) -> crate::stores::draft_store::MessageDraft {
        crate::stores::draft_store::MessageDraft {
            content: self.composer_input.read(cx).text().to_owned(),
            sticker_ids: self
                .pending_stickers
                .iter()
                .map(|sticker| sticker.id.clone())
                .collect(),
            attachments: self
                .pending_files
                .iter()
                .map(|file| crate::stores::draft_store::DraftAttachment {
                    path: file.path.clone(),
                    name: file.name.clone(),
                    spoiler: file.spoiler,
                })
                .collect(),
        }
    }

    pub(super) fn save_draft(&mut self, cx: &mut App) {
        if !self.draft_loaded {
            return;
        }
        let Some(account_id) = self.current_user_id.clone() else {
            return;
        };
        let snapshot = self.draft_snapshot(cx);
        if self.last_saved_draft.as_ref() == Some(&snapshot) {
            return;
        }
        self.last_saved_draft = Some(snapshot.clone());
        let channel_id = self.channel_id.clone();
        cx.update_global::<crate::stores::draft_store::DraftStore, _>(|store, _cx| {
            store.save_message_draft(&account_id, &channel_id, snapshot)
        });
    }

    pub(super) fn schedule_draft_save(&mut self, cx: &mut Context<Self>) {
        if !self.draft_loaded || self.editing_message_id.is_some() {
            return;
        }
        if self.last_saved_draft.as_ref() == Some(&self.draft_snapshot(cx)) {
            return;
        }
        self.draft_save = Some(cx.spawn(async move |pane, cx| {
            cx.background_executor().timer(DRAFT_SAVE_DELAY).await;
            let _ = pane.update(cx, |pane, cx| pane.save_draft(cx));
        }));
    }

    pub(super) fn load_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.current_user_id.as_deref().and_then(|account_id| {
            cx.global::<crate::stores::draft_store::DraftStore>()
                .message_draft(account_id, &self.channel_id)
                .cloned()
        });
        let draft = draft.unwrap_or_default();
        let content = draft.content.clone();
        self.composer_input.update(cx, |input, cx| {
            input.set_content(content, window, cx);
        });
        self.focus_composer(window, cx);
        if self.can_attach_files(cx) {
            self.pending_files = draft
                .attachments
                .iter()
                .filter_map(|attachment| {
                    let size = std::fs::metadata(&attachment.path).ok()?.len();
                    let mime = post_file_mime(&attachment.path);
                    Some(PendingFile {
                        is_image: mime
                            .as_deref()
                            .is_some_and(|mime| mime.starts_with("image/")),
                        is_video: mime
                            .as_deref()
                            .is_some_and(|mime| mime.starts_with("video/")),
                        path: attachment.path.clone(),
                        name: attachment.name.clone(),
                        size,
                        spoiler: attachment.spoiler,
                    })
                })
                .collect();
            self.ensure_upload_quota(cx);
        }
        let rest = self.rest.clone();
        let sticker_ids = draft.sticker_ids.clone();
        if !sticker_ids.is_empty() {
            let request = Tokio::spawn_result(cx, async move {
                let mut stickers = Vec::new();
                for sticker_id in sticker_ids {
                    if let Ok(sticker) = rest.expression(&sticker_id).await {
                        stickers.push(sticker);
                    }
                }
                Ok(stickers)
            });
            cx.spawn(async move |pane, cx| {
                let Ok(stickers) = request.await else {
                    return;
                };
                let _ = pane.update(cx, |pane, cx| {
                    pane.pending_stickers = stickers;
                    pane.last_saved_draft = Some(pane.draft_snapshot(cx));
                    cx.notify();
                });
            })
            .detach();
        }
        self.last_saved_draft = Some(self.draft_snapshot(cx));
        self.draft_loaded = true;
        cx.notify();
    }

    pub(super) fn trigger_typing(&mut self, cx: &mut Context<Self>) {
        if !account_settings_store::messages(cx).send_typing_indicators {
            return;
        }
        let cooling_down = self
            .last_typing_sent
            .is_some_and(|sent_at| sent_at.elapsed() < TYPING_SEND_COOLDOWN);
        if cooling_down {
            return;
        }
        self.last_typing_sent = Some(Instant::now());
        crate::stores::gateway_requests::send(
            mutualzz_client::GatewayCommand::StartTyping {
                channel_id: self.channel_id.clone(),
            },
            cx,
        );
    }

    pub(super) fn convert_emoticons(
        &mut self,
        input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conversion = {
            let state = input.read(cx);
            let caret = state.selected_range();
            let conversion = (caret.is_empty()
                && account_settings_store::privacy(cx).convert_emoticons)
                .then(|| emoticon_conversion(&self.composer_snapshot, state.text(), caret.end))
                .flatten();
            self.composer_snapshot = state.text().to_owned();
            conversion
        };
        let Some(conversion) = conversion else {
            return;
        };
        input.update(cx, |input, cx| {
            input.replace_range(conversion.range, &conversion.replacement, window, cx);
        });
        self.composer_snapshot = input.read(cx).text().to_owned();
    }

    pub(super) fn toggle_composer_picker(
        &mut self,
        tab: PickerTab,
        trigger: Option<gpui::Bounds<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = PickerTarget::Composer;
        if self.picker_is_open_for(&target) || self.picker_recently_closed(&target) {
            self.close_emoji_picker(cx);
            return;
        }
        let Some(trigger) = trigger else {
            return;
        };
        let viewport = window.viewport_size();
        let trigger_left = f32::from(trigger.left());
        let trigger_top = f32::from(trigger.top());
        let trigger_bottom = f32::from(trigger.bottom());
        let mut top = trigger_top - PICKER_SIZE - PICKER_MARGIN;
        let mut left = trigger_left - COMPOSER_PICKER_LEFT_OFFSET;
        if top < PICKER_MARGIN {
            top = trigger_bottom + PICKER_MARGIN;
        }
        if left + PICKER_SIZE > f32::from(viewport.width) - PICKER_MARGIN {
            left = f32::from(viewport.width) - PICKER_SIZE - PICKER_MARGIN;
        }
        self.open_emoji_picker(target, gpui::point(px(left), px(top)), tab, window, cx);
    }

    pub(super) fn render_expression_trigger(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let preferences = account_settings_store::messages(cx);
        let show_sticker_picker = preferences.show_sticker_picker;
        let show_gif_picker = preferences.show_gif_picker;
        let show_emoji_picker = preferences.show_emoji_picker;
        let composer_bounds = self.composer_trigger_bounds.clone();
        let button = |id: &'static str, icon: IconName, tab: PickerTab, cx: &mut Context<Self>| {
            let bounds = composer_bounds[match tab {
                PickerTab::Emoji => 0,
                PickerTab::Gifs => 1,
                PickerTab::Stickers => 2,
            }]
            .clone();
            let click_bounds = bounds.clone();
            crate::components::trigger_bounds::track_trigger_bounds(
                &bounds,
                IconButton::new(
                    id,
                    Icon::new(icon).weight(Weight::Fill),
                    icon_button::default_props(cx),
                )
                .on_click(cx.listener(
                    move |pane, _event: &gpui::ClickEvent, window, cx| {
                        pane.toggle_composer_picker(tab, click_bounds.get(), window, cx);
                    },
                )),
            )
        };
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .self_center()
            .gap(theme_spacing(0.75))
            .child(self.timestamp_picker.clone())
            .when(show_sticker_picker, |row| {
                row.child(button(
                    "composer-sticker-picker",
                    IconName::Sticker,
                    PickerTab::Stickers,
                    cx,
                ))
            })
            .when(show_gif_picker, |row| {
                row.child(button(
                    "composer-gif-picker",
                    IconName::Gif,
                    PickerTab::Gifs,
                    cx,
                ))
            })
            .when(show_emoji_picker, |row| {
                row.child(button(
                    "composer-emoji-picker",
                    IconName::Smiley,
                    PickerTab::Emoji,
                    cx,
                ))
            })
    }

    fn selected_upload_bytes(&self) -> u64 {
        self.pending_files.iter().map(|file| file.size).sum()
    }

    fn ensure_upload_quota(&self, cx: &mut Context<Self>) {
        if self.pending_files.is_empty()
            || self.editing_message_id.is_some()
            || !self.can_attach_files(cx)
        {
            return;
        }
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        query_client::ensure(
            &upload_quota_key(Some(&self.channel_id)),
            QueryOptions {
                stale_time: UPLOAD_QUOTA_STALE_TIME,
                ..QueryOptions::default()
            },
            move || {
                let rest = rest.clone();
                let channel_id = channel_id.clone();
                async move { rest.upload_quota(Some(&channel_id)).await }
            },
            cx,
        );
    }

    fn upload_quota(&self, cx: &App) -> Option<UploadQuota> {
        query_client::data::<UploadQuota>(&upload_quota_key(Some(&self.channel_id)), cx).cloned()
    }

    fn upload_quota_line(&self, cx: &App) -> Option<UploadQuotaLine> {
        self.upload_quota(cx)?
            .composer_line(self.selected_upload_bytes())
    }

    pub(super) fn send_message(
        &mut self,
        _: &SendMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_message(None, window, cx);
    }

    pub(super) fn add_sticker(
        &mut self,
        sticker: mutualzz_protocol::Expression,
        cx: &mut Context<Self>,
    ) {
        if self
            .pending_stickers
            .iter()
            .any(|existing| existing.id == sticker.id)
            || self.pending_stickers.len() >= MAX_STICKERS
        {
            return;
        }
        self.pending_stickers.push(sticker);
        cx.notify();
    }

    pub(super) fn render_sticker_tray(&self, cx: &mut Context<Self>) -> AnyElement {
        let surface = cx.theme().colors.surface.solid();
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .mb(theme_spacing(1.0))
            .border_b_1()
            .border_color(surface)
            .children(self.pending_stickers.iter().map(|sticker| {
                let sticker_id = sticker.id.clone();
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        gpui::img(self.rest.expression_url(sticker))
                            .size(px(TRAY_STICKER_SIZE))
                            .object_fit(gpui::ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(TRAY_STICKER_REMOVE_OFFSET))
                            .right(px(TRAY_STICKER_REMOVE_OFFSET))
                            .child(
                                Tooltip::new(
                                    SharedString::from(format!(
                                        "remove-sticker-tooltip-{}",
                                        sticker.id
                                    )),
                                    crate::components::tooltip::props(t(
                                        "chat:composer.removeSticker",
                                    )),
                                )
                                .child(
                                    IconButton::new(
                                        SharedString::from(format!(
                                            "remove-sticker-{}",
                                            sticker.id
                                        )),
                                        Icon::new(IconName::X),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |pane, _event: &gpui::ClickEvent, _window, cx| {
                                            pane.pending_stickers
                                                .retain(|sticker| sticker.id != sticker_id);
                                            cx.notify();
                                        },
                                    )),
                                ),
                            ),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn recipient_blocked_me(&self, cx: &App) -> bool {
        let Some(chat) = self.chat_view.upgrade() else {
            return false;
        };
        let state = chat.read(cx).client_state().read(cx);
        let Some(channel) = state.channels.get(&self.channel_id) else {
            return false;
        };
        if channel.channel_type != mutualzz_protocol::ChannelType::Dm {
            return false;
        }
        let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
        channel
            .recipients
            .iter()
            .flatten()
            .find(|recipient| Some(recipient.id.as_str()) != current_user_id)
            .is_some_and(|recipient| state.block_direction(&recipient.id).1)
    }

    pub(super) fn submit_message(
        &mut self,
        content_override: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composer_denial.is_some() && self.editing_message_id.is_none() {
            return;
        }
        let content = content_override
            .unwrap_or_else(|| self.composer_input.read(cx).text().to_owned())
            .trim()
            .to_owned();
        if content.is_empty() && self.pending_files.is_empty() && self.pending_stickers.is_empty() {
            return;
        }
        if self.editing_message_id.is_none()
            && !self.pending_files.is_empty()
            && self.can_attach_files(cx)
            && let Some(quota) = self
                .upload_quota(cx)
                .filter(|quota| quota.is_over(self.selected_upload_bytes()))
        {
            crate::components::toast::show_error(quota.over_text(), cx);
            return;
        }
        if let Some(time) = self.pending_schedule_time {
            self.schedule_message(content, time, window, cx);
            return;
        }
        if self
            .client_state
            .read(cx)
            .slowmode_remaining_seconds(&self.channel_id)
            > 0
        {
            self.start_slowmode_shake(cx);
            return;
        }
        let Some(author) = self
            .chat_view
            .upgrade()
            .and_then(|chat_view| chat_view.read(cx).current_user(cx))
        else {
            return;
        };
        let nonce = generate_snowflake();
        let replied_to_id = self.replying_to_id.take();
        let mention_reply = self.reply_mention;
        self.last_typing_sent = None;
        let replied_to = replied_to_id.as_ref().and_then(|reply_id| {
            self.messages
                .messages()
                .iter()
                .find(|message| &message.id == reply_id)
                .cloned()
                .map(Box::new)
        });
        let queued = Message {
            id: nonce.clone(),
            channel_id: self.channel_id.clone(),
            content: Some(content.clone()),
            created_at: chrono::Utc::now().to_rfc3339(),
            author_id: Some(author.id.clone()),
            author: Some(author),
            member: None,
            replied_to_id: replied_to_id.clone(),
            replied_to,
            message_type: if replied_to_id.is_some() {
                MESSAGE_TYPE_REPLY
            } else {
                MESSAGE_TYPE_DEFAULT
            },
            flags: None,
            attachments: Vec::new(),
            embeds: None,
            coded_links: None,
            expressions: Some(self.pending_stickers.clone()),
            pinned: false,
            reactions: Vec::new(),
            mentions: Vec::new(),
            edited: false,
            updated_at: None,
            nonce: Some(nonce.clone()),
            channel: None,
            thread: None,
        };
        let files: Vec<PendingFile> = if self.can_attach_files(cx) {
            std::mem::take(&mut self.pending_files)
        } else {
            Vec::new()
        };
        self.pending_files.clear();
        let pending_attachments: Vec<PendingAttachment> =
            files.iter().map(pending_attachment).collect();
        let files: Vec<(PathBuf, bool)> = files
            .into_iter()
            .map(|file| (file.path, file.spoiler))
            .collect();
        let MessageChange::Inserted(index) = self.messages.enqueue(queued) else {
            return;
        };
        self.messages
            .set_pending_attachments(&nonce, pending_attachments);
        self.record_send_flight(nonce.clone(), cx);
        self.list_state.splice(index..index, 1);
        self.composer_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.send_error = None;

        if content.encode_utf16().count() >= MAX_MESSAGE_LENGTH {
            self.post_ephemeral(t("chat:messageTooLong"), cx);
            self.fail_queued(&nonce, t("chat:messageTooLong"), cx);
            cx.notify();
            return;
        }

        if self.recipient_blocked_me(cx) {
            self.post_ephemeral(t("chat:cannotMessagePerson"), cx);
            self.fail_queued(&nonce, t("chat:cannotMessagePerson"), cx);
            cx.notify();
            return;
        }

        self.start_slowmode(None, cx);

        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request_nonce = nonce.clone();
        let had_files = !files.is_empty();
        let upload_progress = had_files.then(|| std::sync::Arc::new(UploadProgress::default()));
        let request_progress = upload_progress.clone();
        let expression_ids: Vec<String> = std::mem::take(&mut self.pending_stickers)
            .into_iter()
            .map(|sticker| sticker.id)
            .collect();
        let request = Tokio::spawn_result(cx, async move {
            if files.is_empty() {
                rest.send_message_reply(
                    &channel_id,
                    &content,
                    &request_nonce,
                    replied_to_id.as_deref(),
                    mention_reply,
                    &expression_ids,
                )
                .await
            } else {
                rest.send_message_with_files(
                    &channel_id,
                    &content,
                    &request_nonce,
                    replied_to_id.as_deref(),
                    mention_reply,
                    &expression_ids,
                    files,
                    request_progress,
                )
                .await
            }
        });
        if let Some(upload_progress) = upload_progress {
            self.track_upload_progress(nonce.clone(), upload_progress, cx);
        }

        let result_channel_id = self.channel_id.clone();
        cx.spawn(async move |pane, cx| {
            let result = request.await;
            match result {
                Ok(message) => {
                    let _ = pane.update(cx, |pane, cx| {
                        pane.apply_event(MessageEvent::Created(message), cx)
                    });
                    cx.update(|cx| {
                        crate::stores::space_guide_queries::mark_chat_guide_todos_done(
                            &result_channel_id,
                            cx,
                        )
                    });
                    if had_files {
                        cx.update(|cx| query_client::invalidate(&[UPLOAD_QUOTA_QUERY], cx));
                    }
                }
                Err(error) if mutualzz_client::automod::is_automod_block_error(&error) => {
                    let removed_in_pane = pane
                        .update(cx, |pane, cx| {
                            if pane.messages.queued_status(&nonce).is_none() {
                                return false;
                            }
                            pane.remove_queued(&nonce, cx);
                            true
                        })
                        .unwrap_or(false);
                    if !removed_in_pane {
                        cx.update(|cx| {
                            crate::stores::message_store::remove_queued(
                                &result_channel_id,
                                &nonce,
                                cx,
                            )
                        });
                    }
                }
                Err(error) => {
                    let retry_after = mutualzz_client::slowmode::retry_after_seconds(&error);
                    let _ = pane.update(cx, |pane, cx| match retry_after {
                        Some(seconds) => pane.start_slowmode(Some(seconds), cx),
                        None => pane.clear_slowmode(cx),
                    });
                    let error_text = format!("{error:#}");
                    let shown_in_pane = pane
                        .update(cx, |pane, cx| {
                            if pane.messages.queued_status(&nonce).is_none() {
                                return false;
                            }
                            pane.post_ephemeral(error_text.clone(), cx);
                            pane.fail_queued(&nonce, error_text.clone(), cx);
                            true
                        })
                        .unwrap_or(false);
                    if !shown_in_pane {
                        cx.update(|cx| {
                            crate::stores::message_store::fail_queued(
                                &result_channel_id,
                                &nonce,
                                error_text,
                                cx,
                            )
                        });
                    }
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn send_wave(
        &mut self,
        message_id: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(author) = self
            .chat_view
            .upgrade()
            .and_then(|chat_view| chat_view.read(cx).current_user(cx))
        else {
            return;
        };
        let replied_to = self
            .messages
            .messages()
            .iter()
            .find(|message| message.id == message_id)
            .cloned()
            .map(Box::new);
        let nonce = generate_snowflake();
        let content = super::message::WAVE_EMOJI.to_owned();
        let queued = Message {
            id: nonce.clone(),
            channel_id: self.channel_id.clone(),
            content: Some(content.clone()),
            created_at: chrono::Utc::now().to_rfc3339(),
            author_id: Some(author.id.clone()),
            author: Some(author),
            member: None,
            replied_to_id: Some(message_id.clone()),
            replied_to,
            message_type: MESSAGE_TYPE_REPLY,
            flags: None,
            attachments: Vec::new(),
            embeds: None,
            coded_links: None,
            expressions: None,
            pinned: false,
            reactions: Vec::new(),
            mentions: Vec::new(),
            edited: false,
            updated_at: None,
            nonce: Some(nonce.clone()),
            channel: None,
            thread: None,
        };
        let MessageChange::Inserted(index) = self.messages.enqueue(queued) else {
            return;
        };
        self.list_state.splice(index..index, 1);
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request_nonce = nonce.clone();
        let guide_channel_id = channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.send_message_reply(
                &channel_id,
                &content,
                &request_nonce,
                Some(message_id.as_str()),
                true,
                &[],
            )
            .await
        });
        cx.spawn(async move |pane, cx| match request.await {
            Ok(message) => {
                let _ = pane.update(cx, |pane, cx| {
                    pane.apply_event(MessageEvent::Created(message), cx)
                });
                cx.update(|cx| {
                    crate::stores::space_guide_queries::mark_chat_guide_todos_done(
                        &guide_channel_id,
                        cx,
                    )
                });
            }
            Err(error) if mutualzz_client::automod::is_automod_block_error(&error) => {
                let _ = pane.update(cx, |pane, cx| pane.remove_queued(&nonce, cx));
            }
            Err(error) => {
                let retry_after = mutualzz_client::slowmode::retry_after_seconds(&error);
                let error_text = format!("{error:#}");
                let _ = pane.update(cx, |pane, cx| {
                    if let Some(seconds) = retry_after {
                        pane.start_slowmode(Some(seconds), cx);
                    }
                    pane.fail_queued(&nonce, error_text, cx);
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn start_slowmode(&mut self, seconds: Option<u64>, cx: &mut Context<Self>) {
        let channel_id = self.channel_id.clone();
        let started = self.client_state.update(cx, |state, _cx| {
            if !state.slowmode_applies(&channel_id) {
                return false;
            }
            let seconds = seconds.unwrap_or_else(|| {
                state
                    .channels
                    .get(&channel_id)
                    .map(|channel| u64::from(channel.rate_limit_seconds()))
                    .unwrap_or(0)
            });
            state.start_slowmode(&channel_id, seconds);
            true
        });
        if started {
            self.ensure_slowmode_ticker(cx);
        }
    }

    fn clear_slowmode(&mut self, cx: &mut Context<Self>) {
        let channel_id = self.channel_id.clone();
        self.client_state
            .update(cx, |state, _cx| state.clear_slowmode(&channel_id));
        self.slowmode_ticker = None;
        cx.notify();
    }

    pub(super) fn ensure_slowmode_ticker(&mut self, cx: &mut Context<Self>) {
        if self.slowmode_ticker.is_some() {
            return;
        }
        self.slowmode_ticker = Some(cx.spawn(async move |pane, cx| {
            loop {
                cx.background_executor().timer(SLOWMODE_TICK).await;
                let still_counting = pane.update(cx, |pane, cx| {
                    cx.notify();
                    let counting = pane
                        .client_state
                        .read(cx)
                        .slowmode_remaining_seconds(&pane.channel_id)
                        > 0
                        || pane.own_timeout_ends_at(cx).is_some();
                    if !counting {
                        pane.slowmode_ticker = None;
                    }
                    counting
                });
                if !matches!(still_counting, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn start_slowmode_shake(&mut self, cx: &mut Context<Self>) {
        if mutualzz_ui::reduced_motion() {
            return;
        }
        self.slowmode_shake_started = Some(std::time::Instant::now());
        cx.notify();
    }

    pub(super) fn slowmode_shake_offset(&mut self, window: &mut Window) -> Option<f32> {
        let started = self.slowmode_shake_started?;
        let progress = started.elapsed().as_secs_f32() / SLOWMODE_SHAKE_DURATION.as_secs_f32();
        if progress >= 1.0 {
            self.slowmode_shake_started = None;
            return None;
        }
        window.request_animation_frame();
        Some(slowmode_shake_offset_at(progress))
    }

    pub(super) fn own_timeout_ends_at(&self, cx: &App) -> Option<chrono::DateTime<chrono::Utc>> {
        let state = self.client_state.read(cx);
        let space_id = state.channels.get(&self.channel_id)?.space_id.as_deref()?;
        state.own_timeout_ends_at(space_id)
    }

    pub(super) fn own_verification_block(
        &self,
        cx: &App,
    ) -> Option<mutualzz_client::permissions::VerificationBlock> {
        let state = self.client_state.read(cx);
        let space_id = state.channels.get(&self.channel_id)?.space_id.as_deref()?;
        if state.own_timeout_ends_at(space_id).is_some() {
            return None;
        }
        state.own_verification_block(space_id)
    }

    pub(super) fn needs_email_verification(&self, cx: &App) -> bool {
        self.editing_message_id.is_none()
            && self.own_verification_block(cx).is_some_and(|block| {
                block.reason == mutualzz_client::permissions::VerificationBlockReason::Email
            })
    }

    pub(super) fn verification_wait_notice(&self, cx: &App) -> Option<String> {
        if self.editing_message_id.is_some() {
            return None;
        }
        let ends_at = self.own_verification_block(cx)?.ends_at?;
        let remaining = (ends_at - chrono::Utc::now()).num_milliseconds();
        if remaining <= 0 {
            return None;
        }
        let seconds = (remaining as u64).div_ceil(1000);
        let time = mutualzz_client::slowmode::format_slowmode_countdown(seconds);
        Some(t_args(
            "chat:composer.verificationEndsIn",
            &[("time", &time)],
        ))
    }

    pub(super) fn send_email_code(&mut self, cx: &mut Context<Self>) {
        if self.sending_email_code {
            return;
        }
        self.sending_email_code = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.send_email_code().await });
        cx.spawn(async move |pane, cx| {
            let result = request.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.sending_email_code = false;
                match result {
                    Ok(_) => pane.email_verify_open = true,
                    Err(error) => {
                        let message = mutualzz_client::rest_error(&error)
                            .map(|rest_error| rest_error.message.clone())
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("chat:unknownError"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn email_verification_notice(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(theme_spacing(1.0))
            .ml_auto()
            .child(
                Icon::new(IconName::EnvelopeSimple)
                    .size(px(SLOWMODE_ICON_SIZE))
                    .color(colors.warning),
            )
            .child(
                div()
                    .text_size(px(chat_text_size(cx)))
                    .text_color(text_colors.secondary)
                    .child(t("chat:composer.verifyEmailNotice")),
            )
            .child(
                mutualzz_ui::Button::new(
                    "composer-verify-email",
                    t("chat:composer.verifyEmail"),
                    mutualzz_ui::ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: mutualzz_ui_core::Variant::Soft,
                        color: Color::Primary.into(),
                        disabled: self.sending_email_code,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|pane, _event, _window, cx| pane.send_email_code(cx))),
            )
            .into_any_element()
    }

    pub(super) fn rules_space_id(&self, cx: &App) -> Option<String> {
        if self.editing_message_id.is_some() {
            return None;
        }
        let block = self.own_verification_block(cx)?;
        if block.reason != mutualzz_client::permissions::VerificationBlockReason::Rules {
            return None;
        }
        self.client_state
            .read(cx)
            .channels
            .get(&self.channel_id)?
            .space_id
            .clone()
    }

    pub(super) fn open_rules_modal(&mut self, space_id: String, cx: &mut Context<Self>) {
        use crate::components::space_rules::space_rules_modal::{
            SpaceRulesClosed, SpaceRulesModal,
        };
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let modal = cx.new(|cx| SpaceRulesModal::new(rest, client_state, space_id, cx));
        let subscription = cx.subscribe(&modal, |pane, _modal, _event: &SpaceRulesClosed, cx| {
            pane.rules_modal = None;
            cx.notify();
        });
        self.rules_modal = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn rules_modal_element(&self) -> Option<AnyElement> {
        let (modal, _subscription) = self.rules_modal.as_ref()?;
        let pane = self.weak_self.clone();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("space-rules-modal"),
                Rc::new(move |_window, cx| {
                    let _ = pane.update(cx, |pane, cx| {
                        pane.rules_modal = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }

    pub(super) fn rules_notice(&self, space_id: String, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(theme_spacing(1.0))
            .ml_auto()
            .child(
                Icon::new(IconName::Scroll)
                    .size(px(SLOWMODE_ICON_SIZE))
                    .color(colors.primary),
            )
            .child(
                div()
                    .text_size(px(chat_text_size(cx)))
                    .text_color(text_colors.secondary)
                    .child(t("chat:composer.rulesNotice")),
            )
            .child(
                mutualzz_ui::Button::new(
                    "composer-read-rules",
                    t("chat:composer.readRules"),
                    mutualzz_ui::ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: mutualzz_ui_core::Variant::Soft,
                        color: Color::Primary.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(move |pane, _event, _window, cx| {
                    pane.open_rules_modal(space_id.clone(), cx)
                })),
            )
            .into_any_element()
    }

    pub(super) fn preview_target(&self, cx: &App) -> Option<(String, String)> {
        if self.editing_message_id.is_some() {
            return None;
        }
        let state = self.client_state.read(cx);
        let channel = state.channels.get(&self.channel_id)?;
        let space_id = channel.space_id.clone()?;
        let target_id = if channel.is_thread() {
            channel.parent_id.clone()?
        } else {
            channel.id.clone()
        };
        state
            .is_channel_hidden_by_follows(&space_id, &target_id)
            .then_some((space_id, target_id))
    }

    pub(super) fn preview_notice(
        &self,
        space_id: String,
        target_id: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(theme_spacing(1.0))
            .ml_auto()
            .child(
                Icon::new(IconName::Eye)
                    .size(px(SLOWMODE_ICON_SIZE))
                    .color(text_colors.secondary),
            )
            .child(
                div()
                    .text_size(px(chat_text_size(cx)))
                    .text_color(text_colors.secondary)
                    .child(t("chat:composer.previewNotice")),
            )
            .child(
                mutualzz_ui::Button::new(
                    "composer-follow-channel",
                    t("chat:composer.follow"),
                    mutualzz_ui::ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: mutualzz_ui_core::Variant::Soft,
                        color: Color::Primary.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(move |pane, _event, _window, cx| {
                    let space_id = space_id.clone();
                    let target_id = target_id.clone();
                    let _ = pane.chat_view.update(cx, |chat, cx| {
                        chat.set_channel_followed(
                            space_id,
                            target_id,
                            true,
                            "chat:composer.followFailed",
                            cx,
                        )
                    });
                })),
            )
            .into_any_element()
    }

    pub(super) fn email_verify_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.email_verify_open {
            return None;
        }
        let close_pane = cx.weak_entity();
        let done_pane = cx.weak_entity();
        Some(
            crate::components::modals::email_verify_code::email_verify_code(
                crate::components::modals::email_verify_code::EmailVerifyCodeProps {
                    rest: self.rest.clone(),
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close_pane.update(cx, |pane, cx| {
                            pane.email_verify_open = false;
                            cx.notify();
                        });
                    }),
                    on_done: Rc::new(move |cx| {
                        let _ = done_pane.update(cx, |pane, cx| {
                            pane.email_verify_open = false;
                            cx.notify();
                        });
                    }),
                },
                window,
                cx,
            ),
        )
    }

    pub(super) fn timeout_notice(&self, cx: &App) -> Option<String> {
        if self.editing_message_id.is_some() {
            return None;
        }
        let ends_at = self.own_timeout_ends_at(cx)?;
        let remaining = (ends_at - chrono::Utc::now()).num_milliseconds();
        if remaining <= 0 {
            return None;
        }
        let seconds = (remaining as u64).div_ceil(1000);
        let time = mutualzz_client::slowmode::format_slowmode_countdown(seconds);
        Some(t_args("chat:composer.timeoutEndsIn", &[("time", &time)]))
    }

    pub(super) fn slowmode_notice(&self, cx: &App) -> Option<String> {
        if self.editing_message_id.is_some() {
            return None;
        }
        let state = self.client_state.read(cx);
        if !state.slowmode_applies(&self.channel_id) {
            return None;
        }
        let remaining = state.slowmode_remaining_seconds(&self.channel_id);
        Some(if remaining > 0 {
            let time = mutualzz_client::slowmode::format_slowmode_countdown(remaining);
            t_args("chat:composer.slowmodeWait", &[("time", &time)])
        } else {
            t("chat:composer.slowmodeOn")
        })
    }

    fn track_upload_progress(
        &mut self,
        nonce: String,
        upload_progress: std::sync::Arc<UploadProgress>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |pane, cx| {
            loop {
                cx.background_executor()
                    .timer(UPLOAD_PROGRESS_INTERVAL)
                    .await;
                let percent = upload_progress.percent();
                let still_sending = pane.update(cx, |pane, cx| {
                    if pane.messages.queued_status(&nonce) != Some(&QueuedMessageStatus::Sending) {
                        return false;
                    }
                    if pane.messages.set_queued_progress(&nonce, percent).is_some() {
                        cx.notify();
                    }
                    true
                });
                if !matches!(still_sending, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn fail_queued(&mut self, nonce: &str, error: String, cx: &mut Context<Self>) {
        if let Some(MessageChange::Updated(index)) = self.messages.fail_queued(nonce, error) {
            self.list_state.splice(index..index + 1, 1);
        }
        cx.notify();
    }

    pub(super) fn remove_queued(&mut self, nonce: &str, cx: &mut Context<Self>) {
        if let Some(MessageChange::Removed(index)) = self.messages.remove_queued(nonce) {
            self.list_state.splice(index..index + 1, 0);
        }
        cx.notify();
    }

    pub(super) fn request_edit_latest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current_user_id) = self.current_user_id.clone() else {
            return;
        };
        let latest = self
            .messages
            .messages()
            .iter()
            .filter(|message| message.author_id.as_deref() == Some(current_user_id.as_str()))
            .filter(|message| self.messages.queued_status(&message.id).is_none())
            .filter(|message| {
                message
                    .content
                    .as_deref()
                    .is_some_and(|content| !content.trim().is_empty())
            })
            .max_by_key(|message| {
                chrono::DateTime::parse_from_rfc3339(&message.created_at)
                    .map(|time| time.timestamp_millis())
                    .unwrap_or_default()
            })
            .map(|message| {
                (
                    message.id.clone(),
                    message.content.clone().unwrap_or_default(),
                )
            });
        if let Some((message_id, content)) = latest {
            self.begin_edit(message_id, content, window, cx);
        }
    }

    pub(crate) fn begin_edit(
        &mut self,
        message_id: String,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing_message_id = Some(message_id);
        self.edit_input.update(cx, |input, cx| {
            input.set_content(content, window, cx);
        });
        window.focus(&self.edit_input.focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn stop_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_message_id = None;
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub(super) fn cancel_edit(
        &mut self,
        _: &CancelEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_edit(window, cx);
    }

    pub(super) fn cancel_reply(
        &mut self,
        _: &CancelReply,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.replying_to_id.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn save_edit(&mut self, _: &SaveEdit, window: &mut Window, cx: &mut Context<Self>) {
        let Some(message_id) = self.editing_message_id.clone() else {
            return;
        };
        let trimmed = self.edit_input.read(cx).text().trim().to_owned();
        let original = self
            .messages
            .messages()
            .iter()
            .find(|message| message.id == message_id)
            .and_then(|message| message.content.clone())
            .unwrap_or_default();
        self.stop_edit(window, cx);
        if trimmed == original.trim() {
            return;
        }
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_message(&channel_id, &message_id, &trimmed)
                .await
        });
        cx.spawn(async move |pane, cx| {
            if let Err(error) = request.await {
                let _ = pane.update(cx, |pane, cx| {
                    pane.post_ephemeral(format!("{error:#}"), cx);
                });
            }
        })
        .detach();
    }

    pub(super) fn render_edit_input(&self, cx: &mut Context<Self>) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let link = |id: &'static str, label: &str| {
            div()
                .id(id)
                .text_color(text_colors.accent)
                .cursor_pointer()
                .hover(|link| link.underline())
                .child(label.to_owned())
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .w_full()
            .child(
                paper(
                    composer_surface(mutualzz_ui_core::WallpaperSurfaceRole::Composer),
                    cx,
                )
                .key_context(EDIT_KEY_CONTEXT)
                .on_action(cx.listener(Self::save_edit))
                .on_action(cx.listener(Self::cancel_edit))
                .focus_on_mouse_down(self.edit_input.read(cx).focus_handle(cx))
                .p(theme_spacing(1.75))
                .rounded(px(COMPOSER_RADIUS))
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p(px(EDITOR_PADDING))
                        .text_size(px(chat_text_size(cx)))
                        .child(self.edit_input.clone()),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.secondary)
                    .child(format!("{}\u{a0}", t("chat:composer.editHintEscapeTo")))
                    .child(
                        link("edit-cancel", &t("common:cancel"))
                            .on_mouse_down(gpui::MouseButton::Left, |_event, _window, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(|pane, _event, window, cx| {
                                cx.stop_propagation();
                                pane.cancel_edit(&CancelEdit, window, cx);
                            })),
                    )
                    .child(format!(
                        "\u{a0}• {}\u{a0}",
                        t("chat:composer.editHintEnterTo")
                    ))
                    .child(
                        link("edit-save", &t("common:save"))
                            .on_mouse_down(gpui::MouseButton::Left, |_event, _window, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(|pane, _event, window, cx| {
                                cx.stop_propagation();
                                pane.save_edit(&SaveEdit, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn attach_files(
        &mut self,
        _: &AttachFiles,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_files(cx);
    }

    pub(super) fn post_ephemeral(&mut self, content: String, cx: &mut Context<Self>) {
        let channel_id = self.channel_id.clone();
        let known_system_user = self
            .client_state
            .read(cx)
            .users
            .get(mutualzz_protocol::SYSTEM_USER_ID)
            .cloned();
        let rest = self.rest.clone();
        cx.spawn(async move |pane, cx| {
            let system_user = match known_system_user {
                Some(user) => user,
                None => {
                    let lookup = cx.update(|cx| {
                        Tokio::spawn_result(cx, async move {
                            rest.user_by_identifier(mutualzz_protocol::SYSTEM_USER_ID)
                                .await
                        })
                    });
                    match lookup.await {
                        Ok(Some(user)) => user,
                        _ => return,
                    }
                }
            };
            let message = serde_json::from_value::<Message>(serde_json::json!({
                "id": mutualzz_client::generate_snowflake(),
                "channelId": channel_id,
                "content": content,
                "createdAt": chrono::Utc::now().to_rfc3339(),
                "authorId": system_user.id,
                "type": mutualzz_protocol::MESSAGE_TYPE_SYSTEM,
                "flags": mutualzz_protocol::MESSAGE_FLAG_EPHEMERAL.to_string(),
                "edited": false,
            }));
            let Ok(mut message) = message else {
                return;
            };
            message.author = Some(system_user);
            let _ = pane.update(cx, |pane, cx| {
                pane.apply_event(MessageEvent::Created(message), cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn dismiss_ephemeral(&mut self, message_id: String, cx: &mut Context<Self>) {
        let channel_id = self.channel_id.clone();
        self.apply_event(
            MessageEvent::Deleted(mutualzz_protocol::MessageDeletePayload {
                id: message_id,
                channel_id,
            }),
            cx,
        );
        cx.notify();
    }

    pub(super) fn send_denial(&self, cx: &App) -> Option<String> {
        let state = self.client_state.read(cx);
        let channel = state.channels.get(&self.channel_id)?;
        let is_direct = matches!(
            channel.channel_type,
            mutualzz_protocol::ChannelType::Dm | mutualzz_protocol::ChannelType::GroupDm
        );
        if is_direct {
            let current_user_id = state.current_user.as_ref().map(|user| user.id.as_str());
            let recipients: Vec<&mutualzz_protocol::User> = channel
                .recipients
                .iter()
                .flatten()
                .filter(|recipient| Some(recipient.id.as_str()) != current_user_id)
                .collect();
            let i_blocked_them = recipients
                .first()
                .is_some_and(|recipient| state.block_direction(&recipient.id).0);
            let denied = recipients.iter().any(|recipient| {
                recipient.has_flag(mutualzz_protocol::USER_FLAG_SYSTEM) || i_blocked_them
            });
            return denied.then(|| t("chat:composer.placeholder.blocked"));
        }
        let allowed = state.has_channel_permission(&self.channel_id, PERMISSION_VIEW_CHANNEL)
            && state.has_channel_permission(&self.channel_id, PERMISSION_SEND_MESSAGES);
        if allowed {
            return None;
        }
        if let Some(ends_at) = self.own_timeout_ends_at(cx) {
            let date = mutualzz_client::date_format::format_date(
                TIMEOUT_DATE_FORMAT,
                &ends_at.with_timezone(&chrono::Local),
            );
            return Some(t_args(
                "chat:composer.placeholder.timedOut",
                &[("date", &date)],
            ));
        }
        if let Some(block) = self.own_verification_block(cx) {
            return Some(match block.reason {
                mutualzz_client::permissions::VerificationBlockReason::Rules => {
                    t("chat:composer.placeholder.acceptRules")
                }
                mutualzz_client::permissions::VerificationBlockReason::Email => {
                    t("chat:composer.placeholder.verifyEmail")
                }
                _ => t("chat:composer.placeholder.verificationWait"),
            });
        }
        Some(t("chat:composer.placeholder.noPermission"))
    }

    pub(super) fn focus_composer(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.send_denial(cx).is_none() {
            window.focus(&self.composer_input.focus_handle(cx), cx);
        }
    }

    pub(super) fn sync_send_denial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let denial = self.send_denial(cx);
        if denial == self.composer_denial {
            return;
        }
        let denied = denial.is_some();
        let placeholder = denial
            .clone()
            .map(SharedString::from)
            .unwrap_or_else(|| self.composer_placeholder.clone());
        self.composer_denial = denial;
        self.composer_input.update(cx, |input, cx| {
            input.set_placeholder(Some(placeholder), cx);
            input.set_read_only(denied, cx);
        });
        if denied {
            if self.composer_input.read(cx).is_focused(window) {
                window.blur(cx);
            }
        } else if self.forum.is_none() && self.editing_message_id.is_none() {
            self.focus_composer_next_frame = true;
        }
    }

    pub(super) fn can_attach_files(&self, cx: &App) -> bool {
        let state = self.client_state.read(cx);
        state.has_channel_permission(&self.channel_id, PERMISSION_SEND_MESSAGES)
            && state.has_channel_permission(&self.channel_id, PERMISSION_ATTACH_FILES)
    }

    pub(super) fn pick_files(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |pane, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let _ = pane.update(cx, |pane, cx| pane.add_files(paths, cx));
        })
        .detach();
    }

    pub(super) fn add_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.is_forum() {
            if self.can_attach_files(cx) {
                self.add_forum_files(paths, cx);
            }
            return;
        }
        if self.editing_message_id.is_some() || !self.can_attach_files(cx) {
            return;
        }
        let incoming: Vec<PendingFile> = paths
            .into_iter()
            .filter_map(|path| {
                let mime = post_file_mime(&path);
                if !is_accepted_chat_file_type(mime.as_deref()) {
                    return None;
                }
                let size = std::fs::metadata(&path).ok()?.len();
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_owned();
                Some(PendingFile {
                    is_image: mime
                        .as_deref()
                        .is_some_and(|mime| mime.starts_with("image/")),
                    is_video: mime
                        .as_deref()
                        .is_some_and(|mime| mime.starts_with("video/")),
                    path,
                    name,
                    size,
                    spoiler: false,
                })
            })
            .collect();
        if incoming.is_empty() {
            return;
        }
        if let Some(combined) = combine_chat_files(&self.pending_files, &incoming, |file| file.size)
        {
            self.pending_files = combined;
            self.ensure_upload_quota(cx);
            cx.notify();
        }
    }

    pub(super) fn add_pasted_files(
        &mut self,
        files: Vec<mutualzz_ui::PastedFile>,
        cx: &mut Context<Self>,
    ) {
        let resolving =
            cx.background_spawn(
                async move { crate::utils::pasted_files::resolve_pasted_files(files) },
            );
        cx.spawn(async move |pane, cx| {
            let paths = resolving.await;
            let _ = pane.update(cx, |pane, cx| pane.add_files(paths, cx));
        })
        .detach();
    }

    fn schedule_message(
        &mut self,
        content: String,
        time: chrono::DateTime<chrono::Local>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files: Vec<(PathBuf, bool)> = if self.can_attach_files(cx) {
            self.pending_files
                .iter()
                .map(|file| (file.path.clone(), file.spoiler))
                .collect()
        } else {
            Vec::new()
        };
        let request = mutualzz_client::ScheduledMessageRequest {
            content,
            scheduled_for: mutualzz_client::datetime_local::iso_string(
                time.with_timezone(&chrono::Utc),
            ),
            expression_ids: self
                .pending_stickers
                .iter()
                .map(|sticker| sticker.id.clone())
                .collect(),
            replied_to_id: self.replying_to_id.clone(),
            mention_reply: self.reply_mention,
            files,
        };
        let had_files = !request.files.is_empty();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.create_scheduled_message(&channel_id, request).await
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |pane, cx| {
            let result = task.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = pane.update(cx, |pane, cx| match result {
                    Ok(scheduled) => {
                        pane.client_state.update(cx, |state, cx| {
                            state.inbox.scheduled_messages.upsert(scheduled);
                            cx.notify();
                        });
                        if had_files {
                            query_client::invalidate(&[UPLOAD_QUOTA_QUERY], cx);
                        }
                        pane.replying_to_id = None;
                        pane.pending_stickers.clear();
                        pane.pending_files.clear();
                        pane.pending_schedule_time = None;
                        pane.composer_input
                            .update(cx, |input, cx| input.clear(window, cx));
                        crate::components::toast::show_success(
                            t_args(
                                "chat:scheduledMessages.scheduledToast",
                                &[(
                                    "time",
                                    &mutualzz_client::date_format::format_date(
                                        "ddd, MMM D · h:mm A",
                                        &time,
                                    ),
                                )],
                            ),
                            cx,
                        );
                        cx.notify();
                    }
                    Err(error) => {
                        let message = error.to_string();
                        crate::components::toast::show_error(
                            if message.is_empty() {
                                t("common:crash.title").to_owned()
                            } else {
                                message
                            },
                            cx,
                        );
                    }
                });
            });
        })
        .detach();
    }

    pub(super) fn render_schedule_banner(
        &self,
        time: chrono::DateTime<chrono::Local>,
        flat_top: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let secondary = cx.theme().typography.colors.secondary;
        paper(
            composer_surface(mutualzz_ui_core::WallpaperSurfaceRole::Card),
            cx,
        )
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .px(theme_spacing(1.5))
        .py(theme_spacing(0.75))
        .when(!flat_top, |banner| banner.rounded_t(px(COMPOSER_RADIUS)))
        .child(
            div()
                .id("schedule-banner-text")
                .flex_1()
                .cursor_pointer()
                .typography(TypographyLevel::BodyXs)
                .text_color(secondary)
                .on_click(cx.listener(|pane, _event, _window, cx| {
                    pane.schedule_picker_open = true;
                    cx.notify();
                }))
                .child(t_args(
                    "chat:scheduledMessages.schedulingBanner",
                    &[(
                        "time",
                        &mutualzz_client::date_format::format_date("MMMM D [at] h:mm A", &time),
                    )],
                )),
        )
        .child(
            Tooltip::new(
                "cancel-scheduling-tooltip",
                crate::components::tooltip::props(t("chat:scheduledMessages.cancelScheduling")),
            )
            .child(
                IconButton::new(
                    "cancel-scheduling",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(cx.listener(|pane, _event, _window, cx| {
                    pane.pending_schedule_time = None;
                    cx.notify();
                })),
            ),
        )
        .into_any_element()
    }

    pub(super) fn schedule_picker_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.schedule_picker_open {
            return None;
        }
        let set_pane = cx.weak_entity();
        let close_pane = cx.weak_entity();
        let done_pane = cx.weak_entity();
        Some(crate::components::modals::pick_time_modal::pick_time_modal(
            crate::components::modals::pick_time_modal::PickTimeModalProps {
                id: SharedString::from(format!("schedule-message-{}", self.channel_id)),
                title: t("chat:scheduledMessages.pickTitle").into(),
                confirm_label: t("chat:scheduledMessages.setTime").into(),
                initial: self.pending_schedule_time,
                show_presets: false,
                on_confirm: Rc::new(move |time, cx| {
                    let _ = set_pane.update(cx, |pane, cx| {
                        pane.pending_schedule_time = Some(time);
                        cx.notify();
                    });
                    gpui::Task::ready(true)
                }),
                on_close: Rc::new(move |_window, cx| {
                    let _ = close_pane.update(cx, |pane, cx| {
                        pane.schedule_picker_open = false;
                        cx.notify();
                    });
                }),
                on_done: Rc::new(move |cx| {
                    let _ = done_pane.update(cx, |pane, cx| {
                        pane.schedule_picker_open = false;
                        pane.focus_composer_next_frame = true;
                        cx.notify();
                    });
                }),
            },
            window,
            cx,
        ))
    }

    pub(super) fn open_plus_menu(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = chrono::Local::now();
        let mut entries = Vec::new();
        if self.can_attach_files(cx) {
            let pane = cx.weak_entity();
            entries.push(ContextMenuEntry::Item(
                ContextItem::new(
                    t("chat:scheduledMessages.uploadFile"),
                    move |_window, cx| {
                        let _ = pane.update(cx, |pane, cx| pane.pick_files(cx));
                    },
                )
                .start_icon(IconName::FileArrowUp, Weight::Fill),
            ));
        }
        let can_create_thread =
            {
                let state = self.client_state.read(cx);
                state.channels.get(&self.channel_id).is_some_and(|channel| {
                    channel.channel_type == mutualzz_protocol::ChannelType::Text
                }) && state.can_create_thread(&self.channel_id, false)
            };
        if can_create_thread {
            let parent_id = self.channel_id.clone();
            entries.push(ContextMenuEntry::Item(
                ContextItem::new(t("chat:threads.create"), move |window, cx| {
                    crate::routes::authenticated::open_create_thread(
                        parent_id.clone(),
                        None,
                        window,
                        cx,
                    )
                })
                .start_icon(IconName::ChatsCircle, Weight::Fill),
            ));
        }
        let mut schedule_items: Vec<ContextItem> = MESSAGE_SCHEDULE_PRESETS
            .iter()
            .map(|preset| {
                let preset = *preset;
                let pane = cx.weak_entity();
                ContextItem::new(
                    schedule_preset_label(preset, resolve_message_schedule_preset(preset, now)),
                    move |_window, cx| {
                        let time = resolve_message_schedule_preset(preset, chrono::Local::now());
                        let _ = pane.update(cx, |pane, cx| {
                            pane.pending_schedule_time = Some(time);
                            cx.notify();
                        });
                    },
                )
            })
            .collect();
        let custom_pane = cx.weak_entity();
        let open_custom: crate::components::context_item::ContextItemAction =
            Rc::new(move |_window, cx| {
                let _ = custom_pane.update(cx, |pane, cx| {
                    pane.schedule_picker_open = true;
                    cx.notify();
                });
            });
        let custom_action = open_custom.clone();
        schedule_items.push(ContextItem::new(
            t("chat:reminders.custom"),
            move |window, cx| custom_action(window, cx),
        ));
        let divider_index = schedule_items.len() - 1;
        entries.push(ContextMenuEntry::Submenu(
            crate::components::context_menu::ContextSubmenu {
                label: t("chat:scheduledMessages.menuTitle").into(),
                arrow: (IconName::ArrowRight, Weight::Fill),
                items: schedule_items,
                elements: Vec::new(),
                disabled: false,
                max_height: None,
                empty_text: None,
                start_icon: Some((IconName::CalendarPlus, Weight::Fill)),
                on_click: Some(open_custom),
                divider_before: Some(divider_index),
                submenus: Vec::new(),
            },
        ));
        let elevation = paper::embossed(COMPOSER_ELEVATION_EMBOSSED, COMPOSER_ELEVATION);
        self.context_menu.update(cx, |menu, cx| {
            menu.show_above(position, elevation, entries, window, cx)
        });
    }

    pub(super) fn render_upload_tray(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let surface_color = theme.colors.surface.solid();
        let info = theme.colors.info;
        let muted = theme.typography.colors.muted;
        let tiles: Vec<AnyElement> = self
            .pending_files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let preview = if file.is_image {
                    let blurred = file
                        .spoiler
                        .then(|| crate::stores::blurred_image_store::get_file(&file.path, cx))
                        .flatten();
                    paper(paper::default_props(), cx)
                        .rounded(px(UPLOAD_PREVIEW_RADIUS))
                        .size(px(UPLOAD_PREVIEW_SIZE))
                        .overflow_hidden()
                        .child(match (file.spoiler, blurred) {
                            (true, Some(blurred)) => gpui::img(blurred)
                                .rounded(px(UPLOAD_PREVIEW_RADIUS))
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover)
                                .into_any_element(),
                            (true, None) => div().size_full().into_any_element(),
                            (false, _) => {
                                crate::utils::local_image::resource_img(file.path.clone())
                                    .size_full()
                                    .object_fit(gpui::ObjectFit::Cover)
                                    .into_any_element()
                            }
                        })
                        .into_any_element()
                } else {
                    paper(
                        PaperProps {
                            elevation: paper::embossed(
                                COMPOSER_ELEVATION_EMBOSSED,
                                COMPOSER_ELEVATION,
                            ),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.5))
                    .p(theme_spacing(0.75))
                    .rounded(px(UPLOAD_PREVIEW_RADIUS))
                    .min_w(px(UPLOAD_CARD_MIN_WIDTH))
                    .max_w(px(UPLOAD_CARD_MAX_WIDTH))
                    .h_full()
                    .child(
                        div().flex_none().child(
                            Icon::new(IconName::File)
                                .size(px(UPLOAD_FILE_ICON_SIZE))
                                .color(info),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(file.name.clone()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(format_bytes(file.size)),
                            ),
                    )
                    .into_any_element()
                };
                let can_mark_spoiler = file.is_image || file.is_video;
                let small_button = |id: String, icon: Icon, color: Color| {
                    IconButton::new(
                        SharedString::from(id),
                        icon.size(px(UPLOAD_ACTION_ICON_SIZE)),
                        IconButtonProps {
                            variant: mutualzz_ui_core::Variant::Solid,
                            color: color.into(),
                            size: SizeValue::Size(Size::Sm),
                            padding: px((UPLOAD_ACTION_SIZE - SMALL_ICON_SIZE) / 2.0),
                            ..icon_button::default_props(cx)
                        },
                    )
                };
                div()
                    .relative()
                    .flex_none()
                    .child(preview)
                    .when(can_mark_spoiler, |tile| {
                        tile.child(
                            div().absolute().bottom_0().left_0().child(
                                Tooltip::new(
                                    SharedString::from(format!("upload-spoiler-tooltip-{index}")),
                                    crate::components::tooltip::props(t(
                                        "chat:composer.markAsSpoiler",
                                    )),
                                )
                                .child(
                                    small_button(
                                        format!("upload-spoiler-{index}"),
                                        Icon::new(IconName::EyeSlash).weight(Weight::Fill),
                                        if file.spoiler {
                                            Color::Warning
                                        } else {
                                            Color::Neutral
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |pane, _event, _window, cx| {
                                            if let Some(file) = pane.pending_files.get_mut(index) {
                                                file.spoiler = !file.spoiler;
                                                cx.notify();
                                            }
                                        },
                                    )),
                                ),
                            ),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right(px(UPLOAD_REMOVE_RIGHT))
                            .child(
                                Tooltip::new(
                                    SharedString::from(format!("upload-remove-tooltip-{index}")),
                                    crate::components::tooltip::props(t(
                                        "chat:composer.removeAttachment",
                                    )),
                                )
                                .child(
                                    small_button(
                                        format!("upload-remove-{index}"),
                                        Icon::new(IconName::X),
                                        Color::Danger,
                                    )
                                    .on_click(cx.listener(
                                        move |pane, _event, _window, cx| {
                                            if index < pane.pending_files.len() {
                                                pane.pending_files.remove(index);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                ),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        paper(
            composer_surface(mutualzz_ui_core::WallpaperSurfaceRole::Card),
            cx,
        )
        .flex_col()
        .px(theme_spacing(1.25))
        .pt(theme_spacing(2.5))
        .rounded_b_none()
        .rounded_t(px(COMPOSER_RADIUS))
        .child(
            div()
                .id("composer-upload-tray")
                .flex()
                .flex_row()
                .gap(theme_spacing(0.75))
                .pb(theme_spacing(1.0))
                .overflow_x_scroll()
                .border_b_1()
                .border_color(surface_color)
                .children(tiles),
        )
        .when_some(self.upload_quota_line(cx), |tray, line| {
            tray.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .py(theme_spacing(0.75))
                    .text_color(if line.over {
                        theme.colors.danger
                    } else {
                        muted
                    })
                    .child(line.text),
            )
        })
        .into_any_element()
    }
}

const SLOWMODE_TICK: std::time::Duration = std::time::Duration::from_secs(1);
const SLOWMODE_SHAKE_DURATION: std::time::Duration = std::time::Duration::from_millis(400);
const SLOWMODE_SHAKE_DISTANCE: f32 = 6.0;

fn slowmode_shake_offset_at(progress: f32) -> f32 {
    let keyframes = [
        (0.0, 0.0),
        (0.15, -SLOWMODE_SHAKE_DISTANCE),
        (0.35, SLOWMODE_SHAKE_DISTANCE),
        (0.55, -SLOWMODE_SHAKE_DISTANCE),
        (0.75, SLOWMODE_SHAKE_DISTANCE),
        (1.0, 0.0),
    ];
    let progress = progress.clamp(0.0, 1.0);
    for pair in keyframes.windows(2) {
        let (start_time, start_offset) = pair[0];
        let (end_time, end_offset) = pair[1];
        if progress <= end_time {
            let fraction = (progress - start_time) / (end_time - start_time);
            return start_offset + (end_offset - start_offset) * fraction;
        }
    }
    0.0
}

pub(super) fn composer_placeholder(channel_label: &str) -> String {
    if let Some(channel_name) = channel_label.strip_prefix("# ") {
        let channel_name = channel_name_plain(channel_name);
        if channel_name.trim().is_empty() {
            return t("chat:composer.placeholder.channelFallback");
        }
        return t_args(
            "chat:composer.placeholder.channel",
            &[("channel", &channel_name)],
        );
    }
    let conversation = channel_label.strip_prefix("@ ").unwrap_or(channel_label);
    if conversation.trim().is_empty() {
        return t("chat:composer.placeholder.dmFallback");
    }
    t_args("chat:composer.placeholder.dm", &[("name", &conversation)])
}
