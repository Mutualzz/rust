use gpui::{AnyElement, Context, FontWeight, Task, Window, div, prelude::*, px};
use mutualzz_client::bridges::setup_code_command;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};
use serde_json::Value;

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::fonts::monospace_font;
use crate::stores::gateway_requests;

use super::bridge_header::{muted_divider, small_button, soft_props};
use super::{CopiedSetting, MinecraftBridgeSettings};

const SETUP_MODAL_WIDTH_FRACTION: f32 = 0.35;
const FALLBACK_ERROR: &str = "Something went wrong";

fn ack_error(message: String) -> String {
    if message.is_empty() {
        FALLBACK_ERROR.to_owned()
    } else {
        message
    }
}

fn ack_string(ack: &Value, key: &str) -> String {
    ack.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl MinecraftBridgeSettings {
    pub(super) fn finish_gateway_request(
        &mut self,
        request: Task<Result<Value, String>>,
        finish: impl FnOnce(&mut Self, Result<Value, String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |settings, cx| {
            let result = request.await;
            let _ = settings.update(cx, |settings, cx| {
                finish(settings, result.map_err(ack_error), cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn generate_setup_code(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        self.generating_setup_code = true;
        let request = gateway_requests::request(
            Opcode::BridgeSetupCode,
            serde_json::json!({ "bridgeId": bridge_id }),
            cx,
        );
        self.finish_gateway_request(
            request,
            |settings, result, _cx| {
                settings.generating_setup_code = false;
                match result {
                    Ok(ack) => {
                        settings.modal_error = None;
                        settings.setup_code = Some(ack_string(&ack, "code"));
                    }
                    Err(error) => settings.modal_error = Some(error),
                }
            },
            cx,
        );
    }

    fn redeem_setup_code(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        let code = self.setup_redeem_input.read(cx).text().trim().to_owned();
        if code.is_empty() || self.redeeming_setup_code {
            return;
        }
        self.redeeming_setup_code = true;
        let request = gateway_requests::request(
            Opcode::BridgeSetupRedeem,
            serde_json::json!({ "bridgeId": bridge_id, "code": code }),
            cx,
        );
        self.finish_gateway_request(
            request,
            |settings, result, cx| {
                settings.redeeming_setup_code = false;
                match result {
                    Ok(ack) => {
                        settings.modal_error = None;
                        settings
                            .setup_redeem_input
                            .update(cx, |input, cx| input.clear_content(cx));
                        settings.paired_server_id = Some(ack_string(&ack, "serverId"));
                    }
                    Err(error) => settings.modal_error = Some(error),
                }
            },
            cx,
        );
    }

    fn setup_code_block(&self, bridge_id: String, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let Some(code) = self.setup_code.clone() else {
            return div()
                .flex()
                .flex_row()
                .child(
                    small_button(
                        "bridge-generate-setup-code",
                        if self.generating_setup_code {
                            t("settings:minecraftBridge.generating")
                        } else {
                            t("settings:minecraftBridge.generateCode")
                        },
                        ButtonProps {
                            disabled: self.generating_setup_code,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| {
                            settings.generate_setup_code(bridge_id.clone(), cx)
                        },
                    )),
                )
                .into_any_element();
        };
        let command = setup_code_command(&code);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:minecraftBridge.setupRunCommand")),
            )
            .child(
                div()
                    .typography(TypographyLevel::H6)
                    .font_family(monospace_font())
                    .child(t_args(
                        "settings:minecraftBridge.setupCommand",
                        &[("code", &code)],
                    )),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t_args(
                        "settings:minecraftBridge.setupServerIdHint",
                        &[("code", &code)],
                    )),
            )
            .child(
                div().flex().flex_row().child(
                    small_button(
                        "bridge-copy-setup-command",
                        if self.copied == Some(CopiedSetting::Command) {
                            t("settings:minecraftBridge.copied")
                        } else {
                            t("settings:minecraftBridge.copyCommand")
                        },
                        ButtonProps {
                            variant: Variant::Soft,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| {
                            settings.copy(command.clone(), CopiedSetting::Command, cx)
                        },
                    )),
                ),
            )
            .into_any_element()
    }

    pub(super) fn setup_server_modal(
        &self,
        bridge_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let danger = cx.theme().colors.danger;
        let success = cx.theme().colors.success;
        let width = f32::from(window.viewport_size().width) * SETUP_MODAL_WIDTH_FRACTION;
        let redeem_disabled =
            self.redeeming_setup_code || self.setup_redeem_input.read(cx).text().trim().is_empty();
        let bold = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(t(key))
        };
        let generate = self.setup_code_block(bridge_id.clone(), cx);
        let redeem_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-setup-code".into(),
                label: t("settings:minecraftBridge.setupCodeLabel").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.setup_redeem_input,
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
                    .child(modal_title(t("settings:minecraftBridge.setupTitle"), None))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.muted)
                            .child(t("settings:minecraftBridge.setupHint")),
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
                    .child(bold("settings:minecraftBridge.setupPathGame"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .gap(theme_spacing(1.0))
                            .child(div().flex_1().min_w_0().child(redeem_field))
                            .child(
                                small_button(
                                    "bridge-setup-redeem",
                                    if self.redeeming_setup_code {
                                        t("settings:minecraftBridge.setupRedeeming")
                                    } else {
                                        t("settings:minecraftBridge.setupRedeem")
                                    },
                                    ButtonProps {
                                        disabled: redeem_disabled,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    move |settings, _event, _window, cx| {
                                        settings.redeem_setup_code(bridge_id.clone(), cx)
                                    },
                                )),
                            ),
                    )
                    .when_some(self.paired_server_id.clone(), |column, server_id| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(success)
                                .child(t_args(
                                    "settings:minecraftBridge.setupRedeemed",
                                    &[("serverId", &server_id)],
                                )),
                        )
                    }),
            )
            .child(
                Button::new(
                    "bridge-setup-close",
                    t("common:close"),
                    soft_props(Color::Neutral),
                )
                .on_click(cx.listener(|settings, _event, _window, cx| settings.close_modal(cx))),
            )
            .into_any_element()
    }
}
