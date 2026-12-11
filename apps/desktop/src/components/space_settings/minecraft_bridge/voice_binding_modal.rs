use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::bridges::{BridgeVoiceBinding, DEFAULT_VOICE_ROOM};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{ActiveTheme, Select, SelectOption, SelectProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::channel::channel_name::{channel_name_option_content, channel_name_plain};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{modal_card, modal_title};

use super::MinecraftBridgeSettings;
use super::discord_binding_modal::binding_modal_width;

const FIELD_LABEL_WEIGHT: f32 = 500.0;

fn field(label: String, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .w_full()
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight(FIELD_LABEL_WEIGHT))
                .child(label),
        )
        .child(control)
        .into_any_element()
}

impl MinecraftBridgeSettings {
    pub(super) fn prepare_voice_modal(
        &mut self,
        binding: Option<&BridgeVoiceBinding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let room = binding
            .map(|binding| binding.name.clone())
            .unwrap_or_else(|| DEFAULT_VOICE_ROOM.to_owned());
        self.room_input
            .update(cx, |input, cx| input.set_content(room, window, cx));
        self.voice_space_id = binding
            .map(|binding| binding.space_id.clone())
            .unwrap_or_default();
        self.voice_channel_id = binding
            .map(|binding| binding.channel_id.clone())
            .unwrap_or_default();
    }

    fn save_voice_binding(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.modal_pending = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let name = Some(self.room_input.read(cx).text().trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| DEFAULT_VOICE_ROOM.to_owned());
        let voice_space_id = self.voice_space_id.clone();
        let channel_id = self.voice_channel_id.clone();
        self.run_mutation(
            async move {
                rest.bind_bridge_voice(&space_id, &server_id, &name, &voice_space_id, &channel_id)
                    .await
            },
            |settings, result, cx| {
                settings.modal_pending = false;
                match result {
                    Ok(()) => {
                        settings.invalidate_space_bridge(cx);
                        settings.modal = None;
                    }
                    Err(error) => settings.modal_error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn voice_space_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let spaces: Vec<SelectOption> = self
            .client_state
            .read(cx)
            .positioned_spaces()
            .into_iter()
            .map(|space| SelectOption {
                value: space.id.clone().into(),
                label: space.name.clone().into(),
                variant: None,
                content: None,
            })
            .collect();
        if spaces.is_empty() {
            return div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:minecraftBridge.voiceNoSpaces"))
                .into_any_element();
        }
        let weak = cx.weak_entity();
        Select::new(
            "voice-space-select",
            SelectProps::default(),
            spaces,
            Some(SharedString::from(self.voice_space_id.clone())).filter(|value| !value.is_empty()),
        )
        .placeholder(t("settings:minecraftBridge.voiceSpacePlaceholder"))
        .on_change(move |value, _window, cx| {
            let _ = weak.update(cx, |settings, cx| {
                settings.voice_space_id = value.to_string();
                settings.voice_channel_id.clear();
                cx.notify();
            });
        })
        .into_any_element()
    }

    fn voice_channel_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let muted_line = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t(key))
                .into_any_element()
        };
        if self.voice_space_id.is_empty() {
            return muted_line("settings:minecraftBridge.voicePickSpaceFirst");
        }
        let mut channels: Vec<_> = self
            .client_state
            .read(cx)
            .channels_in_space(&self.voice_space_id)
            .into_iter()
            .filter(|channel| channel.channel_type == ChannelType::Voice)
            .collect();
        channels.sort_by_key(|channel| channel.position);
        let options: Vec<SelectOption> = channels
            .iter()
            .map(|channel| SelectOption {
                value: channel.id.clone().into(),
                label: channel
                    .name
                    .as_deref()
                    .map(channel_name_plain)
                    .unwrap_or_else(|| channel.id.clone())
                    .into(),
                variant: None,
                content: channel.name.clone().map(|name| {
                    channel_name_option_content(
                        format!("voice-binding-channel-{}", channel.id),
                        name,
                        false,
                    )
                }),
            })
            .collect();
        if options.is_empty() {
            return muted_line("settings:minecraftBridge.voiceNoChannels");
        }
        let weak = cx.weak_entity();
        Select::new(
            "voice-channel-select",
            SelectProps::default(),
            options,
            Some(SharedString::from(self.voice_channel_id.clone()))
                .filter(|value| !value.is_empty()),
        )
        .placeholder(t("settings:minecraftBridge.voiceChannelPlaceholder"))
        .on_change(move |value, _window, cx| {
            let _ = weak.update(cx, |settings, cx| {
                settings.voice_channel_id = value.to_string();
                cx.notify();
            });
        })
        .into_any_element()
    }

    pub(super) fn voice_binding_modal(
        &self,
        server_id: String,
        server_name: &str,
        binding: Option<&BridgeVoiceBinding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let danger = cx.theme().colors.danger;
        let pending = self.modal_pending;
        let room_field = binding.is_none().then(|| {
            input_with_label(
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
            )
        });
        let space_control = self.voice_space_control(cx);
        let channel_control = self.voice_channel_control(cx);
        let save_label = if pending {
            t("settings:minecraftBridge.saving")
        } else if binding.is_some() {
            t("settings:minecraftBridge.updateBinding")
        } else {
            t("settings:minecraftBridge.saveBinding")
        };
        modal_card(false, window, cx)
            .w(px(binding_modal_width(window)))
            .gap(theme_spacing(4.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(modal_title(
                        t_args(
                            "settings:minecraftBridge.voiceModalTitle",
                            &[("server", &server_name)],
                        ),
                        None,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("settings:minecraftBridge.voiceBindHint")),
                    ),
            )
            .when_some(self.modal_error.clone(), |card, error| {
                card.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .children(room_field)
            .child(field(
                t("settings:minecraftBridge.voiceSpace"),
                space_control,
            ))
            .child(field(
                t("settings:minecraftBridge.voiceChannel"),
                channel_control,
            ))
            .child(self.modal_buttons(
                save_label,
                None,
                pending || self.voice_space_id.is_empty() || self.voice_channel_id.is_empty(),
                move |settings, cx| settings.save_voice_binding(server_id.clone(), cx),
                cx,
            ))
            .into_any_element()
    }
}
