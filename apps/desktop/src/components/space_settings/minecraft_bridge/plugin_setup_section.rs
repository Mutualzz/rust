use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};
use mutualzz_client::bridges::{
    PluginConfig, SpaceBridgeDetail, plugin_config_template_yaml, plugin_config_yaml,
};
use mutualzz_client::rest_message;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, StyledTypography, divider,
};
use mutualzz_ui_core::{Color, TypographyColor, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::fonts::monospace_font;

use super::bridge_header::small_button;
use super::parts::{BRIDGE_CARD_SPACING, bridge_card, bridge_section};
use super::{BridgeSettingsModal, CopiedSetting, MinecraftBridgeSettings};

const CARD_TITLE_SIZE: f32 = 18.0;
const TEMPLATE_FALLBACK_SERVER: &str = "my-server";
const DIVIDER_OPACITY: f32 = 0.25;

fn first_server_id(detail: &SpaceBridgeDetail) -> Option<String> {
    detail
        .servers
        .first()
        .map(|server| server.server_id.clone())
}

impl MinecraftBridgeSettings {
    fn rotate_token(&mut self, server_id: Option<String>, cx: &mut Context<Self>) {
        self.rotating = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move {
                rest.rotate_bridge_token(&space_id, server_id.as_deref())
                    .await
            },
            |settings, result, cx| {
                settings.rotating = false;
                match result {
                    Ok(rotated) => {
                        settings.error = None;
                        settings.fresh_config = Some(rotated.plugin_config);
                        settings.invalidate_space_bridge(cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn fresh_config_card(
        &self,
        bridge_id: &str,
        config: &PluginConfig,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let setup_modal = BridgeSettingsModal::SetupServer {
            bridge_id: bridge_id.to_owned(),
        };
        let text_colors = cx.theme().typography.colors;
        let warning = cx.theme().colors.warning;
        let yaml = plugin_config_yaml(config);
        let copy_yaml = yaml.clone();
        let muted_line = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.muted)
                .child(t(key))
                .into_any_element()
        };
        bridge_card(
            BRIDGE_CARD_SPACING,
            vec![
                div()
                    .typography(TypographyLevel::BodyMd)
                    .text_size(px(CARD_TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:minecraftBridge.pluginStepsTitle"))
                    .into_any_element(),
                muted_line("settings:minecraftBridge.setupHint"),
                div()
                    .flex()
                    .flex_row()
                    .child(
                        Button::new(
                            "bridge-fresh-setup-server",
                            t("settings:minecraftBridge.setupServer"),
                            button::default_props(),
                        )
                        .on_click(cx.listener(
                            move |settings, _event, window, cx| {
                                settings.open_modal(setup_modal.clone(), window, cx)
                            },
                        )),
                    )
                    .into_any_element(),
                divider(
                    DividerProps {
                        line_color: DividerColor::Typography(TypographyColor::Muted),
                        ..DividerProps::default()
                    },
                    cx,
                )
                .opacity(DIVIDER_OPACITY)
                .into_any_element(),
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:minecraftBridge.setupByHand"))
                    .into_any_element(),
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(warning)
                    .child(t("settings:minecraftBridge.tokenOnce"))
                    .into_any_element(),
                muted_line("settings:minecraftBridge.pluginStep1"),
                muted_line("settings:minecraftBridge.pluginStep2"),
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_family(monospace_font())
                    .child(yaml)
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.25))
                    .child(
                        Button::new(
                            "bridge-copy-config",
                            if self.copied == Some(CopiedSetting::Config) {
                                t("settings:minecraftBridge.copied")
                            } else {
                                t("settings:minecraftBridge.copyConfig")
                            },
                            ButtonProps {
                                variant: Variant::Soft,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.copy(copy_yaml.clone(), CopiedSetting::Config, cx)
                            },
                        )),
                    )
                    .into_any_element(),
                muted_line("settings:minecraftBridge.pluginStep3"),
            ],
            cx,
        )
    }

    pub(super) fn plugin_setup_section(
        &self,
        detail: &SpaceBridgeDetail,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let server_id = first_server_id(detail);
        let setup_modal = BridgeSettingsModal::SetupServer {
            bridge_id: detail.bridge.id.clone(),
        };
        let template =
            plugin_config_template_yaml(server_id.as_deref().unwrap_or(TEMPLATE_FALLBACK_SERVER));
        bridge_section(
            t("settings:minecraftBridge.pluginSetup"),
            Some(t("settings:minecraftBridge.configTemplateHint")),
            vec![
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.rotateWarning"))
                    .into_any_element(),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.25))
                    .child(
                        small_button(
                            "bridge-setup-server",
                            t("settings:minecraftBridge.setupServer"),
                            button::default_props(),
                        )
                        .on_click(cx.listener(
                            move |settings, _event, window, cx| {
                                settings.open_modal(setup_modal.clone(), window, cx)
                            },
                        )),
                    )
                    .child(
                        small_button(
                            "bridge-rotate-token",
                            if self.rotating {
                                t("settings:minecraftBridge.rotating")
                            } else {
                                t("settings:minecraftBridge.rotateToken")
                            },
                            ButtonProps {
                                color: Color::Warning.into(),
                                disabled: self.rotating,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.rotate_token(server_id.clone(), cx)
                            },
                        )),
                    )
                    .child(
                        small_button(
                            "bridge-copy-template",
                            if self.copied == Some(CopiedSetting::Template) {
                                t("settings:minecraftBridge.copied")
                            } else {
                                t("settings:minecraftBridge.copyConfigTemplate")
                            },
                            ButtonProps {
                                variant: Variant::Soft,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.copy(template.clone(), CopiedSetting::Template, cx)
                            },
                        )),
                    )
                    .into_any_element(),
            ],
            cx,
        )
    }
}
