use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, Entity, FontWeight, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::{ChannelIconUpdate, RestClient, rest_message};
use mutualzz_protocol::{Channel, ChannelType};
use mutualzz_ui::{ActiveTheme, Input, InputProps, InputState, StyledTypography};
use mutualzz_ui_core::{Breakpoint, TypographyLevel, breakpoint_for_width, theme_spacing};

use super::ChannelSettingsModal;
use crate::components::channel::channel_icon_field::PendingChannelIcon;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::settings::state::register_draft;
use crate::components::settings::types::SettingsDraft;
use crate::components::toast;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_select_field_owned, settings_toggle_row_with,
};
use mutualzz_client::slowmode::{SLOWMODE_OPTIONS_SECONDS, format_slowmode_duration};

const TOPIC_MIN_HEIGHT: f32 = 28.0;

pub(super) fn topic_input(
    rest: &RestClient,
    cx: &mut Context<ChannelSettingsModal>,
) -> Entity<InputState> {
    let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(atoms)
            .with_multiline(1, None)
    })
}

async fn save_channel(
    rest: RestClient,
    channel_id: String,
    mut patch: serde_json::Map<String, serde_json::Value>,
    icon: Option<PendingChannelIcon>,
) -> (Option<Channel>, anyhow::Result<Channel>) {
    let icon = match icon.map(PendingChannelIcon::into_update).transpose() {
        Ok(icon) => icon,
        Err(error) => return (None, Err(error)),
    };
    let mut uploaded = None;
    match icon {
        Some(ChannelIconUpdate::Upload(upload)) => {
            match rest.upload_channel_icon(&channel_id, upload).await {
                Ok(channel) if patch.is_empty() => return (None, Ok(channel)),
                Ok(channel) => uploaded = Some(channel),
                Err(error) => return (None, Err(error)),
            }
        }
        Some(ChannelIconUpdate::UnicodeEmoji(emoji)) => {
            patch.insert("iconEmojiId".to_owned(), serde_json::Value::Null);
            patch.insert("iconEmojiName".to_owned(), emoji.into());
        }
        Some(ChannelIconUpdate::CustomEmoji(emoji_id)) => {
            patch.insert("iconEmojiId".to_owned(), emoji_id.into());
            patch.insert("iconEmojiName".to_owned(), serde_json::Value::Null);
        }
        Some(ChannelIconUpdate::Remove) => {
            patch.insert("removeIcon".to_owned(), true.into());
        }
        None => {}
    }
    let result = rest
        .update_channel(&channel_id, &serde_json::Value::Object(patch))
        .await;
    (uploaded, result)
}

impl ChannelSettingsModal {
    fn overview_dirty(&self, cx: &App) -> bool {
        self.name.read(cx).text() != self.base_name
            || self.topic.read(cx).text() != self.base_topic
            || self.rate_limit_draft != self.base_rate_limit
            || self.icon_field.read(cx).is_dirty(cx)
    }

    pub(super) fn reset_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.base_name.clone();
        let topic = self.base_topic.clone();
        self.rate_limit_draft = self.base_rate_limit;
        self.icon_field.update(cx, |field, cx| field.reset(cx));
        self.name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.topic
            .update(cx, |input, cx| input.set_content(topic, window, cx));
        cx.notify();
    }

    fn save_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving_overview {
            return;
        }
        let name = self.name.read(cx).text().to_owned();
        let topic = self.topic.read(cx).text().to_owned();
        let mut patch = serde_json::Map::new();
        if name != self.base_name {
            patch.insert("name".to_owned(), serde_json::Value::String(name));
        }
        if topic != self.base_topic {
            patch.insert("topic".to_owned(), serde_json::Value::String(topic));
        }
        if self.rate_limit_draft != self.base_rate_limit {
            patch.insert(
                "rateLimitPerUser".to_owned(),
                serde_json::Value::from(self.rate_limit_draft),
            );
        }
        let icon = self.icon_field.read(cx).pending(cx);
        if patch.is_empty() && icon.is_none() {
            return;
        }
        self.saving_overview = true;
        self.icon_field
            .update(cx, |field, cx| field.set_disabled(true, cx));
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            Ok(save_channel(rest, channel_id, patch, icon).await)
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.saving_overview = false;
                    modal
                        .icon_field
                        .update(cx, |field, cx| field.set_disabled(false, cx));
                    let (uploaded, result) = match result {
                        Ok(saved) => saved,
                        Err(error) => (None, Err(error)),
                    };
                    if let Some(channel) = uploaded {
                        modal.icon_field.update(cx, |field, cx| field.reset(cx));
                        modal.client_state.update(cx, |state, cx| {
                            state.upsert_channel(channel);
                            cx.notify();
                        });
                    }
                    match result {
                        Ok(channel) => {
                            modal.base_name = channel.name.clone().unwrap_or_default();
                            modal.base_topic = channel.topic.clone().unwrap_or_default();
                            modal.base_rate_limit = channel.rate_limit_seconds();
                            modal.client_state.update(cx, |state, cx| {
                                state.upsert_channel(channel);
                                cx.notify();
                            });
                            modal.reset_overview(window, cx);
                        }
                        Err(error) => toast::show_error(rest_message(&error), cx),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn update_nsfw(&mut self, nsfw: bool, cx: &mut Context<Self>) {
        if self.updating_nsfw {
            return;
        }
        self.updating_nsfw = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_channel(&channel_id, &serde_json::json!({ "nsfw": nsfw }))
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.updating_nsfw = false;
                match result {
                    Ok(channel) => modal.client_state.update(cx, |state, cx| {
                        state.upsert_channel(channel);
                        cx.notify();
                    }),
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
        })
        .detach();
    }

    fn nsfw_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.client_state.read(cx);
        let channel = state.channels.get(&self.channel_id);
        let marked = channel.is_some_and(|channel| channel.nsfw == Some(true));
        let locked_by_staff = channel.is_some_and(|channel| channel.nsfw_locked_by_staff());
        let can_mark = marked || state.nsfw_enabled;
        let modal = cx.weak_entity();
        settings_section(
            "",
            vec![
                settings_toggle_row_with(
                    "channel-settings-nsfw",
                    ToggleRowProps {
                        title: t("space:nsfwSetting.channelTitle").into(),
                        description: Some(if locked_by_staff {
                            t("space:nsfwSetting.lockedByStaff").into()
                        } else if can_mark {
                            t("space:nsfwSetting.channelDescription").into()
                        } else {
                            t("space:nsfwSetting.needsNsfw").into()
                        }),
                        checked: marked,
                        disabled: self.updating_nsfw || !can_mark || locked_by_staff,
                        before_switch: None,
                        description_danger: None,
                    },
                    move |checked, _window, cx| {
                        let _ = modal.update(cx, |modal, cx| modal.update_nsfw(checked, cx));
                    },
                    cx,
                )
                .into_any_element(),
            ],
            cx,
        )
        .into_any_element()
    }

    fn slowmode_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_forum = self.channel(cx).is_some_and(|channel| channel.is_forum());
        let modal = cx.weak_entity();
        let options = SLOWMODE_OPTIONS_SECONDS
            .iter()
            .map(|seconds| {
                let label = if *seconds == 0 {
                    t("space:channels.slowmodeOff")
                } else {
                    format_slowmode_duration(*seconds)
                };
                (seconds.to_string(), label.into())
            })
            .collect();
        settings_select_field_owned(
            "channel-settings-slowmode",
            &t("space:channels.slowmode"),
            Some(&if is_forum {
                t("space:forum.postCreationSlowmodeHint")
            } else {
                t("space:channels.slowmodeHint")
            }),
            self.rate_limit_draft.to_string(),
            options,
            move |value, _window, cx| {
                let Ok(seconds) = value.parse::<u32>() else {
                    return;
                };
                let _ = modal.update(cx, |modal, cx| {
                    modal.rate_limit_draft = seconds;
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element()
    }

    pub(super) fn overview_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_category = self
            .channel(cx)
            .is_some_and(|channel| channel.channel_type == ChannelType::Category);
        let is_forum = self.channel(cx).is_some_and(|channel| channel.is_forum());
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let label_level = if breakpoint == Breakpoint::Xs {
            TypographyLevel::BodySm
        } else {
            TypographyLevel::BodyMd
        };
        let muted = cx.theme().typography.colors.muted;
        let dirty = self.overview_dirty(cx);
        let name_field = input_with_label(
            InputWithLabelProps {
                id: "channel-settings-name".into(),
                label: if is_category {
                    t("space:channels.createCategory.name").into()
                } else {
                    t("space:channels.create.name").into()
                },
                description: None,
                required: true,
                api_error: None,
                disabled: false,
                end_decorator: self.name_addons.picker_element(),
            },
            &self.name,
            window,
            cx,
        );
        let topic_section = (!is_category).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(label_level)
                        .font_weight(FontWeight::MEDIUM)
                        .child(if is_forum {
                            t("space:forum.guidelines")
                        } else {
                            t("space:channels.topic")
                        }),
                )
                .child(
                    Input::new(
                        "channel-settings-topic",
                        &self.topic,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .min_height(theme_spacing(TOPIC_MIN_HEIGHT))
                    .align_start()
                    .when_some(self.topic_addons.picker_element(), |input, picker| {
                        input.end_decorator(picker)
                    }),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(if is_forum {
                            t("space:forum.guidelinesHint")
                        } else {
                            t("space:channels.topicHint")
                        }),
                )
                .into_any_element()
        });
        if dirty {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.saving_overview,
                    can_save: !self.name.read(cx).text().trim().is_empty(),
                    on_save: Rc::new(move |window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_overview(window, cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_overview(window, cx));
                    }),
                },
                cx,
            );
        }
        let slowmode_field = (!is_category).then(|| self.slowmode_field(cx));
        let rows = std::iter::once(name_field)
            .chain(std::iter::once(self.icon_field.clone().into_any_element()))
            .chain(topic_section)
            .chain(slowmode_field)
            .collect();
        let nsfw_section = (!is_category).then(|| self.nsfw_section(cx));
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(settings_section("", rows, cx))
            .children(nsfw_section)
            .into_any_element()
    }
}
