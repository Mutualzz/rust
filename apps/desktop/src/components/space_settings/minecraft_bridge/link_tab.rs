use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use mutualzz_client::bridges::{MinecraftLink, SpaceBridgeDetail, link_code_command};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, StyledTypography, divider,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::minecraft::minecraft_avatar::{MINECRAFT_AVATAR_LARGE, minecraft_avatar};

use super::parts::outlined_card;
use super::{BridgeSettingsModal, CopiedSetting, MinecraftBridgeSettings};

const CARD_TITLE_SIZE: f32 = 18.0;
const DIVIDER_OPACITY: f32 = 0.4;

impl MinecraftBridgeSettings {
    fn generate_link_code(&mut self, cx: &mut Context<Self>) {
        self.generating_code = true;
        let rest = self.rest.clone();
        let bridge_id = self.selected_bridge_id.clone();
        self.run_mutation(
            async move { rest.create_link_code(bridge_id.as_deref()).await },
            |settings, result, cx| {
                settings.generating_code = false;
                match result {
                    Ok(created) => {
                        settings.error = None;
                        if let Some(code) = created.code {
                            settings.generated_code = Some(code);
                        }
                        crate::stores::query_client::invalidate(&["me", "bridges", "link"], cx);
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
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
                        settings.error = None;
                        settings
                            .redeem_input
                            .update(cx, |input, cx| input.clear_content(cx));
                        crate::stores::query_client::invalidate(&["me", "bridges", "link"], cx);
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
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn linked_account(&self, link: &MinecraftLink, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let modal = BridgeSettingsModal::Unlink {
            name: link.minecraft_name.clone(),
            uuid: link.minecraft_uuid.clone(),
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(minecraft_avatar(
                        Some(&link.minecraft_uuid),
                        MINECRAFT_AVATAR_LARGE,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t_args(
                                        "settings:minecraftBridge.linkedAs",
                                        &[("name", &link.minecraft_name)],
                                    )),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(t_args(
                                        "settings:minecraftBridge.linkedUuid",
                                        &[("uuid", &link.minecraft_uuid)],
                                    )),
                            ),
                    ),
            )
            .child(
                div().flex().flex_row().child(
                    Button::new(
                        "bridge-unlink",
                        t("settings:minecraftBridge.unlink"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            color: Color::Danger.into(),
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| settings.open_modal(modal.clone(), cx),
                    )),
                ),
            )
            .into_any_element()
    }

    fn link_forms(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let success = cx.theme().colors.success;
        let bold = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(t(key))
                .into_any_element()
        };
        let mut children =
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(success)
                    .child(t("settings:minecraftBridge.hubConnected"))
                    .into_any_element(),
                bold("settings:minecraftBridge.linkPathApp"),
                div()
                    .flex()
                    .flex_row()
                    .child(
                        Button::new(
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
                            |settings, _event, _window, cx| settings.generate_link_code(cx),
                        )),
                    )
                    .into_any_element(),
            ];
        if let Some(code) = self.generated_code.clone() {
            let command = link_code_command(&code);
            children.push(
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
                            .font_family(MONOSPACE_FONT)
                            .child(t_args(
                                "settings:minecraftBridge.codeCommand",
                                &[("code", &code)],
                            )),
                    )
                    .child(
                        div().flex().flex_row().child(
                            Button::new(
                                "bridge-copy-code",
                                if self.copied == Some(CopiedSetting::Code) {
                                    t("settings:minecraftBridge.copied")
                                } else {
                                    t("settings:minecraftBridge.copyConfig")
                                },
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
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
                    .into_any_element(),
            );
        }
        let redeem_disabled =
            self.redeeming_code || self.redeem_input.read(cx).text().trim().is_empty();
        children.push(
            div()
                .opacity(DIVIDER_OPACITY)
                .child(divider(
                    DividerProps {
                        line_color: DividerColor::Typography(TypographyColor::Muted),
                        ..DividerProps::default()
                    },
                    cx,
                ))
                .into_any_element(),
        );
        children.push(bold("settings:minecraftBridge.linkPathGame"));
        children.push(input_with_label(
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
        ));
        children.push(
            div()
                .flex()
                .flex_row()
                .child(
                    Button::new(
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
                    .on_click(
                        cx.listener(|settings, _event, _window, cx| settings.redeem_link_code(cx)),
                    ),
                )
                .into_any_element(),
        );
        children
    }

    pub(super) fn link_tab(
        &mut self,
        bridges: &[SpaceBridgeDetail],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let warning = cx.theme().colors.warning;
        let link = self.link(cx);
        let has_bridge = !bridges.is_empty();
        let any_hub_connected = bridges.iter().any(|bridge| bridge.bridge.hub_connected);
        let muted_line = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.muted)
                .child(t(key))
                .into_any_element()
        };
        let go_to_setup = || {
            div()
                .flex()
                .flex_row()
                .child(
                    Button::new(
                        "bridge-link-go-to-setup",
                        t("settings:minecraftBridge.goToSetup"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(|settings, _event, _window, cx| {
                        settings
                            .select_tab(mutualzz_client::bridges::BridgeSettingsTab::Bridges, cx)
                    })),
                )
                .into_any_element()
        };
        let body: Vec<AnyElement> = match (&link, has_bridge, any_hub_connected) {
            (None, false, _) => vec![
                muted_line("settings:minecraftBridge.linkNeedsBridge"),
                go_to_setup(),
            ],
            (Some(link), _, _) => vec![self.linked_account(link, cx)],
            (None, true, false) => vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(warning)
                    .child(t("settings:minecraftBridge.hubDisconnected"))
                    .into_any_element(),
                muted_line("settings:minecraftBridge.linkRequiresHub"),
                go_to_setup(),
            ],
            (None, true, true) => self.link_forms(window, cx),
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(
                outlined_card(cx)
                    .gap(theme_spacing(2.0))
                    .py(theme_spacing(2.5))
                    .px(theme_spacing(4.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .text_size(px(CARD_TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(t("settings:minecraftBridge.linkTitle")),
                    )
                    .child(muted_line("settings:minecraftBridge.linkHint"))
                    .children(body),
            )
            .into_any_element()
    }
}
