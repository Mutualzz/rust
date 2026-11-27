use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::bridges::{
    DiscordBridgeStatus, SpaceBridgeDetail, is_discord_snowflake, looks_like_discord_snowflake,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::stores::query_client;

use super::MinecraftBridgeSettings;
use super::parts::outlined_card;

const CARD_TITLE_SIZE: f32 = 18.0;

fn discord_status_key() -> QueryKey {
    QueryKey::new(["me", "bridges", "discord", "status"])
}

fn card_title(text: String) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyMd)
        .text_size(px(CARD_TITLE_SIZE))
        .font_weight(FontWeight::BOLD)
        .child(text)
        .into_any_element()
}

fn field(id: &'static str, label: String, description: String) -> InputWithLabelProps {
    InputWithLabelProps {
        id: id.into(),
        label: label.into(),
        description: Some(description.into()),
        required: false,
        api_error: None,
        disabled: false,
        end_decorator: None,
    }
}

impl MinecraftBridgeSettings {
    pub(super) fn sync_discord_form(
        &mut self,
        detail: Option<&SpaceBridgeDetail>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(detail) = detail else {
            return;
        };
        let source = (
            self.bind_server_id.clone(),
            detail.bridge.id.clone(),
            detail.discord_bindings.len(),
        );
        if self.discord_form_source.as_ref() == Some(&source) {
            return;
        }
        self.discord_form_source = Some(source);
        let binding = detail
            .discord_bindings
            .iter()
            .find(|binding| binding.server_id == self.bind_server_id);
        let guild_id = binding
            .map(|binding| binding.guild_id.clone())
            .unwrap_or_default();
        let channel_id = binding
            .map(|binding| binding.channel_id.clone())
            .unwrap_or_default();
        self.guild_input
            .update(cx, |input, cx| input.set_content(guild_id, window, cx));
        self.channel_input
            .update(cx, |input, cx| input.set_content(channel_id, window, cx));
    }

    fn save_discord_binding(&mut self, cx: &mut Context<Self>) {
        let server_id = self.bind_server_id.trim().to_owned();
        let guild_id = self.guild_input.read(cx).text().trim().to_owned();
        let channel_id = self.channel_input.read(cx).text().trim().to_owned();
        if looks_like_discord_snowflake(&server_id) {
            self.error = Some(t("settings:minecraftBridge.discordInvalidMinecraftServer"));
            cx.notify();
            return;
        }
        if !is_discord_snowflake(&guild_id) || !is_discord_snowflake(&channel_id) {
            self.error = Some(t("settings:minecraftBridge.discordInvalidId"));
            cx.notify();
            return;
        }
        self.error = None;
        self.binding_discord = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move {
                rest.bind_bridge_discord(&space_id, &server_id, &guild_id, &channel_id)
                    .await
            },
            |settings, result, cx| {
                settings.binding_discord = false;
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

    fn unbind_discord(&mut self, binding_id: String, cx: &mut Context<Self>) {
        self.unbinding_discord = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unbind_bridge_discord(&space_id, &binding_id).await },
            |settings, result, cx| {
                settings.unbinding_discord = false;
                match result {
                    Ok(()) => {
                        settings.error = None;
                        settings.discord_form_source = None;
                        settings.invalidate_space_bridge(cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn discord_bindings(&self, detail: &SpaceBridgeDetail, cx: &mut Context<Self>) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let colors = cx.theme().colors;
        if detail.discord_bindings.is_empty() {
            return div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.muted)
                .child(t("settings:minecraftBridge.noBindingsYet"))
                .into_any_element();
        }
        let rows: Vec<AnyElement> = detail
            .discord_bindings
            .iter()
            .map(|binding| {
                let server = detail.server_label(&binding.server_id);
                let title = match (&binding.guild_name, &binding.channel_name) {
                    (Some(guild), Some(channel)) => t_args(
                        "settings:minecraftBridge.discordConnectedNamed",
                        &[("server", &server), ("channel", channel), ("guild", guild)],
                    ),
                    _ => t_args(
                        "settings:minecraftBridge.discordConnectedFor",
                        &[("server", &server), ("channel", &binding.channel_id)],
                    ),
                };
                let binding_id = binding.id.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .justify_between()
                    .gap(theme_spacing(1.5))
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
                                    .child(title),
                            )
                            .when(
                                binding.guild_name.is_some() || binding.channel_name.is_some(),
                                |column| {
                                    column.child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(text_colors.muted)
                                            .child(format!(
                                                "{} / {}",
                                                binding.guild_id, binding.channel_id
                                            )),
                                    )
                                },
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(if binding.has_webhook {
                                        colors.success
                                    } else {
                                        colors.warning
                                    })
                                    .child(if binding.has_webhook {
                                        t("settings:minecraftBridge.discordWebhookReady")
                                    } else {
                                        t("settings:minecraftBridge.discordWebhookPending")
                                    }),
                            ),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("discord-unbind-{}", binding.id)),
                            t("settings:minecraftBridge.unbind"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                color: Color::Danger.into(),
                                disabled: self.unbinding_discord,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.unbind_discord(binding_id.clone(), cx)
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
                "settings:minecraftBridge.discordConnectedTitle",
            )))
            .children(rows)
            .into_any_element()
    }

    fn discord_how_to(&self, cx: &mut Context<Self>) -> AnyElement {
        let rest = self.rest.clone();
        query_client::ensure(
            &discord_status_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move { rest.bridge_discord_status().await }
            },
            cx,
        );
        let invite_url = query_client::data::<DiscordBridgeStatus>(&discord_status_key(), cx)
            .and_then(|status| status.bot_invite_url.clone());
        let muted = cx.theme().typography.colors.muted;
        let step = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t(key))
        };
        outlined_card(cx)
            .gap(theme_spacing(1.25))
            .py(theme_spacing(2.5))
            .px(theme_spacing(4.0))
            .child(card_title(t("settings:minecraftBridge.discordHowToTitle")))
            .child(step("settings:minecraftBridge.discordHowToStep1"))
            .child(step("settings:minecraftBridge.discordHowToStep2"))
            .child(step("settings:minecraftBridge.discordHowToStep3"))
            .child(step("settings:minecraftBridge.discordHowToStep4"))
            .child(step("settings:minecraftBridge.discordHowToStep5"))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.discordBotPermissions")),
            )
            .when_some(invite_url, |card, invite_url| {
                card.child(
                    div().flex().flex_row().child(
                        Button::new(
                            "discord-invite-bot",
                            t("settings:minecraftBridge.discordInviteBot"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                ..button::default_props()
                            },
                        )
                        .on_click(move |_event, _window, cx| cx.open_url(&invite_url)),
                    ),
                )
            })
            .into_any_element()
    }

    pub(super) fn server_picker(
        &self,
        detail: &SpaceBridgeDetail,
        label_key: &str,
        hint_key: &str,
        pick_key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let known = detail.known_server_ids();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(input_with_label(
                field("bridge-bind-server-id", t(label_key), t(hint_key)),
                &self.bind_server_input,
                window,
                cx,
            ))
            .when(!known.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(t(pick_key)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(theme_spacing(1.0))
                                .children(known.iter().map(|server_id| {
                                    let pick_id = server_id.clone();
                                    Button::new(
                                        SharedString::from(format!(
                                            "bridge-pick-server-{server_id}"
                                        )),
                                        detail.server_label(server_id),
                                        ButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Soft,
                                            color: if &self.bind_server_id == server_id {
                                                Color::Primary.into()
                                            } else {
                                                Color::Neutral.into()
                                            },
                                            ..button::default_props()
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |settings, _event, _window, cx| {
                                            settings.bind_server_id = pick_id.clone();
                                            cx.notify();
                                        },
                                    ))
                                })),
                        ),
                )
            })
            .into_any_element()
    }

    pub(super) fn discord_tab(
        &mut self,
        detail: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let active = detail
            .discord_bindings
            .iter()
            .any(|binding| binding.server_id == self.bind_server_id);
        let guild_id = self.guild_input.read(cx).text().trim().to_owned();
        let channel_id = self.channel_input.read(cx).text().trim().to_owned();
        let disabled = self.binding_discord
            || self.bind_server_id.trim().is_empty()
            || guild_id.is_empty()
            || channel_id.is_empty();
        let bindings = self.discord_bindings(detail, cx);
        let how_to = self.discord_how_to(cx);
        let picker = self.server_picker(
            detail,
            "settings:minecraftBridge.discordServerPickerLabel",
            "settings:minecraftBridge.discordServerPickerHint",
            "settings:minecraftBridge.discordPickKnownServer",
            window,
            cx,
        );
        let guild_field = input_with_label(
            field(
                "bridge-guild-id",
                t("settings:minecraftBridge.guildId"),
                t("settings:minecraftBridge.guildIdHint"),
            ),
            &self.guild_input,
            window,
            cx,
        );
        let channel_field = input_with_label(
            field(
                "bridge-channel-id",
                t("settings:minecraftBridge.channelId"),
                t("settings:minecraftBridge.channelIdHint"),
            ),
            &self.channel_input,
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.discordBindHint")),
            )
            .child(bindings)
            .child(how_to)
            .child(
                outlined_card(cx)
                    .gap(theme_spacing(2.0))
                    .py(theme_spacing(2.5))
                    .px(theme_spacing(4.0))
                    .child(card_title(if active {
                        t("settings:minecraftBridge.discordFormUpdateTitle")
                    } else {
                        t("settings:minecraftBridge.discordFormTitle")
                    }))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(if active {
                                t("settings:minecraftBridge.discordChangeHint")
                            } else {
                                t("settings:minecraftBridge.discordFormHint")
                            }),
                    )
                    .child(picker)
                    .child(guild_field)
                    .child(channel_field)
                    .child(
                        div().flex().flex_row().child(
                            Button::new(
                                "discord-save-binding",
                                if self.binding_discord {
                                    t("settings:minecraftBridge.saving")
                                } else if active {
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
                                |settings, _event, _window, cx| settings.save_discord_binding(cx),
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }
}
