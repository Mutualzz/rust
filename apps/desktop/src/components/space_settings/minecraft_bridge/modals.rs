use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use mutualzz_client::bridges::{
    BRIDGE_LIMIT, BridgeSettingsTab, owned_bridge_count, sanitize_server_id,
};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Modal, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::{modal_card, modal_title};

use super::{BridgeSettingsModal, MinecraftBridgeSettings};

const CREATE_MODAL_WIDTH_FRACTION: f32 = 0.35;

impl MinecraftBridgeSettings {
    pub(super) fn open_modal(&mut self, modal: BridgeSettingsModal, cx: &mut Context<Self>) {
        self.modal = Some(modal);
        self.modal_pending = false;
        self.modal_error = None;
        cx.notify();
    }

    pub(super) fn open_create(&mut self, cx: &mut Context<Self>) {
        if owned_bridge_count(self.bridges(cx)) >= BRIDGE_LIMIT {
            return;
        }
        self.create_name
            .update(cx, |input, cx| input.clear_content(cx));
        self.create_server_id
            .update(cx, |input, cx| input.clear_content(cx));
        self.open_modal(BridgeSettingsModal::Create, cx);
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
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
                        settings.bind_server_id = created.plugin_config.server_id.clone();
                        settings.fresh_config = Some(created.plugin_config);
                        settings.selected_bridge_id = Some(created.id);
                        settings.tab = BridgeSettingsTab::Bridges;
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
                    settings.on_bridge_removed(&bridge_id, cx);
                    settings.modal = None;
                }
            },
            cx,
        );
    }

    fn leave_bridge(&mut self, bridge_id: String, cx: &mut Context<Self>) {
        self.modal_pending = true;
        let rest = self.rest.clone();
        let request_id = bridge_id.clone();
        self.run_mutation(
            async move { rest.leave_bridge(&request_id).await },
            move |settings, result, cx| {
                settings.modal_pending = false;
                if result.is_ok() {
                    Self::leave_list_cache(&bridge_id, cx);
                    settings.on_bridge_removed(&bridge_id, cx);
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

    fn modal_buttons(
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

    pub(super) fn modal_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.modal.clone()?;
        let text_colors = cx.theme().typography.colors;
        let danger = cx.theme().colors.danger;
        let weak = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = weak.update(cx, |settings, cx| settings.close_modal(cx));
        });
        let secondary_line = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.secondary)
                .child(text)
        };
        let card = match modal {
            BridgeSettingsModal::Create => {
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
                            .child(secondary_line(t("settings:minecraftBridge.getStartedHint")))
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
            }
            BridgeSettingsModal::Delete { bridge_id, name } => {
                let pending = self.modal_pending;
                modal_card(false, window, cx)
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(5.0))
                            .child(modal_title(
                                t_args("settings:minecraftBridge.deleteTitle", &[("name", &name)]),
                                None,
                            ))
                            .child(secondary_line(t_args(
                                "settings:minecraftBridge.deleteConfirm",
                                &[("name", &name)],
                            ))),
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
            }
            BridgeSettingsModal::Unlink { name, uuid } => {
                let pending = self.modal_pending;
                modal_card(false, window, cx)
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(crate::components::minecraft::minecraft_avatar::minecraft_avatar(
                                Some(&uuid),
                                crate::components::minecraft::minecraft_avatar::MINECRAFT_AVATAR_LARGE,
                                cx,
                            ))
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
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .child(t_args(
                                                "settings:minecraftBridge.unlinkConfirm",
                                                &[("name", &name)],
                                            )),
                                    ),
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
                                .on_click(cx.listener(|settings, _event, _window, cx| {
                                    settings.close_modal(cx)
                                })),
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
                                .on_click(cx.listener(|settings, _event, _window, cx| {
                                    settings.unlink_minecraft(cx)
                                })),
                            ),
                    )
            }
            BridgeSettingsModal::Leave { bridge_id, name } => {
                let pending = self.modal_pending;
                modal_card(false, window, cx)
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(5.0))
                            .child(modal_title(
                                t_args("settings:minecraftBridge.leaveTitle", &[("name", &name)]),
                                None,
                            ))
                            .child(secondary_line(t_args(
                                "settings:minecraftBridge.leaveConfirm",
                                &[("name", &name)],
                            )))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(text_colors.muted)
                                    .child(t("settings:minecraftBridge.leaveRejoinHint")),
                            ),
                    )
                    .child(self.modal_buttons(
                        if pending {
                            t("settings:minecraftBridge.leaving")
                        } else {
                            t("settings:minecraftBridge.leave")
                        },
                        Some(Color::Danger),
                        pending,
                        move |settings, cx| settings.leave_bridge(bridge_id.clone(), cx),
                        cx,
                    ))
            }
        };
        Some(Modal::new("bridge-settings-modal", on_close, card).into_any_element())
    }
}
