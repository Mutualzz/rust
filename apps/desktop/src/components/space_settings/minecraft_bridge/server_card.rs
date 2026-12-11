use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, Hsla, SharedString, StyledText, Window, div,
    prelude::*, px,
};
use mutualzz_client::bridges::{
    BRIDGE_SERVER_NAME_MAX, BridgeVoiceBinding, SpaceBridgeDetail, voice_room_label,
};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, ButtonProps, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::stores::query_client;

use super::bridge_header::{small_button, soft_props};
use super::parts::bridge_card;
use super::{BridgeSettingsModal, MinecraftBridgeSettings};

const SERVER_CARD_SPACING: f32 = 2.5;
const ROW_LABEL_WIDTH: f32 = 120.0;
const ROW_LABEL_PADDING_TOP: f32 = 4.0;
const LAST_SEEN_FORMAT: &str = "M/D/YYYY, h:mm:ss A";

fn format_last_seen(at: Option<&str>) -> Option<String> {
    let time = mutualzz_client::bridges::local_time(at?)?;
    Some(mutualzz_client::date_format::format_date(
        LAST_SEEN_FORMAT,
        &time,
    ))
}

fn text_with_muted_tail(lead: String, tail: Option<String>, muted: Hsla) -> StyledText {
    let lead_length = lead.len();
    match tail {
        Some(tail) => {
            let text = format!("{lead}{tail}");
            let text_length = text.len();
            StyledText::new(text).with_highlights([(
                lead_length..text_length,
                HighlightStyle {
                    color: Some(muted),
                    ..HighlightStyle::default()
                },
            )])
        }
        None => StyledText::new(lead),
    }
}

fn server_card_row(
    label: String,
    children: Vec<AnyElement>,
    actions: Vec<AnyElement>,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .w(px(ROW_LABEL_WIDTH))
                .flex_shrink_0()
                .pt(px(ROW_LABEL_PADDING_TOP))
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(label),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .flex_1()
                .min_w_0()
                .children(children),
        )
        .when(!actions.is_empty(), |row| {
            row.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_shrink_0()
                    .gap(theme_spacing(1.0))
                    .children(actions),
            )
        })
        .into_any_element()
}

impl MinecraftBridgeSettings {
    fn start_server_rename(
        &mut self,
        server_id: String,
        server_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("settings:minecraftBridge.serverDisplayNamePlaceholder"))
                .with_max_length(BRIDGE_SERVER_NAME_MAX)
        });
        draft.update(cx, |input, cx| input.set_content(server_name, window, cx));
        let subscription = cx
            .subscribe(&draft, |_settings, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        self.server_drafts.insert(server_id, (draft, subscription));
        cx.notify();
    }

    fn rename_server(
        &mut self,
        bridge_id: String,
        server_id: String,
        display_name: String,
        cx: &mut Context<Self>,
    ) {
        self.saving_servers.insert(server_id.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request_server_id = server_id.clone();
        self.run_mutation(
            async move {
                rest.rename_bridge_server(&space_id, &request_server_id, &display_name)
                    .await
            },
            move |settings, result, cx| {
                settings.saving_servers.remove(&server_id);
                match result {
                    Ok(()) => {
                        settings.error = None;
                        settings.invalidate_space_bridge(cx);
                        query_client::invalidate(&["me", "bridges", &bridge_id], cx);
                        settings.server_drafts.remove(&server_id);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn unbind_discord(&mut self, server_id: String, binding_id: String, cx: &mut Context<Self>) {
        self.unbinding_discord.insert(server_id.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unbind_bridge_discord(&space_id, &binding_id).await },
            move |settings, result, cx| {
                settings.unbinding_discord.remove(&server_id);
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

    fn unbind_voice(&mut self, server_id: String, binding_id: String, cx: &mut Context<Self>) {
        self.unbinding_voice.insert(server_id.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unbind_bridge_voice(&space_id, &binding_id).await },
            move |settings, result, cx| {
                settings.unbinding_voice.remove(&server_id);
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

    fn server_rename_row(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        server_name: &str,
        draft: &gpui::Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saving = self.saving_servers.contains(server_id);
        let trimmed_draft = draft.read(cx).text().trim().to_owned();
        let save_disabled = saving || trimmed_draft.is_empty() || trimmed_draft == server_name;
        let cancel_server_id = server_id.to_owned();
        let bridge_id = detail.bridge.id.clone();
        let save_server_id = server_id.to_owned();
        div()
            .flex()
            .flex_row()
            .items_end()
            .gap(theme_spacing(1.0))
            .child(div().flex_1().min_w_0().child(input_with_label(
                InputWithLabelProps {
                    id: SharedString::from(format!("server-display-{server_id}")).into(),
                    label: t("settings:minecraftBridge.serverDisplayName").into(),
                    description: Some(t("settings:minecraftBridge.serverDisplayNameHint").into()),
                    required: false,
                    api_error: None,
                    disabled: false,
                    end_decorator: None,
                },
                draft,
                window,
                cx,
            )))
            .child(
                small_button(
                    format!("server-display-cancel-{server_id}"),
                    t("common:cancel"),
                    ButtonProps {
                        disabled: saving,
                        ..soft_props(Color::Neutral)
                    },
                )
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.server_drafts.remove(&cancel_server_id);
                    cx.notify();
                })),
            )
            .child(
                small_button(
                    format!("server-display-save-{server_id}"),
                    if saving {
                        t("settings:minecraftBridge.savingServerName")
                    } else {
                        t("settings:minecraftBridge.saveServerName")
                    },
                    ButtonProps {
                        disabled: save_disabled,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.rename_server(
                        bridge_id.clone(),
                        save_server_id.clone(),
                        trimmed_draft.clone(),
                        cx,
                    )
                })),
            )
            .into_any_element()
    }

    fn server_title_row(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        server_name: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let server = detail.server(server_id);
        let status = if detail.is_server_online(server_id) {
            t("settings:minecraftBridge.serverOnline")
        } else {
            match format_last_seen(server.and_then(|server| server.last_seen_at.as_deref())) {
                Some(when) => t_args("settings:minecraftBridge.lastSeen", &[("when", &when)]),
                None => t("settings:minecraftBridge.lastSeenNever"),
            }
        };
        let caption = format!(
            "{} · {status}",
            t_args(
                "settings:minecraftBridge.serverIdLabel",
                &[("id", &server_id)]
            )
        );
        let rename_server_id = server_id.to_owned();
        let rename_name = server_name.to_owned();
        let remove_modal = BridgeSettingsModal::RemoveServer {
            bridge_id: detail.bridge.id.clone(),
            server_id: server_id.to_owned(),
            server_name: server_name.to_owned(),
            own_token: server.is_some_and(|server| server.own_token),
        };
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(server_name.to_owned()),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(caption),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_shrink_0()
                    .gap(theme_spacing(1.0))
                    .when(server.is_some(), |actions| {
                        actions.child(
                            small_button(
                                format!("server-rename-{server_id}"),
                                t("settings:minecraftBridge.rename"),
                                soft_props(Color::Neutral),
                            )
                            .on_click(cx.listener(
                                move |settings, _event, window, cx| {
                                    settings.start_server_rename(
                                        rename_server_id.clone(),
                                        rename_name.clone(),
                                        window,
                                        cx,
                                    )
                                },
                            )),
                        )
                    })
                    .child(
                        small_button(
                            format!("server-remove-{server_id}"),
                            t("settings:minecraftBridge.removeServer"),
                            soft_props(Color::Danger),
                        )
                        .on_click(cx.listener(
                            move |settings, _event, window, cx| {
                                settings.open_modal(remove_modal.clone(), window, cx)
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    fn discord_row(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        server_name: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let warning = cx.theme().colors.warning;
        let binding = detail.discord_binding_for(server_id).cloned();
        let modal = BridgeSettingsModal::DiscordBinding {
            server_id: server_id.to_owned(),
            server_name: server_name.to_owned(),
            binding: binding.clone(),
        };
        let mut actions = vec![
            small_button(
                format!("server-discord-open-{server_id}"),
                if binding.is_some() {
                    t("settings:minecraftBridge.change")
                } else {
                    t("settings:minecraftBridge.connect")
                },
                ButtonProps {
                    variant: Variant::Soft,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |settings, _event, window, cx| {
                settings.open_modal(modal.clone(), window, cx)
            }))
            .into_any_element(),
        ];
        let children: Vec<AnyElement> = match binding {
            Some(binding) => {
                let unbind_server_id = server_id.to_owned();
                let binding_id = binding.id.clone();
                actions.push(
                    small_button(
                        format!("server-discord-unbind-{server_id}"),
                        t("settings:minecraftBridge.unbind"),
                        ButtonProps {
                            disabled: self.unbinding_discord.contains(server_id),
                            ..soft_props(Color::Danger)
                        },
                    )
                    .on_click(cx.listener(move |settings, _event, _window, cx| {
                        settings.unbind_discord(unbind_server_id.clone(), binding_id.clone(), cx)
                    }))
                    .into_any_element(),
                );
                let channel = binding
                    .channel_name
                    .as_ref()
                    .map(|name| format!("#{name}"))
                    .unwrap_or_else(|| binding.channel_id.clone());
                let guild = binding
                    .guild_name
                    .as_ref()
                    .map(|guild| format!(" · {guild}"));
                let mut lines = vec![
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(text_with_muted_tail(channel, guild, muted))
                        .into_any_element(),
                ];
                if !binding.has_webhook {
                    lines.push(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(warning)
                            .child(t("settings:minecraftBridge.discordWebhookPending"))
                            .into_any_element(),
                    );
                }
                lines
            }
            None => vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.notConnected"))
                    .into_any_element(),
            ],
        };
        server_card_row(
            t("settings:minecraftBridge.discordBindTitle"),
            children,
            actions,
        )
    }

    fn voice_room_row(
        &self,
        server_id: &str,
        server_name: &str,
        binding: &BridgeVoiceBinding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let state = self.client_state.read(cx);
        let space_name = state
            .spaces
            .iter()
            .find(|space| space.id == binding.space_id)
            .map(|space| space.name.clone())
            .unwrap_or_else(|| binding.space_id.clone());
        let raw_channel_name = state
            .channels
            .get(&binding.channel_id)
            .and_then(|channel| channel.name.clone());
        let channel_label = match raw_channel_name {
            Some(raw_channel_name) => channel_name(
                &format!("server-voice-channel-{}", binding.id),
                &raw_channel_name,
                ChannelNameLook {
                    level: Some(TypographyLevel::BodySm),
                    text_color: cx.theme().typography.colors.primary,
                    hash: false,
                },
                window,
                cx,
            ),
            None => binding.channel_id.clone().into_any_element(),
        };
        let modal = BridgeSettingsModal::VoiceBinding {
            server_id: server_id.to_owned(),
            server_name: server_name.to_owned(),
            binding: Some(binding.clone()),
        };
        let unbind_server_id = server_id.to_owned();
        let binding_id = binding.id.clone();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .typography(TypographyLevel::BodySm)
                    .child(div().flex_none().child(voice_room_label(&binding.name, "")))
                    .child(div().min_w_0().child(channel_label))
                    .child(
                        div()
                            .flex_none()
                            .text_color(muted)
                            .child(format!(" · {space_name}")),
                    ),
            )
            .child(
                small_button(
                    format!("server-voice-change-{}", binding.id),
                    t("settings:minecraftBridge.change"),
                    ButtonProps {
                        variant: Variant::Plain,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, window, cx| {
                    settings.open_modal(modal.clone(), window, cx)
                })),
            )
            .child(
                small_button(
                    format!("server-voice-unbind-{}", binding.id),
                    t("settings:minecraftBridge.unbind"),
                    ButtonProps {
                        variant: Variant::Plain,
                        color: Color::Danger.into(),
                        disabled: self.unbinding_voice.contains(server_id),
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.unbind_voice(unbind_server_id.clone(), binding_id.clone(), cx)
                })),
            )
            .into_any_element()
    }

    fn voice_row(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        server_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let bindings = detail.voice_bindings_for(server_id);
        let add_modal = BridgeSettingsModal::VoiceBinding {
            server_id: server_id.to_owned(),
            server_name: server_name.to_owned(),
            binding: None,
        };
        let action = small_button(
            format!("server-voice-add-{server_id}"),
            if bindings.is_empty() {
                t("settings:minecraftBridge.connect")
            } else {
                t("settings:minecraftBridge.addVoiceRoom")
            },
            ButtonProps {
                variant: Variant::Soft,
                ..button::default_props()
            },
        )
        .on_click(cx.listener(move |settings, _event, window, cx| {
            settings.open_modal(add_modal.clone(), window, cx)
        }))
        .into_any_element();
        let children: Vec<AnyElement> = if bindings.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.notConnected"))
                    .into_any_element(),
            ]
        } else {
            bindings
                .iter()
                .map(|binding| self.voice_room_row(server_id, server_name, binding, window, cx))
                .collect()
        };
        server_card_row(
            t("settings:minecraftBridge.voiceBindTitle"),
            children,
            vec![action],
        )
    }

    pub(super) fn server_card(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let server_name = detail.server_label(server_id);
        let top = match self.server_drafts.get(server_id) {
            Some((draft, _subscription)) => {
                let draft = draft.clone();
                self.server_rename_row(detail, server_id, &server_name, &draft, window, cx)
            }
            None => self.server_title_row(detail, server_id, &server_name, cx),
        };
        let discord = self.discord_row(detail, server_id, &server_name, cx);
        let voice = self.voice_row(detail, server_id, &server_name, window, cx);
        let mut sections = vec![top, discord, voice];
        if let Some(settings) = self.server_settings_section(detail, server_id, window, cx) {
            sections.push(settings);
        }
        bridge_card(SERVER_CARD_SPACING, sections, cx)
    }
}
