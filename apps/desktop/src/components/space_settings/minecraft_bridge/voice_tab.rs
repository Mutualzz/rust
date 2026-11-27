use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::bridges::SpaceBridgeDetail;
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};

use super::MinecraftBridgeSettings;
use super::parts::outlined_card;

const CARD_TITLE_SIZE: f32 = 18.0;
const FIELD_LABEL_WEIGHT: f32 = 500.0;
pub(super) const DEFAULT_VOICE_ROOM: &str = "default";

fn card_title(text: String) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyMd)
        .text_size(px(CARD_TITLE_SIZE))
        .font_weight(FontWeight::BOLD)
        .child(text)
        .into_any_element()
}

impl MinecraftBridgeSettings {
    fn voice_room_name(&self, cx: &Context<Self>) -> String {
        Some(self.room_input.read(cx).text().trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| DEFAULT_VOICE_ROOM.to_owned())
    }

    pub(super) fn sync_voice_form(
        &mut self,
        detail: Option<&SpaceBridgeDetail>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.voice_input_source.as_deref() != Some(self.bind_server_id.as_str()) {
            let value = self.bind_server_id.clone();
            self.voice_server_input
                .update(cx, |input, cx| input.set_content(value.clone(), window, cx));
            self.voice_input_source = Some(value);
        }
        let Some(detail) = detail else {
            return;
        };
        let placeholder = detail
            .known_server_ids()
            .into_iter()
            .next()
            .unwrap_or_else(|| t("settings:minecraftBridge.serverIdPlaceholder"));
        if self.voice_placeholder.as_deref() != Some(placeholder.as_str()) {
            let next = placeholder.clone();
            self.voice_server_input
                .update(cx, |input, cx| input.set_placeholder(Some(next.into()), cx));
            self.voice_placeholder = Some(placeholder);
        }
        let room = self.voice_room_name(cx);
        let source = (
            self.bind_server_id.clone(),
            room.clone(),
            detail.bridge.id.clone(),
            detail.voice_bindings.len(),
        );
        if self.voice_form_source.as_ref() == Some(&source) {
            return;
        }
        self.voice_form_source = Some(source);
        let binding = detail
            .voice_bindings
            .iter()
            .find(|binding| binding.server_id == self.bind_server_id && binding.name == room);
        self.voice_space_id = binding
            .map(|binding| binding.space_id.clone())
            .unwrap_or_default();
        self.voice_channel_id = binding
            .map(|binding| binding.channel_id.clone())
            .unwrap_or_default();
    }

    fn save_voice_binding(&mut self, cx: &mut Context<Self>) {
        self.binding_voice = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let server_id = self.bind_server_id.trim().to_owned();
        let name = self.voice_room_name(cx);
        let voice_space_id = self.voice_space_id.trim().to_owned();
        let channel_id = self.voice_channel_id.trim().to_owned();
        self.run_mutation(
            async move {
                rest.bind_bridge_voice(&space_id, &server_id, &name, &voice_space_id, &channel_id)
                    .await
            },
            |settings, result, cx| {
                settings.binding_voice = false;
                match result {
                    Ok(()) => {
                        settings.error = None;
                        settings.invalidate_space_bridge(cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn unbind_voice(&mut self, binding_id: String, cx: &mut Context<Self>) {
        self.unbinding_voice = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unbind_bridge_voice(&space_id, &binding_id).await },
            |settings, result, cx| {
                settings.unbinding_voice = false;
                match result {
                    Ok(()) => {
                        settings.error = None;
                        settings.voice_space_id.clear();
                        settings.voice_channel_id.clear();
                        settings.invalidate_space_bridge(cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn voice_bindings(&self, detail: &SpaceBridgeDetail, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = detail
            .voice_bindings
            .iter()
            .map(|binding| {
                let state = self.client_state.read(cx);
                let space_name = state
                    .spaces
                    .iter()
                    .find(|space| space.id == binding.space_id)
                    .map(|space| space.name.clone())
                    .unwrap_or_else(|| binding.space_id.clone());
                let channel_name = state
                    .channels
                    .get(&binding.channel_id)
                    .and_then(|channel| channel.name.clone())
                    .unwrap_or_else(|| binding.channel_id.clone());
                let binding_id = binding.id.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(1.5))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .typography(TypographyLevel::BodyMd)
                            .child(t_args(
                                "settings:minecraftBridge.voiceConnectedNamed",
                                &[
                                    ("server", &detail.server_label(&binding.server_id)),
                                    ("name", &binding.name),
                                    ("channel", &channel_name),
                                    ("space", &space_name),
                                ],
                            )),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("voice-unbind-{}", binding.id)),
                            t("settings:minecraftBridge.unbind"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                color: Color::Danger.into(),
                                disabled: self.unbinding_voice,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.unbind_voice(binding_id.clone(), cx)
                            },
                        )),
                    )
                    .into_any_element()
            })
            .collect();
        outlined_card(cx)
            .gap(theme_spacing(1.5))
            .py(theme_spacing(2.5))
            .px(theme_spacing(4.0))
            .child(card_title(t(
                "settings:minecraftBridge.voiceConnectedTitle",
            )))
            .children(rows)
            .into_any_element()
    }

    fn field_label(text: String) -> AnyElement {
        div()
            .typography(TypographyLevel::BodyMd)
            .font_weight(FontWeight(FIELD_LABEL_WEIGHT))
            .child(text)
            .into_any_element()
    }

    pub(super) fn voice_tab(
        &mut self,
        detail: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let has_voice = !detail.voice_bindings.is_empty();
        let bindings = has_voice.then(|| self.voice_bindings(detail, cx));
        let state = self.client_state.read(cx);
        let spaces: Vec<SelectOption> = state
            .positioned_spaces()
            .into_iter()
            .map(|space| SelectOption {
                value: space.id.clone().into(),
                label: space.name.clone().into(),
                variant: None,
                content: None,
            })
            .collect();
        let mut channels: Vec<_> = if self.voice_space_id.is_empty() {
            Vec::new()
        } else {
            state
                .channels_in_space(&self.voice_space_id)
                .into_iter()
                .filter(|channel| channel.channel_type == ChannelType::Voice)
                .collect()
        };
        channels.sort_by_key(|channel| channel.position);
        let channel_options: Vec<SelectOption> = channels
            .iter()
            .map(|channel| SelectOption {
                value: channel.id.clone().into(),
                label: channel
                    .name
                    .clone()
                    .unwrap_or_else(|| channel.id.clone())
                    .into(),
                variant: None,
                content: None,
            })
            .collect();
        let disabled = self.binding_voice
            || self.bind_server_id.trim().is_empty()
            || self.voice_space_id.trim().is_empty()
            || self.voice_channel_id.trim().is_empty();
        let muted_line = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(text)
                .into_any_element()
        };
        let space_control: AnyElement = if spaces.is_empty() {
            muted_line(t("settings:minecraftBridge.voiceNoSpaces"))
        } else {
            Select::new(
                "voice-space-select",
                SelectProps::default(),
                spaces,
                Some(self.voice_space_id.clone().into())
                    .filter(|value: &SharedString| !value.is_empty()),
            )
            .placeholder(t("settings:minecraftBridge.voiceSpacePlaceholder"))
            .on_change({
                let weak = cx.weak_entity();
                move |value, _window, cx| {
                    let _ = weak.update(cx, |settings, cx| {
                        settings.voice_space_id = value.to_string();
                        settings.voice_channel_id.clear();
                        cx.notify();
                    });
                }
            })
            .into_any_element()
        };
        let channel_control: AnyElement = if self.voice_space_id.is_empty() {
            muted_line(t("settings:minecraftBridge.voicePickSpaceFirst"))
        } else if channel_options.is_empty() {
            muted_line(t("settings:minecraftBridge.voiceNoChannels"))
        } else {
            Select::new(
                "voice-channel-select",
                SelectProps::default(),
                channel_options,
                Some(self.voice_channel_id.clone().into())
                    .filter(|value: &SharedString| !value.is_empty()),
            )
            .placeholder(t("settings:minecraftBridge.voiceChannelPlaceholder"))
            .on_change({
                let weak = cx.weak_entity();
                move |value, _window, cx| {
                    let _ = weak.update(cx, |settings, cx| {
                        settings.voice_channel_id = value.to_string();
                        cx.notify();
                    });
                }
            })
            .into_any_element()
        };
        let server_field = input_with_label(
            InputWithLabelProps {
                id: "voice-server-id".into(),
                label: t("settings:minecraftBridge.serverId").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.voice_server_input,
            window,
            cx,
        );
        let room_field = input_with_label(
            InputWithLabelProps {
                id: "voice-room-name".into(),
                label: t("settings:minecraftBridge.voiceRoomName").into(),
                description: Some(t("settings:minecraftBridge.voiceRoomNameHint").into()),
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.room_input,
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .children(bindings)
            .child(
                outlined_card(cx)
                    .gap(theme_spacing(2.0))
                    .py(theme_spacing(2.5))
                    .px(theme_spacing(4.0))
                    .child(card_title(t("settings:minecraftBridge.voiceBindTitle")))
                    .child(muted_line(t("settings:minecraftBridge.voiceBindHint")))
                    .child(server_field)
                    .child(room_field)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .w_full()
                            .child(Self::field_label(t("settings:minecraftBridge.voiceSpace")))
                            .child(space_control),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .w_full()
                            .child(Self::field_label(t(
                                "settings:minecraftBridge.voiceChannel",
                            )))
                            .child(channel_control),
                    )
                    .child(
                        div().flex().flex_row().child(
                            Button::new(
                                "voice-save-binding",
                                if self.binding_voice {
                                    t("settings:minecraftBridge.saving")
                                } else if has_voice {
                                    t("settings:minecraftBridge.updateBinding")
                                } else {
                                    t("settings:minecraftBridge.saveBinding")
                                },
                                ButtonProps {
                                    disabled,
                                    ..button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                |settings, _event, _window, cx| settings.save_voice_binding(cx),
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }
}
