use std::rc::Rc;

use gpui::{AnyElement, Context, Entity, FontWeight, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::forums::{
    ForumReactionValue, ForumSettingsDraft, ForumSettingsTag, forum_settings_draft,
    forum_settings_patch, forum_settings_tags_valid,
};
use mutualzz_client::slowmode::{SLOWMODE_OPTIONS_SECONDS, format_slowmode_duration};
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::{
    EXPRESSION_TYPE_EMOJI, FORUM_MAX_TAGS, FORUM_TAG_NAME_MAX_LENGTH, ForumLayout, ForumSortOrder,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent, Popover, PopoverPlacement, PopoverProps, StyledTypography, Switch,
    SwitchProps, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::ChannelSettingsModal;
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::components::settings::state::register_draft;
use crate::components::settings::types::SettingsDraft;
use crate::components::toast;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_select_field_owned, settings_toggle_row_with,
};
use crate::stores::forum_queries;
use crate::utils::emojis::{unified_for, unified_to_emoji};

const TAG_EMOJI_SIZE: f32 = 20.0;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum ForumEmojiTarget {
    Tag(String),
    DefaultReaction,
}

pub(super) struct ForumSettingsState {
    pub base: ForumSettingsDraft,
    pub draft: ForumSettingsDraft,
    pub tag_inputs: Vec<(String, Entity<InputState>, gpui::Subscription)>,
    pub emoji_picker: Option<(ForumEmojiTarget, Entity<EmojiPicker>, gpui::Subscription)>,
    pub saving: bool,
    pub new_tag_counter: usize,
}

impl ForumSettingsState {
    pub fn new() -> Self {
        Self {
            base: ForumSettingsDraft::default(),
            draft: ForumSettingsDraft::default(),
            tag_inputs: Vec::new(),
            emoji_picker: None,
            saving: false,
            new_tag_counter: 0,
        }
    }
}

impl ChannelSettingsModal {
    fn forum_server_draft(&self, cx: &gpui::App) -> ForumSettingsDraft {
        let require_tag = self
            .channel(cx)
            .is_some_and(|channel| channel.requires_tag());
        forum_settings_draft(
            forum_queries::forum(&self.channel_id, cx).as_ref(),
            require_tag,
        )
    }

    fn current_forum_draft(&self, cx: &gpui::App) -> ForumSettingsDraft {
        let mut draft = self.forum_settings.draft.clone();
        for tag in &mut draft.tags {
            if let Some((_key, input, _subscription)) = self
                .forum_settings
                .tag_inputs
                .iter()
                .find(|(key, _input, _subscription)| *key == tag.key)
            {
                tag.name = input.read(cx).text().to_owned();
            }
        }
        draft
    }

    fn tag_input(
        &self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<InputState>, gpui::Subscription) {
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("space:forum.tagName"))
                .with_max_length(FORUM_TAG_NAME_MAX_LENGTH)
        });
        let content = name.to_owned();
        input.update(cx, |input, cx| input.set_content(content, window, cx));
        let subscription = cx.subscribe(&input, |_modal, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        (input, subscription)
    }

    pub(super) fn open_forum_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        forum_queries::ensure_forum(&self.rest, &self.channel_id, cx);
        self.forum_settings.base = self.forum_server_draft(cx);
        self.reset_forum_settings(window, cx);
    }

    fn reset_forum_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.forum_settings.base.clone();
        let tag_inputs = base
            .tags
            .iter()
            .map(|tag| {
                let (input, subscription) = self.tag_input(&tag.name, window, cx);
                (tag.key.clone(), input, subscription)
            })
            .collect();
        self.forum_settings.tag_inputs = tag_inputs;
        self.forum_settings.draft = base;
        self.forum_settings.emoji_picker = None;
        cx.notify();
    }

    fn save_forum_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.forum_settings.saving {
            return;
        }
        let draft = self.current_forum_draft(cx);
        let patch = forum_settings_patch(&draft);
        self.forum_settings.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.update_forum(&channel_id, &patch).await },
            );
        let window_handle = window.window_handle();
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.forum_settings.saving = false;
                    match result {
                        Ok(updated) => {
                            modal.forum_settings.base =
                                forum_settings_draft(Some(&updated), draft.require_tag);
                            forum_queries::store_forum(updated, cx);
                            modal.reset_forum_settings(window, cx);
                        }
                        Err(error) => toast::show_error(
                            mutualzz_client::format_rest_error(
                                &error,
                                &t("space:profile.genericError"),
                            ),
                            cx,
                        ),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn set_forum_emoji(
        &mut self,
        target: &ForumEmojiTarget,
        value: ForumReactionValue,
        cx: &mut Context<Self>,
    ) {
        match target {
            ForumEmojiTarget::DefaultReaction => {
                self.forum_settings.draft.default_reaction = Some(value);
            }
            ForumEmojiTarget::Tag(key) => {
                if let Some(tag) = self
                    .forum_settings
                    .draft
                    .tags
                    .iter_mut()
                    .find(|tag| &tag.key == key)
                {
                    tag.emoji_id = value.emoji_id;
                    tag.emoji_name = value.emoji_name;
                }
            }
        }
        self.forum_settings.emoji_picker = None;
        cx.notify();
    }

    fn open_forum_emoji_picker(
        &mut self,
        target: ForumEmojiTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let picker = cx.new(|cx| {
            EmojiPicker::new(PickerTab::Emoji, window, cx)
                .emoji_only()
                .with_custom_emojis(rest, client_state, None, cx)
                .with_custom_emoji_filter(Rc::new(move |expression, _state| {
                    expression.expression_type == EXPRESSION_TYPE_EMOJI
                        && expression.space_id.as_deref() == Some(space_id.as_str())
                }))
        });
        let event_target = target.clone();
        let subscription = cx.subscribe(
            &picker,
            move |modal, _picker, event: &EmojiPickerEvent, cx| match event {
                EmojiPickerEvent::Selected { emoji, tone } => modal.set_forum_emoji(
                    &event_target,
                    ForumReactionValue {
                        emoji_id: None,
                        emoji_name: Some(unified_to_emoji(unified_for(emoji, *tone))),
                    },
                    cx,
                ),
                EmojiPickerEvent::SelectedCustom(expression) => modal.set_forum_emoji(
                    &event_target,
                    ForumReactionValue {
                        emoji_id: Some(expression.id.clone()),
                        emoji_name: None,
                    },
                    cx,
                ),
                EmojiPickerEvent::Dismissed => {
                    modal.forum_settings.emoji_picker = None;
                    cx.notify();
                }
                _ => {}
            },
        );
        self.forum_settings.emoji_picker = Some((target, picker, subscription));
        cx.notify();
    }

    fn forum_emoji_picker(
        &self,
        id: &str,
        target: ForumEmojiTarget,
        label: String,
        value: Option<&ForumReactionValue>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_value =
            value.is_some_and(|value| value.emoji_id.is_some() || value.emoji_name.is_some());
        let picker_content = self
            .forum_settings
            .emoji_picker
            .as_ref()
            .filter(|(open_target, _picker, _subscription)| *open_target == target)
            .map(|(_target, picker, _subscription)| picker.clone());
        let emoji = value.and_then(|value| {
            let state = self.client_state.read(cx);
            forum_tag_emoji(
                value.emoji_id.as_deref(),
                value.emoji_name.as_deref(),
                TAG_EMOJI_SIZE,
                state,
                &self.rest,
            )
        });
        let props = IconButtonProps {
            variant: Variant::Plain,
            color: if has_value {
                Color::Primary.into()
            } else {
                icon_button::default_props(cx).color
            },
            ..icon_button::default_props(cx)
        };
        let trigger_id = SharedString::from(format!("{id}-trigger"));
        let trigger = match emoji.filter(|_emoji| has_value) {
            Some(emoji) => IconButton::with_content(trigger_id, emoji, props),
            None => IconButton::new(
                trigger_id,
                Icon::new(IconName::Smiley).weight(Weight::Fill),
                props,
            ),
        }
        .aria_label(label.clone());
        let modal = cx.weak_entity();
        Popover::new(
            SharedString::from(format!("{id}-popover")),
            PopoverProps {
                placement: Some(PopoverPlacement::Left),
                ..PopoverProps::default()
            },
        )
        .trigger(
            Tooltip::new(
                SharedString::from(format!("{id}-tooltip")),
                crate::components::tooltip::props(label),
            )
            .child(trigger),
        )
        .open(picker_content.is_some())
        .on_open_change(move |open, window, cx| {
            let target = target.clone();
            let _ = modal.update(cx, |modal, cx| {
                if open {
                    modal.open_forum_emoji_picker(target, window, cx);
                } else {
                    modal.forum_settings.emoji_picker = None;
                    cx.notify();
                }
            });
        })
        .children(picker_content)
        .into_any_element()
    }

    fn forum_tag_row(&self, tag: &ForumSettingsTag, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let key = tag.key.clone();
        let input = self
            .forum_settings
            .tag_inputs
            .iter()
            .find(|(input_key, _input, _subscription)| *input_key == tag.key)
            .map(|(_key, input, _subscription)| input.clone());
        let emoji_value = ForumReactionValue {
            emoji_id: tag.emoji_id.clone(),
            emoji_name: tag.emoji_name.clone(),
        };
        let moderated_modal = cx.weak_entity();
        let moderated_key = key.clone();
        let remove_key = key.clone();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .child(self.forum_emoji_picker(
                &format!("forum-tag-emoji-{key}"),
                ForumEmojiTarget::Tag(key.clone()),
                t("space:forum.tagEmoji"),
                Some(&emoji_value),
                cx,
            ))
            .children(input.map(|input| {
                div().flex_1().min_w_0().child(Input::new(
                    SharedString::from(format!("forum-tag-name-{key}")),
                    &input,
                    InputProps {
                        size: SizeValue::Size(Size::Sm),
                        full_width: true,
                        ..InputProps::default()
                    },
                ))
            }))
            .child(
                Tooltip::new(
                    SharedString::from(format!("forum-tag-moderated-tooltip-{key}")),
                    crate::components::tooltip::props(t("space:forum.moderatedHint")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .whitespace_nowrap()
                                .child(t("space:forum.moderated")),
                        )
                        .child(
                            Switch::new(
                                SharedString::from(format!("forum-tag-moderated-{key}")),
                                SwitchProps {
                                    checked: tag.moderated,
                                    ..SwitchProps::default()
                                },
                            )
                            .on_change(move |checked, _window, cx| {
                                let moderated_key = moderated_key.clone();
                                let _ = moderated_modal.update(cx, |modal, cx| {
                                    if let Some(tag) = modal
                                        .forum_settings
                                        .draft
                                        .tags
                                        .iter_mut()
                                        .find(|tag| tag.key == moderated_key)
                                    {
                                        tag.moderated = checked;
                                    }
                                    cx.notify();
                                });
                            }),
                        ),
                ),
            )
            .child(
                Tooltip::new(
                    SharedString::from(format!("forum-tag-remove-tooltip-{key}")),
                    crate::components::tooltip::props(t("space:forum.removeTag")),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("forum-tag-remove-{key}")),
                        Icon::new(IconName::Trash).weight(Weight::Fill),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Danger.into(),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(t("space:forum.removeTag"))
                    .on_click(cx.listener(
                        move |modal, _event, _window, cx| {
                            modal
                                .forum_settings
                                .draft
                                .tags
                                .retain(|tag| tag.key != remove_key);
                            modal
                                .forum_settings
                                .tag_inputs
                                .retain(|(key, _input, _subscription)| *key != remove_key);
                            cx.notify();
                        },
                    )),
                ),
            )
            .into_any_element()
    }

    fn forum_select(
        id: &'static str,
        title: String,
        description: Option<String>,
        value: String,
        options: Vec<(String, SharedString)>,
        on_change: impl Fn(&mut ForumSettingsDraft, &str) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let modal = cx.weak_entity();
        settings_select_field_owned(
            id,
            &title,
            description.as_deref(),
            value,
            options,
            move |value, _window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    on_change(&mut modal.forum_settings.draft, &value);
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element()
    }

    pub(super) fn forum_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let server_draft = forum_settings_draft(
            forum_queries::forum(&self.channel_id, cx).as_ref(),
            self.forum_settings.base.require_tag,
        );
        if !self.forum_settings.saving && server_draft != self.forum_settings.base {
            self.forum_settings.base = server_draft;
            self.reset_forum_settings(window, cx);
        }
        let is_loading = forum_queries::forum(&self.channel_id, cx).is_none();
        let current = self.current_forum_draft(cx);
        let dirty = current != self.forum_settings.base;
        if dirty {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.forum_settings.saving,
                    can_save: forum_settings_tags_valid(&current.tags) && !is_loading,
                    on_save: Rc::new(move |window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_forum_settings(window, cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ =
                            reset.update(cx, |modal, cx| modal.reset_forum_settings(window, cx));
                    }),
                },
                cx,
            );
        }
        let muted = cx.theme().typography.colors.muted;
        let tag_rows: Vec<AnyElement> = self
            .forum_settings
            .draft
            .tags
            .clone()
            .iter()
            .map(|tag| self.forum_tag_row(tag, cx))
            .collect();
        let add_tag = (self.forum_settings.draft.tags.len() < FORUM_MAX_TAGS).then(|| {
            Button::new(
                "forum-add-tag",
                t("space:forum.addTag"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
            .on_click(cx.listener(|modal, _event, window, cx| {
                modal.forum_settings.new_tag_counter += 1;
                let key = format!("new-{}", modal.forum_settings.new_tag_counter);
                let (input, subscription) = modal.tag_input("", window, cx);
                modal
                    .forum_settings
                    .tag_inputs
                    .push((key.clone(), input, subscription));
                modal.forum_settings.draft.tags.push(ForumSettingsTag {
                    key,
                    id: None,
                    name: String::new(),
                    emoji_id: None,
                    emoji_name: None,
                    moderated: false,
                });
                cx.notify();
            }))
        });
        let tags_block = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:forum.tags")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t_count("space:forum.tagsHint", FORUM_MAX_TAGS as i64, &[])),
                    ),
            )
            .children(tag_rows)
            .children(add_tag.map(|button| div().flex().child(button)))
            .into_any_element();
        let require_modal = cx.weak_entity();
        let require_tag = settings_toggle_row_with(
            "forum-require-tag",
            ToggleRowProps {
                title: t("space:forum.requireTag").into(),
                description: Some(t("space:forum.requireTagHint").into()),
                checked: self.forum_settings.draft.require_tag,
                disabled: false,
                before_switch: None,
                description_danger: None,
            },
            move |checked, _window, cx| {
                let _ = require_modal.update(cx, |modal, cx| {
                    modal.forum_settings.draft.require_tag = checked;
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element();

        let default_reaction = self.forum_settings.draft.default_reaction.clone();
        let clear_reaction = default_reaction.is_some().then(|| {
            Tooltip::new(
                "forum-clear-reaction-tooltip",
                crate::components::tooltip::props(t("space:forum.clearDefaultReaction")),
            )
            .child(
                IconButton::new(
                    "forum-clear-reaction",
                    Icon::new(IconName::X).weight(Weight::Bold),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("space:forum.clearDefaultReaction"))
                .on_click(cx.listener(|modal, _event, _window, cx| {
                    modal.forum_settings.draft.default_reaction = None;
                    cx.notify();
                })),
            )
        });
        let reaction_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:forum.defaultReaction")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("space:forum.defaultReactionHint")),
                    ),
            )
            .child(self.forum_emoji_picker(
                "forum-default-reaction",
                ForumEmojiTarget::DefaultReaction,
                t("space:forum.defaultReaction"),
                default_reaction.as_ref(),
                cx,
            ))
            .children(clear_reaction)
            .into_any_element();
        let draft = &self.forum_settings.draft;
        let sort_value = u8::from(draft.default_sort_order).to_string();
        let layout_value = u8::from(draft.default_layout).to_string();
        let slowmode_value = draft.default_thread_rate_limit_per_user.to_string();
        let sort_select = Self::forum_select(
            "forum-default-sort",
            t("space:forum.defaultSort"),
            None,
            sort_value,
            vec![
                (
                    u8::from(ForumSortOrder::LatestActivity).to_string(),
                    t("chat:forum.sortLatestActivity").into(),
                ),
                (
                    u8::from(ForumSortOrder::CreationDate).to_string(),
                    t("chat:forum.sortCreationDate").into(),
                ),
            ],
            |draft, value| {
                if let Ok(value) = value.parse::<u8>() {
                    draft.default_sort_order = ForumSortOrder::from(value);
                }
            },
            cx,
        );
        let layout_select = Self::forum_select(
            "forum-default-layout",
            t("space:forum.defaultLayout"),
            Some(t("space:forum.defaultLayoutHint")),
            layout_value,
            vec![
                (
                    u8::from(ForumLayout::List).to_string(),
                    t("chat:forum.layoutList").into(),
                ),
                (
                    u8::from(ForumLayout::Gallery).to_string(),
                    t("chat:forum.layoutGallery").into(),
                ),
            ],
            |draft, value| {
                if let Ok(value) = value.parse::<u8>() {
                    draft.default_layout = ForumLayout::from(value);
                }
            },
            cx,
        );
        let slowmode_options = SLOWMODE_OPTIONS_SECONDS
            .iter()
            .map(|seconds| {
                let label = if *seconds == 0 {
                    t("space:channels.slowmodeOff")
                } else {
                    format_slowmode_duration(*seconds)
                };
                (seconds.to_string(), SharedString::from(label))
            })
            .collect();
        let slowmode_select = Self::forum_select(
            "forum-default-slowmode",
            t("space:forum.defaultPostSlowmode"),
            Some(t("space:forum.defaultPostSlowmodeHint")),
            slowmode_value,
            slowmode_options,
            |draft, value| {
                if let Ok(seconds) = value.parse::<u32>() {
                    draft.default_thread_rate_limit_per_user = seconds;
                }
            },
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(settings_section("", vec![tags_block, require_tag], cx))
            .child(settings_section(
                "",
                vec![reaction_row, sort_select, layout_select, slowmode_select],
                cx,
            ))
            .into_any_element()
    }
}
