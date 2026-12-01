use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use mutualzz_client::bridges::{MinecraftLink, SpaceBridgeDetail, link_code_command};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::minecraft::minecraft_avatar::minecraft_avatar;
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::fonts::monospace_font;
use crate::stores::query_client;

use super::bridge_header::{muted_divider, small_button, soft_props};
use super::{BridgeSettingsModal, CopiedSetting, MinecraftBridgeSettings};

const ACCOUNT_LABEL_WIDTH: f32 = 180.0;
const ACCOUNT_AVATAR_SIZE: f32 = 24.0;
const LINK_MODAL_WIDTH_FRACTION: f32 = 0.35;

impl MinecraftBridgeSettings {
    fn generate_link_code(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        self.generating_code = true;
        let rest = self.rest.clone();
        self.run_mutation(
            async move { rest.create_link_code(Some(&bridge_id)).await },
            |settings, result, cx| {
                settings.generating_code = false;
                match result {
                    Ok(created) => {
                        settings.modal_error = None;
                        if let Some(code) = created.code {
                            settings.generated_code = Some(code);
                        }
                        query_client::invalidate(&["me", "bridges", "link"], cx);
                    }
                    Err(error) => settings.modal_error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn redeem_link_code(&mut self, cx: &mut Context<Self>) {
        let code = self.redeem_input.read(cx).text().trim().to_owned();
        if code.is_empty() || self.redeeming_code {
            return;
        }
        self.redeeming_code = true;
        let rest = self.rest.clone();
        self.run_mutation(
            async move { rest.redeem_link_code(&code).await },
            |settings, result, cx| {
                settings.redeeming_code = false;
                match result {
                    Ok(redeemed) => {
                        settings.modal_error = None;
                        settings
                            .redeem_input
                            .update(cx, |input, cx| input.clear_content(cx));
                        query_client::invalidate(&["me", "bridges", "link"], cx);
                        settings.invalidate_space_bridge(cx);
                        let joined = redeemed.joined_count.unwrap_or_default();
                        if joined > 0 {
                            crate::components::toast::show_success(
                                t_count(
                                    "settings:minecraftBridge.joinedBridges",
                                    joined as i64,
                                    &[],
                                ),
                                cx,
                            );
                        }
                    }
                    Err(error) => settings.modal_error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn account_link_row(
        &self,
        bridge: &SpaceBridgeDetail,
        link: Option<&MinecraftLink>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let account: AnyElement = match link {
            Some(link) => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(minecraft_avatar(
                    Some(&link.minecraft_uuid),
                    ACCOUNT_AVATAR_SIZE,
                    cx,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(link.minecraft_name.clone()),
                )
                .into_any_element(),
            None => {
                let mut label = t("settings:minecraftBridge.notLinked");
                if !bridge.bridge.hub_connected {
                    label = format!(
                        "{label} · {}",
                        t("settings:minecraftBridge.hubDisconnected")
                    );
                }
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(label)
                    .into_any_element()
            }
        };
        let action = match link {
            Some(link) => {
                let modal = BridgeSettingsModal::Unlink {
                    name: link.minecraft_name.clone(),
                    uuid: link.minecraft_uuid.clone(),
                };
                small_button(
                    "bridge-unlink",
                    t("settings:minecraftBridge.unlink"),
                    soft_props(Color::Danger),
                )
                .on_click(cx.listener(move |settings, _event, window, cx| {
                    settings.open_modal(modal.clone(), window, cx)
                }))
            }
            None => {
                let modal = BridgeSettingsModal::LinkAccount {
                    bridge_id: bridge.bridge.id.clone(),
                };
                small_button(
                    "bridge-link-account",
                    t("settings:minecraftBridge.linkAccount"),
                    ButtonProps {
                        variant: Variant::Soft,
                        disabled: !bridge.bridge.hub_connected,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, window, cx| {
                    settings.open_modal(modal.clone(), window, cx)
                }))
            }
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .w(px(ACCOUNT_LABEL_WIDTH))
                    .flex_shrink_0()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:minecraftBridge.yourAccount")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .child(account),
            )
            .child(action)
            .into_any_element()
    }

    fn generate_code_block(&self, bridge_id: String, cx: &mut Context<Self>) -> AnyElement {
        let Some(code) = self.generated_code.clone() else {
            return div()
                .flex()
                .flex_row()
                .child(
                    small_button(
                        "bridge-generate-code",
                        if self.generating_code {
                            t("settings:minecraftBridge.generating")
                        } else {
                            t("settings:minecraftBridge.generateCode")
                        },
                        ButtonProps {
                            disabled: self.generating_code,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| {
                            settings.generate_link_code(bridge_id.clone(), cx)
                        },
                    )),
                )
                .into_any_element();
        };
        let command = link_code_command(&code);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:minecraftBridge.yourCode")),
            )
            .child(
                div()
                    .typography(TypographyLevel::H6)
                    .font_family(monospace_font())
                    .child(t_args(
                        "settings:minecraftBridge.codeCommand",
                        &[("code", &code)],
                    )),
            )
            .child(
                div().flex().flex_row().child(
                    small_button(
                        "bridge-copy-code",
                        if self.copied == Some(CopiedSetting::Code) {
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
                            settings.copy(command.clone(), CopiedSetting::Code, cx)
                        },
                    )),
                ),
            )
            .into_any_element()
    }

    pub(super) fn link_account_modal(
        &self,
        bridge_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let danger = cx.theme().colors.danger;
        let width = f32::from(window.viewport_size().width) * LINK_MODAL_WIDTH_FRACTION;
        let redeem_disabled =
            self.redeeming_code || self.redeem_input.read(cx).text().trim().is_empty();
        let bold = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(t(key))
        };
        let generate = self.generate_code_block(bridge_id, cx);
        let redeem_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-redeem-code".into(),
                label: t("settings:minecraftBridge.redeemTitle").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.redeem_input,
            window,
            cx,
        );
        modal_card(false, window, cx)
            .w(px(width))
            .gap(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(modal_title(t("settings:minecraftBridge.linkTitle"), None))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.muted)
                            .child(t("settings:minecraftBridge.linkHint")),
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .child(bold("settings:minecraftBridge.linkPathApp"))
                    .child(generate),
            )
            .child(muted_divider(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .child(bold("settings:minecraftBridge.linkPathGame"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .gap(theme_spacing(1.0))
                            .child(div().flex_1().min_w_0().child(redeem_field))
                            .child(
                                small_button(
                                    "bridge-redeem",
                                    if self.redeeming_code {
                                        t("settings:minecraftBridge.redeeming")
                                    } else {
                                        t("settings:minecraftBridge.redeem")
                                    },
                                    ButtonProps {
                                        disabled: redeem_disabled,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    |settings, _event, _window, cx| settings.redeem_link_code(cx),
                                )),
                            ),
                    ),
            )
            .child(
                Button::new(
                    "bridge-link-close",
                    t("common:close"),
                    soft_props(Color::Neutral),
                )
                .on_click(cx.listener(|settings, _event, _window, cx| settings.close_modal(cx))),
            )
            .into_any_element()
    }
}
