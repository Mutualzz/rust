use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use mutualzz_client::bridges::{MinecraftLink, SpaceBridgeDetail};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, StyledTypography, divider,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::stores::query_client;

use super::parts::{BRIDGE_CARD_SPACING, bridge_card};
use super::{BridgeSettingsModal, MinecraftBridgeSettings};

const BRIDGE_NAME_SIZE: f32 = 18.0;
pub(super) const DIVIDER_OPACITY: f32 = 0.4;

pub(super) fn small_button(
    id: impl Into<gpui::SharedString>,
    label: String,
    props: ButtonProps,
) -> Button {
    Button::new(
        id.into(),
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..props
        },
    )
}

pub(super) fn soft_props(color: Color) -> ButtonProps {
    ButtonProps {
        variant: Variant::Soft,
        color: color.into(),
        ..button::default_props()
    }
}

pub(super) fn muted_divider(cx: &gpui::App) -> AnyElement {
    div()
        .opacity(DIVIDER_OPACITY)
        .child(divider(
            DividerProps {
                line_color: DividerColor::Typography(TypographyColor::Muted),
                ..DividerProps::default()
            },
            cx,
        ))
        .into_any_element()
}

impl MinecraftBridgeSettings {
    fn on_bridge_updated(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.invalidate_space_bridge(cx);
        query_client::invalidate(&["me", "bridges"], cx);
    }

    fn start_bridge_rename(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_input
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.bridge_renaming = true;
        cx.notify();
    }

    fn rename_bridge(&mut self, name: String, cx: &mut Context<Self>) {
        self.renaming = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.rename_space_bridge(&space_id, &name).await },
            |settings, result, cx| {
                settings.renaming = false;
                match result {
                    Ok(()) => {
                        settings.on_bridge_updated(cx);
                        settings.bridge_renaming = false;
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn toggle_archive(&mut self, status: i64, cx: &mut Context<Self>) {
        self.archiving = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let next_status = if status == 1 { 0 } else { 1 };
        self.run_mutation(
            async move { rest.set_space_bridge_status(&space_id, next_status).await },
            |settings, result, cx| {
                settings.archiving = false;
                match result {
                    Ok(()) => settings.on_bridge_updated(cx),
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    fn rename_row(
        &self,
        bridge: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let trimmed_draft = self.rename_input.read(cx).text().trim().to_owned();
        let save_disabled =
            self.renaming || trimmed_draft.is_empty() || trimmed_draft == bridge.bridge.name;
        div()
            .flex()
            .flex_row()
            .items_end()
            .gap(theme_spacing(1.0))
            .child(div().flex_1().min_w_0().child(input_with_label(
                InputWithLabelProps {
                    id: "bridge-rename".into(),
                    label: t("settings:minecraftBridge.bridgeName").into(),
                    description: Some(t("settings:minecraftBridge.bridgeNameHint").into()),
                    required: false,
                    api_error: None,
                    disabled: false,
                    end_decorator: None,
                },
                &self.rename_input,
                window,
                cx,
            )))
            .child(
                small_button(
                    "bridge-rename-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        disabled: self.renaming,
                        ..soft_props(Color::Neutral)
                    },
                )
                .on_click(cx.listener(|settings, _event, _window, cx| {
                    settings.bridge_renaming = false;
                    cx.notify();
                })),
            )
            .child(
                small_button(
                    "bridge-rename-save",
                    t("settings:minecraftBridge.rename"),
                    ButtonProps {
                        disabled: save_disabled,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.rename_bridge(trimmed_draft.clone(), cx)
                })),
            )
            .into_any_element()
    }

    fn title_row(
        &self,
        bridge: &SpaceBridgeDetail,
        can_manage: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let summary = &bridge.bridge;
        let status_label = if !summary.hub_connected {
            t("settings:minecraftBridge.hubDisconnected")
        } else if summary.online_count > 0 {
            t_count(
                "settings:minecraftBridge.onlineCount",
                summary.online_count as i64,
                &[],
            )
        } else {
            t("settings:minecraftBridge.onlineNone")
        };
        let status = summary.status;
        let rename_name = summary.name.clone();
        let delete_modal = BridgeSettingsModal::Delete {
            bridge_id: summary.id.clone(),
            name: summary.name.clone(),
        };
        div()
            .flex()
            .flex_row()
            .items_center()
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
                            .text_size(px(BRIDGE_NAME_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(summary.name.clone()),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(status_label),
                    ),
            )
            .when(can_manage, |row| {
                row.child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_shrink_0()
                        .gap(theme_spacing(1.0))
                        .child(
                            small_button(
                                "bridge-rename-start",
                                t("settings:minecraftBridge.rename"),
                                soft_props(Color::Neutral),
                            )
                            .on_click(cx.listener(
                                move |settings, _event, window, cx| {
                                    settings.start_bridge_rename(rename_name.clone(), window, cx)
                                },
                            )),
                        )
                        .child(
                            small_button(
                                "bridge-archive",
                                if status == 1 {
                                    t("settings:minecraftBridge.restore")
                                } else {
                                    t("settings:minecraftBridge.archive")
                                },
                                ButtonProps {
                                    disabled: self.archiving,
                                    ..soft_props(Color::Warning)
                                },
                            )
                            .on_click(cx.listener(
                                move |settings, _event, _window, cx| {
                                    settings.toggle_archive(status, cx)
                                },
                            )),
                        )
                        .child(
                            small_button(
                                "bridge-delete",
                                t("settings:minecraftBridge.delete"),
                                soft_props(Color::Danger),
                            )
                            .on_click(cx.listener(
                                move |settings, _event, window, cx| {
                                    settings.open_modal(delete_modal.clone(), window, cx)
                                },
                            )),
                        ),
                )
            })
            .into_any_element()
    }

    pub(super) fn bridge_header(
        &mut self,
        bridge: &SpaceBridgeDetail,
        link: Option<&MinecraftLink>,
        can_manage: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top = if can_manage && self.bridge_renaming {
            self.rename_row(bridge, window, cx)
        } else {
            self.title_row(bridge, can_manage, cx)
        };
        let account = self.account_link_row(bridge, link, cx);
        bridge_card(
            BRIDGE_CARD_SPACING,
            vec![top, muted_divider(cx), account],
            cx,
        )
    }
}
