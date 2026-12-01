use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use mutualzz_client::bridges::{BridgeDiscordBinding, DiscordBridgeStatus, is_discord_snowflake};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, ButtonProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::stores::query_client;

use super::MinecraftBridgeSettings;
use super::bridge_header::small_button;

const BINDING_MODAL_WIDTH_FRACTION: f32 = 0.35;

fn discord_status_key() -> QueryKey {
    QueryKey::new(["me", "bridges", "discord", "status"])
}

pub(super) fn binding_modal_width(window: &Window) -> f32 {
    f32::from(window.viewport_size().width) * BINDING_MODAL_WIDTH_FRACTION
}

impl MinecraftBridgeSettings {
    pub(super) fn prepare_discord_modal(
        &mut self,
        binding: Option<&BridgeDiscordBinding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    fn save_discord_binding(&mut self, server_id: String, cx: &mut Context<Self>) {
        let guild_id = self.guild_input.read(cx).text().trim().to_owned();
        let channel_id = self.channel_input.read(cx).text().trim().to_owned();
        if !is_discord_snowflake(&guild_id) || !is_discord_snowflake(&channel_id) {
            self.modal_error = Some(t("settings:minecraftBridge.discordInvalidId"));
            cx.notify();
            return;
        }
        self.modal_error = None;
        self.modal_pending = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move {
                rest.bind_bridge_discord(&space_id, &server_id, &guild_id, &channel_id)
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

    pub(super) fn discord_binding_modal(
        &self,
        server_id: String,
        server_name: &str,
        binding: Option<&BridgeDiscordBinding>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let danger = cx.theme().colors.danger;
        let pending = self.modal_pending;
        let guild_id = self.guild_input.read(cx).text().trim().to_owned();
        let channel_id = self.channel_input.read(cx).text().trim().to_owned();
        let step = |key: &str| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t(key))
        };
        let guild_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-guild-id".into(),
                label: t("settings:minecraftBridge.guildId").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.guild_input,
            window,
            cx,
        );
        let channel_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-channel-id".into(),
                label: t("settings:minecraftBridge.channelId").into(),
                description: Some(t("settings:minecraftBridge.discordBotPermissions").into()),
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.channel_input,
            window,
            cx,
        );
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
                            "settings:minecraftBridge.discordModalTitle",
                            &[("server", &server_name)],
                        ),
                        None,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("settings:minecraftBridge.discordBindHint")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(step("settings:minecraftBridge.discordHowToStep1"))
                    .child(step("settings:minecraftBridge.discordHowToStep2"))
                    .child(step("settings:minecraftBridge.discordHowToStep3"))
                    .child(step("settings:minecraftBridge.discordHowToStep4"))
                    .when_some(invite_url, |column, invite_url| {
                        column.child(
                            div().flex().flex_row().pt(theme_spacing(1.0)).child(
                                small_button(
                                    "discord-invite-bot",
                                    t("settings:minecraftBridge.discordInviteBot"),
                                    ButtonProps {
                                        variant: Variant::Soft,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(move |_event, _window, cx| cx.open_url(&invite_url)),
                            ),
                        )
                    }),
            )
            .when_some(self.modal_error.clone(), |card, error| {
                card.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .child(guild_field)
            .child(channel_field)
            .child(self.modal_buttons(
                save_label,
                None,
                pending || guild_id.is_empty() || channel_id.is_empty(),
                move |settings, cx| settings.save_discord_binding(server_id.clone(), cx),
                cx,
            ))
            .into_any_element()
    }
}
