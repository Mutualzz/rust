use mutualzz_ui::FocusOnMouseDown;
use std::rc::Rc;

use gpui::{AnyElement, Context, Focusable, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::ForumPostRequest;
use mutualzz_client::forums::FORUM_POST_MAX_ATTACHMENTS;
use mutualzz_client::permissions::{PERMISSION_ATTACH_FILES, PERMISSION_SEND_MESSAGES};
use mutualzz_i18n::t;
use mutualzz_protocol::FORUM_POST_MAX_TAGS;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, IconButton, IconButtonProps,
    PaperProps, StyledTypography, Tooltip, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing, with_alpha,
};

use super::MessagePane;
use super::forum_view::forum_error_message;
use super::message::chat_text_size;
use crate::components::expression::emoji_picker::PickerTab;
use crate::components::forum::forum_tags::{TagPickerProps, forum_tag_picker};
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::trigger_bounds::track_trigger_bounds;
use crate::stores::forum_queries;
use mutualzz_client::posts::format_bytes;

const COMPOSER_RADIUS: f32 = 12.0;
const TITLE_FONT_SIZE: f32 = 20.0;
const TITLE_LINE_HEIGHT: f32 = 1.4;
const CONTENT_MAX_HEIGHT_RATIO: f32 = 0.4;
const ATTACH_TILE_SIZE: f32 = 72.0;
const ATTACH_TILE_RADIUS: f32 = 10.0;
const ATTACH_TILE_ICON_SIZE: f32 = 28.0;
const ATTACH_TILE_BORDER_ALPHA: u8 = 24;
const ATTACH_TILE_BACKGROUND_ALPHA: u8 = 10;
const ATTACH_TILE_HOVER_ALPHA: u8 = 18;
const DIVIDER_ALPHA: u8 = 16;
const FILE_ICON_SIZE: f32 = 16.0;

impl MessagePane {
    fn forum_composer_can_submit(&self, cx: &Context<Self>) -> bool {
        let Some(composer) = self
            .forum
            .as_ref()
            .and_then(|forum| forum.composer.as_ref())
        else {
            return false;
        };
        let requires_tag = self
            .client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .is_some_and(|channel| channel.requires_tag());
        let has_tags =
            forum_queries::forum(&self.channel_id, cx).is_some_and(|forum| !forum.tags.is_empty());
        !composer.title_input.read(cx).text().trim().is_empty()
            && (!self.composer_input.read(cx).text().trim().is_empty()
                || !composer.files.is_empty())
            && (!(requires_tag && has_tags) || !composer.tag_ids.is_empty())
    }

    pub(super) fn submit_forum_post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.forum_composer_can_submit(cx) {
            return;
        }
        let content = self.composer_input.read(cx).text().trim().to_owned();
        let Some(composer) = self
            .forum
            .as_mut()
            .and_then(|forum| forum.composer.as_mut())
        else {
            return;
        };
        if composer.pending {
            return;
        }
        composer.pending = true;
        let request = ForumPostRequest {
            name: composer.title_input.read(cx).text().trim().to_owned(),
            content,
            applied_tag_ids: composer.tag_ids.clone(),
            files: composer
                .files
                .iter()
                .map(|file| (file.path.clone(), file.spoiler))
                .collect(),
        };
        let rest = self.rest.clone();
        let forum_id = self.channel_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.create_forum_post(&forum_id, request).await
        });
        cx.notify();
        cx.spawn_in(window, async move |pane, cx| {
            let result = task.await;
            let _ = pane.update_in(cx, |pane, window, cx| match result {
                Ok(created) => {
                    let post_id = created.thread.id.clone();
                    pane.client_state.update(cx, |state, cx| {
                        state.upsert_channel(created.thread);
                        state.set_forum_first_message(created.message);
                        cx.notify();
                    });
                    pane.close_forum_composer(cx);
                    let _ = pane.chat_view.update(cx, |chat, cx| {
                        chat.open_thread_in_panel(post_id, window, cx)
                    });
                }
                Err(error) => {
                    if let Some(composer) = pane
                        .forum
                        .as_mut()
                        .and_then(|forum| forum.composer.as_mut())
                    {
                        composer.pending = false;
                    }
                    crate::components::toast::show_error(
                        forum_error_message(&error, "chat:forum.postFailed"),
                        cx,
                    );
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn forum_file_rows(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let composer = self.forum.as_ref()?.composer.as_ref()?;
        if composer.files.is_empty() {
            return None;
        }
        let muted = cx.theme().typography.colors.muted;
        let rows: Vec<AnyElement> = composer
            .files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(icon_slot(
                        FILE_ICON_SIZE,
                        Icon::new(IconName::File).weight(Weight::Fill),
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .flex_1()
                            .min_w_0()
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
                    )
                    .child(
                        Checkbox::new(
                            SharedString::from(format!("forum-file-spoiler-{index}")),
                            CheckboxProps {
                                size: SizeValue::Size(Size::Sm),
                                checked: file.spoiler,
                                ..CheckboxProps::default()
                            },
                        )
                        .label(t("chat:forum.spoiler"))
                        .on_change({
                            let pane = cx.weak_entity();
                            move |checked, _window, cx| {
                                let _ = pane.update(cx, |pane, cx| {
                                    if let Some(file) = pane
                                        .forum
                                        .as_mut()
                                        .and_then(|forum| forum.composer.as_mut())
                                        .and_then(|composer| composer.files.get_mut(index))
                                    {
                                        file.spoiler = checked;
                                    }
                                    cx.notify();
                                });
                            }
                        }),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("forum-file-remove-{index}")),
                            Icon::new(IconName::X).weight(Weight::Bold),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Plain,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("chat:forum.removeFile"))
                        .on_click(cx.listener(
                            move |pane, _event, _window, cx| {
                                if let Some(composer) = pane
                                    .forum
                                    .as_mut()
                                    .and_then(|forum| forum.composer.as_mut())
                                    && index < composer.files.len()
                                {
                                    composer.files.remove(index);
                                }
                                cx.notify();
                            },
                        )),
                    )
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .children(rows)
                .into_any_element(),
        )
    }

    pub(super) fn forum_composer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(composer) = self
            .forum
            .as_ref()
            .and_then(|forum| forum.composer.as_ref())
        else {
            return div().into_any_element();
        };
        let title_input = composer.title_input.clone();
        let pending = composer.pending;
        let tag_ids = composer.tag_ids.clone();
        let file_count = composer.files.len();
        let emoji_trigger = self
            .forum
            .as_ref()
            .map(|forum| forum.emoji_trigger.clone())
            .unwrap_or_else(crate::components::trigger_bounds::trigger_bounds);
        let click_trigger = emoji_trigger.clone();
        let can_submit = self.forum_composer_can_submit(cx);
        let (can_attach, can_manage, requires_tag) = {
            let state = self.client_state.read(cx);
            (
                state.has_channel_permission(&self.channel_id, PERMISSION_SEND_MESSAGES)
                    && state.has_channel_permission(&self.channel_id, PERMISSION_ATTACH_FILES),
                state.can_manage_threads(&self.channel_id),
                state
                    .channels
                    .get(&self.channel_id)
                    .is_some_and(|channel| channel.requires_tag()),
            )
        };
        let tags = forum_queries::forum(&self.channel_id, cx)
            .map(|forum| forum.sorted_tags())
            .unwrap_or_default();
        let needs_tag = requires_tag && !tags.is_empty();
        let colors = cx.theme().colors;
        let text_colors = cx.theme().typography.colors;
        let file_rows = self.forum_file_rows(cx);
        let content_max_height = window.viewport_size().height * CONTENT_MAX_HEIGHT_RATIO;
        let picker_open = self.emoji_picker.is_some();

        let tag_section = (!tags.is_empty()).then(|| {
            let state = self.client_state.read(cx);
            let pane = cx.weak_entity();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_colors.secondary)
                        .child(if needs_tag {
                            t("chat:forum.tagsRequired")
                        } else {
                            t("chat:forum.tags")
                        }),
                )
                .child(forum_tag_picker(
                    TagPickerProps {
                        id_prefix: "forum-composer",
                        tags: &tags,
                        value: &tag_ids,
                        can_use_moderated: can_manage,
                        initial_value: &[],
                        max: FORUM_POST_MAX_TAGS,
                        on_change: Rc::new(move |next, _window, cx| {
                            let _ = pane.update(cx, |pane, cx| {
                                if let Some(composer) = pane
                                    .forum
                                    .as_mut()
                                    .and_then(|forum| forum.composer.as_mut())
                                {
                                    composer.tag_ids = next;
                                }
                                cx.notify();
                            });
                        }),
                    },
                    state,
                    &self.rest,
                    cx,
                ))
        });

        let attach_tile = (can_attach && file_count < FORUM_POST_MAX_ATTACHMENTS).then(|| {
            let hover_background = with_alpha(colors.neutral, ATTACH_TILE_HOVER_ALPHA);
            Tooltip::new(
                "forum-attach-tooltip",
                crate::components::tooltip::props(t("chat:forum.attachFiles")),
            )
            .child(
                div()
                    .id("forum-attach")
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(t("chat:forum.attachFiles"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(ATTACH_TILE_SIZE))
                    .rounded(px(ATTACH_TILE_RADIUS))
                    .cursor_pointer()
                    .text_color(text_colors.secondary)
                    .border_1()
                    .border_color(with_alpha(colors.neutral, ATTACH_TILE_BORDER_ALPHA))
                    .bg(with_alpha(colors.neutral, ATTACH_TILE_BACKGROUND_ALPHA))
                    .hover(move |style| style.bg(hover_background))
                    .child(icon_slot(
                        ATTACH_TILE_ICON_SIZE,
                        Icon::new(IconName::ImageSquare).weight(Weight::Fill),
                    ))
                    .on_click(cx.listener(|pane, _event, _window, cx| pane.pick_files(cx))),
            )
        });

        let title_focus_target = self.composer_input.clone();
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .rounded(px(COMPOSER_RADIUS))
        .on_key_down(
            cx.listener(move |pane, event: &gpui::KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                if keystroke.key == "escape" && !pending && !picker_open {
                    cx.stop_propagation();
                    pane.close_forum_composer(cx);
                    return;
                }
                if keystroke.key == "enter"
                    && (keystroke.modifiers.control || keystroke.modifiers.platform)
                {
                    cx.stop_propagation();
                    pane.submit_forum_post(window, cx);
                }
            }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(theme_spacing(3.0))
                .p(theme_spacing(4.0))
                .child(
                    IconButton::new(
                        "forum-composer-close",
                        Icon::new(IconName::X).weight(Weight::Bold),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            disabled: pending,
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(t("common:close"))
                    .on_click(
                        cx.listener(|pane, _event, _window, cx| pane.close_forum_composer(cx)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(theme_spacing(1.5))
                        .min_w_0()
                        .child(
                            div()
                                .w_full()
                                .text_size(px(TITLE_FONT_SIZE))
                                .line_height(px(TITLE_FONT_SIZE * TITLE_LINE_HEIGHT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(text_colors.primary)
                                .on_key_down(move |event: &gpui::KeyDownEvent, window, cx| {
                                    let keystroke = &event.keystroke;
                                    if keystroke.key == "enter"
                                        && !keystroke.modifiers.control
                                        && !keystroke.modifiers.platform
                                    {
                                        cx.stop_propagation();
                                        window.focus(&title_focus_target.focus_handle(cx), cx);
                                    }
                                })
                                .child(title_input),
                        )
                        .child(
                            div()
                                .id("forum-composer-content")
                                .w_full()
                                .max_h(content_max_height)
                                .overflow_y_scroll()
                                .text_size(px(chat_text_size(cx)))
                                .focus_on_mouse_down(self.composer_input.read(cx).focus_handle(cx))
                                .child(self.composer_input.clone()),
                        )
                        .children(file_rows),
                )
                .children(attach_tile),
        )
        .child(
            div()
                .border_t_1()
                .border_color(with_alpha(colors.neutral, DIVIDER_ALPHA)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(theme_spacing(3.0))
                .px(theme_spacing(4.0))
                .py(theme_spacing(3.0))
                .child(
                    Tooltip::new(
                        "forum-emoji-tooltip",
                        crate::components::tooltip::props(t("chat:composer.emojiPicker")),
                    )
                    .child(track_trigger_bounds(
                        &emoji_trigger,
                        IconButton::new(
                            "forum-emoji-picker",
                            Icon::new(IconName::Smiley).weight(Weight::Fill),
                            IconButtonProps {
                                variant: Variant::Plain,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("chat:composer.openEmojiPicker"))
                        .on_click(cx.listener(
                            move |pane, _event, window, cx| {
                                pane.toggle_composer_picker(
                                    PickerTab::Emoji,
                                    click_trigger.get(),
                                    window,
                                    cx,
                                );
                            },
                        )),
                    )),
                )
                .child(div().flex_1().min_w_0().children(tag_section))
                .child(
                    Button::new(
                        "forum-composer-post",
                        t("chat:forum.post"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            loading: pending,
                            disabled: !can_submit,
                            ..ButtonProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ChatsTeardrop).weight(Weight::Fill))
                    .on_click(
                        cx.listener(|pane, _event, window, cx| pane.submit_forum_post(window, cx)),
                    ),
                ),
        )
        .into_any_element()
    }
}
