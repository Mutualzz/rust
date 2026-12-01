use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use mutualzz_client::bridges::sanitize_server_id;
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Modal, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::stores::gateway_requests;

use super::{BridgeSettingsModal, MinecraftBridgeSettings};

const CREATE_MODAL_WIDTH_FRACTION: f32 = 0.35;
const DELETE_MODAL_WIDTH: f32 = 460.0;
const DELETE_MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;

impl MinecraftBridgeSettings {
    pub(super) fn open_modal(
        &mut self,
        modal: BridgeSettingsModal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &modal {
            BridgeSettingsModal::LinkAccount { .. } => {
                self.generated_code = None;
                self.redeem_input
                    .update(cx, |input, cx| input.clear_content(cx));
            }
            BridgeSettingsModal::SetupServer { .. } => {
                self.setup_code = None;
                self.paired_server_id = None;
                self.pairings_at_setup_open = crate::stores::bridge_queries::pairing_count(cx);
                self.setup_redeem_input
                    .update(cx, |input, cx| input.clear_content(cx));
            }
            BridgeSettingsModal::DiscordBinding { binding, .. } => {
                self.prepare_discord_modal(binding.as_ref(), window, cx)
            }
            BridgeSettingsModal::VoiceBinding { binding, .. } => {
                self.prepare_voice_modal(binding.as_ref(), window, cx)
            }
            BridgeSettingsModal::Create
            | BridgeSettingsModal::Delete { .. }
            | BridgeSettingsModal::Unlink { .. }
            | BridgeSettingsModal::RemoveServer { .. } => {}
        }
        self.modal = Some(modal);
        self.modal_pending = false;
        self.modal_error = None;
        cx.notify();
    }

    pub(super) fn open_create(&mut self, cx: &mut Context<Self>) {
        self.create_name
            .update(cx, |input, cx| input.clear_content(cx));
        self.create_server_id
            .update(cx, |input, cx| input.clear_content(cx));
        self.modal = Some(BridgeSettingsModal::Create);
        self.modal_pending = false;
        self.modal_error = None;
        cx.notify();
    }

    pub(super) fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.modal_pending {
            return;
        }
        self.modal = None;
        cx.notify();
    }

    fn create_bridge(&mut self, cx: &mut Context<Self>) {
        let server_id = sanitize_server_id(self.create_server_id.read(cx).text());
        if server_id.trim().is_empty() || self.modal_pending {
            return;
        }
        let name = Some(self.create_name.read(cx).text().trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| t("settings:minecraftBridge.namePlaceholder"));
        self.modal_pending = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.create_space_bridge(&space_id, &name, &server_id).await },
            |settings, result, cx| {
                settings.modal_pending = false;
                match result {
                    Ok(created) => {
                        settings.invalidate_space_bridge(cx);
                        settings.error = None;
                        settings.fresh_config = Some(created.plugin_config);
                        settings.show_servers(cx);
                        settings.modal = None;
                    }
                    Err(error) => settings.modal_error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn delete_bridge(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        self.modal_pending = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.delete_space_bridge(&space_id).await },
            move |settings, result, cx| {
                settings.modal_pending = false;
                if result.is_ok() {
                    settings.invalidate_space_bridge(cx);
                    settings.reset_after_bridge_delete(&bridge_id, cx);
                    settings.modal = None;
                }
            },
            cx,
        );
    }

    fn unlink_minecraft(&mut self, cx: &mut Context<Self>) {
        self.modal_pending = true;
        let rest = self.rest.clone();
        self.run_mutation(
            async move { rest.unlink_minecraft().await },
            |settings, result, cx| {
                settings.modal_pending = false;
                if result.is_ok() {
                    crate::stores::query_client::set_data::<
                        Option<mutualzz_client::bridges::MinecraftLink>,
                    >(
                        &super::link_key(),
                        None,
                        mutualzz_client::query::QueryOptions::default(),
                        cx,
                    );
                    settings.modal = None;
                }
            },
            cx,
        );
    }

    fn remove_server(&mut self, bridge_id: String, server_id: String, cx: &mut Context<Self>) {
        if self.modal_pending {
            return;
        }
        self.modal_pending = true;
        let request = gateway_requests::request(
            Opcode::BridgeServerRemove,
            serde_json::json!({ "bridgeId": bridge_id, "serverId": server_id }),
            cx,
        );
        self.finish_gateway_request(
            request,
            move |settings, result, _cx| {
                settings.modal_pending = false;
                match result {
                    Ok(_) => {
                        settings.server_drafts.remove(&server_id);
                        settings.modal = None;
                    }
                    Err(error) => settings.modal_error = Some(error),
                }
            },
            cx,
        );
    }

    fn remove_server_modal(
        &self,
        bridge_id: String,
        server_id: String,
        server_name: &str,
        own_token: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let warning = cx.theme().colors.warning;
        let danger = cx.theme().colors.danger;
        let pending = self.modal_pending;
        let max_width = f32::from(window.viewport_size().width) * DELETE_MODAL_MAX_WIDTH_FRACTION;
        let (token_key, token_color) = if own_token {
            ("settings:minecraftBridge.removeServerOwnToken", muted)
        } else {
            ("settings:minecraftBridge.removeServerSharedToken", warning)
        };
        modal_card(false, window, cx)
            .w(px(DELETE_MODAL_WIDTH))
            .max_w(px(max_width))
            .gap(theme_spacing(2.0))
            .child(modal_title(
                t_args(
                    "settings:minecraftBridge.removeServerTitle",
                    &[("name", &server_name)],
                ),
                None,
            ))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("settings:minecraftBridge.removeServerBody")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(token_color)
                    .child(t(token_key)),
            )
            .when_some(self.modal_error.clone(), |card, error| {
                card.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .child(self.modal_buttons(
                if pending {
                    t("settings:minecraftBridge.removingServer")
                } else {
                    t("settings:minecraftBridge.removeServerConfirm")
                },
                Some(Color::Danger),
                pending,
                move |settings, cx| {
                    settings.remove_server(bridge_id.clone(), server_id.clone(), cx)
                },
                cx,
            ))
            .into_any_element()
    }

    pub(super) fn modal_buttons(
        &self,
        confirm_label: String,
        confirm_color: Option<Color>,
        confirm_disabled: bool,
        on_confirm: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.25))
            .child(
                Button::new(
                    "bridge-modal-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        expand: true,
                        disabled: self.modal_pending,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(|settings, _event, _window, cx| settings.close_modal(cx))),
            )
            .child(
                Button::new(
                    "bridge-modal-confirm",
                    confirm_label,
                    ButtonProps {
                        color: confirm_color.map_or(button::default_props().color, Into::into),
                        expand: true,
                        disabled: confirm_disabled,
                        ..button::default_props()
                    },
                )
                .on_click(
                    cx.listener(move |settings, _event, _window, cx| on_confirm(settings, cx)),
                ),
            )
            .into_any_element()
    }

    fn create_modal(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let danger = cx.theme().colors.danger;
        let can_create = !self.create_server_id.read(cx).text().trim().is_empty();
        let width = f32::from(window.viewport_size().width) * CREATE_MODAL_WIDTH_FRACTION;
        let name_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-create-name".into(),
                label: t("settings:minecraftBridge.name").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.create_name,
            window,
            cx,
        );
        let server_field = input_with_label(
            InputWithLabelProps {
                id: "bridge-create-server-id".into(),
                label: t("settings:minecraftBridge.serverId").into(),
                description: Some(t("settings:minecraftBridge.serverIdHint").into()),
                required: true,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.create_server_id,
            window,
            cx,
        );
        let pending = self.modal_pending;
        modal_card(false, window, cx)
            .w(px(width))
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(5.0))
                    .child(modal_title(t("settings:minecraftBridge.createTitle"), None))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.secondary)
                            .child(t("settings:minecraftBridge.getStartedHint")),
                    )
                    .when_some(self.modal_error.clone(), |column, error| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(danger)
                                .child(error),
                        )
                    })
                    .child(name_field)
                    .child(server_field),
            )
            .child(self.modal_buttons(
                if pending {
                    t("settings:minecraftBridge.creating")
                } else {
                    t("settings:minecraftBridge.create")
                },
                None,
                pending || !can_create,
                |settings, cx| settings.create_bridge(cx),
                cx,
            ))
            .into_any_element()
    }

    fn delete_modal(
        &self,
        bridge_id: String,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let secondary = cx.theme().typography.colors.secondary;
        let pending = self.modal_pending;
        let max_width = f32::from(window.viewport_size().width) * DELETE_MODAL_MAX_WIDTH_FRACTION;
        let paragraph = |key: &str| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(secondary)
                .child(t(key))
        };
        modal_card(false, window, cx)
            .w(px(DELETE_MODAL_WIDTH))
            .max_w(px(max_width))
            .gap(theme_spacing(5.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(5.0))
                    .child(modal_title(
                        t_args("settings:minecraftBridge.deleteTitle", &[("name", &name)]),
                        None,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.0))
                            .child(paragraph("settings:minecraftBridge.deleteEverything"))
                            .child(paragraph("settings:minecraftBridge.deleteArchiveHint")),
                    ),
            )
            .child(self.modal_buttons(
                if pending {
                    t("settings:minecraftBridge.deleting")
                } else {
                    t("settings:minecraftBridge.delete")
                },
                Some(Color::Danger),
                pending,
                move |settings, cx| settings.delete_bridge(bridge_id.clone(), cx),
                cx,
            ))
            .into_any_element()
    }

    fn unlink_modal(
        &self,
        name: &str,
        uuid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pending = self.modal_pending;
        modal_card(false, window, cx)
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(
                        crate::components::minecraft::minecraft_avatar::minecraft_avatar(
                            Some(uuid),
                            crate::components::minecraft::minecraft_avatar::MINECRAFT_AVATAR_LARGE,
                            cx,
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .min_w_0()
                            .child(modal_title(
                                t_args("settings:minecraftBridge.unlinkTitle", &[("name", &name)]),
                                None,
                            ))
                            .child(div().typography(TypographyLevel::BodyMd).child(t_args(
                                "settings:minecraftBridge.unlinkConfirm",
                                &[("name", &name)],
                            ))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(theme_spacing(1.25))
                    .child(
                        Button::new(
                            "bridge-unlink-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                variant: Variant::Plain,
                                disabled: pending,
                                ..button::default_props()
                            },
                        )
                        .on_click(
                            cx.listener(|settings, _event, _window, cx| settings.close_modal(cx)),
                        ),
                    )
                    .child(
                        Button::new(
                            "bridge-unlink-confirm",
                            if pending {
                                t("settings:minecraftBridge.unlinking")
                            } else {
                                t("settings:minecraftBridge.unlink")
                            },
                            ButtonProps {
                                color: Color::Danger.into(),
                                disabled: pending,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |settings, _event, _window, cx| settings.unlink_minecraft(cx),
                        )),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn modal_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.modal.clone()?;
        let weak = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = weak.update(cx, |settings, cx| settings.close_modal(cx));
        });
        let card = match modal {
            BridgeSettingsModal::Create => self.create_modal(window, cx),
            BridgeSettingsModal::Delete { bridge_id, name } => {
                self.delete_modal(bridge_id, &name, window, cx)
            }
            BridgeSettingsModal::Unlink { name, uuid } => {
                self.unlink_modal(&name, &uuid, window, cx)
            }
            BridgeSettingsModal::LinkAccount { bridge_id } => {
                self.link_account_modal(bridge_id, window, cx)
            }
            BridgeSettingsModal::SetupServer { bridge_id } => {
                self.setup_server_modal(bridge_id, window, cx)
            }
            BridgeSettingsModal::RemoveServer {
                bridge_id,
                server_id,
                server_name,
                own_token,
            } => {
                self.remove_server_modal(bridge_id, server_id, &server_name, own_token, window, cx)
            }
            BridgeSettingsModal::DiscordBinding {
                server_id,
                server_name,
                binding,
            } => self.discord_binding_modal(server_id, &server_name, binding.as_ref(), window, cx),
            BridgeSettingsModal::VoiceBinding {
                server_id,
                server_name,
                binding,
            } => self.voice_binding_modal(server_id, &server_name, binding.as_ref(), window, cx),
        };
        Some(Modal::new("bridge-settings-modal", on_close, card).into_any_element())
    }
}
