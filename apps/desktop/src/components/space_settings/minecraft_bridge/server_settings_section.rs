use gpui::{
    AnyElement, Context, Entity, FontWeight, SharedString, Subscription, Window, div, prelude::*,
};
use mutualzz_client::bridges::{
    BAN_COMMAND_MAX, BridgeServerSettings, BridgeServerSettingsPatch, SpaceBridgeDetail,
    ban_command_error,
};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui::{
    ActiveTheme, ButtonProps, DividerColor, DividerProps, InputState, InputStateEvent,
    StyledTypography, divider,
};
use mutualzz_ui_core::{TypographyColor, TypographyLevel, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};
use crate::stores::{gateway_requests, query_client};

use super::bridge_header::small_button;
use super::{MinecraftBridgeSettings, detail_key};

const SECTION_SPACING: f32 = 2.0;
const COMMANDS_SPACING: f32 = 1.5;
const DIVIDER_OPACITY: f32 = 0.25;

pub(super) struct CommandDrafts {
    ban: Entity<InputState>,
    unban: Entity<InputState>,
    saved_ban: String,
    saved_unban: String,
    _subscriptions: [Subscription; 2],
}

#[derive(Clone, Copy)]
enum SettingsToggle {
    InventorySync,
    RemoteModeration,
    RemoteInventoryEdit,
}

impl SettingsToggle {
    fn patch(self, checked: bool) -> BridgeServerSettingsPatch {
        let mut patch = BridgeServerSettingsPatch::default();
        match self {
            SettingsToggle::InventorySync => patch.inventory_sync = Some(checked),
            SettingsToggle::RemoteModeration => patch.remote_moderation = Some(checked),
            SettingsToggle::RemoteInventoryEdit => patch.remote_inventory_edit = Some(checked),
        }
        patch
    }
}

fn command_input(
    value: &str,
    window: &mut Window,
    cx: &mut Context<MinecraftBridgeSettings>,
) -> Entity<InputState> {
    let input = cx.new(|cx| InputState::new(cx).with_max_length(BAN_COMMAND_MAX));
    input.update(cx, |input, cx| {
        input.set_content(value.to_owned(), window, cx)
    });
    input
}

impl MinecraftBridgeSettings {
    pub(super) fn sync_command_drafts(
        &mut self,
        detail: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for server in &detail.servers {
            let Some(settings) = server.settings.as_ref() else {
                continue;
            };
            match self.command_drafts.get_mut(&server.server_id) {
                Some(drafts) => {
                    if drafts.saved_ban != settings.ban_command
                        || drafts.saved_unban != settings.unban_command
                    {
                        drafts.saved_ban = settings.ban_command.clone();
                        drafts.saved_unban = settings.unban_command.clone();
                        let ban = drafts.ban.clone();
                        let unban = drafts.unban.clone();
                        let ban_value = settings.ban_command.clone();
                        let unban_value = settings.unban_command.clone();
                        ban.update(cx, |input, cx| input.set_content(ban_value, window, cx));
                        unban.update(cx, |input, cx| input.set_content(unban_value, window, cx));
                    }
                }
                None => {
                    let ban = command_input(&settings.ban_command, window, cx);
                    let unban = command_input(&settings.unban_command, window, cx);
                    let ban_subscription = cx
                        .subscribe(&ban, |_settings, _input, _event: &InputStateEvent, cx| {
                            cx.notify()
                        });
                    let unban_subscription = cx
                        .subscribe(&unban, |_settings, _input, _event: &InputStateEvent, cx| {
                            cx.notify()
                        });
                    self.command_drafts.insert(
                        server.server_id.clone(),
                        CommandDrafts {
                            ban,
                            unban,
                            saved_ban: settings.ban_command.clone(),
                            saved_unban: settings.unban_command.clone(),
                            _subscriptions: [ban_subscription, unban_subscription],
                        },
                    );
                }
            }
        }
    }

    fn update_server_settings(
        &mut self,
        bridge_id: String,
        server_id: String,
        patch: BridgeServerSettingsPatch,
        cx: &mut Context<Self>,
    ) {
        if self.settings_pending.contains_key(&server_id) {
            return;
        }
        let mut payload = serde_json::to_value(&patch).unwrap_or_default();
        if let Some(fields) = payload.as_object_mut() {
            fields.insert("bridgeId".to_owned(), bridge_id.into());
            fields.insert("serverId".to_owned(), server_id.clone().into());
        }
        self.settings_pending.insert(server_id.clone(), patch);
        let request = gateway_requests::request(Opcode::BridgeServerSettings, payload, cx);
        let space_id = self.space_id.clone();
        self.finish_gateway_request(
            request,
            move |settings, result, cx| {
                settings.settings_pending.remove(&server_id);
                match result {
                    Ok(ack) => {
                        settings.error = None;
                        let saved = ack.get("settings").cloned().and_then(|value| {
                            serde_json::from_value::<BridgeServerSettings>(value).ok()
                        });
                        if let Some(saved) = saved {
                            query_client::update_data::<Option<SpaceBridgeDetail>>(
                                &detail_key(&space_id),
                                |detail| {
                                    if let Some(server) = detail.as_mut().and_then(|detail| {
                                        detail
                                            .servers
                                            .iter_mut()
                                            .find(|server| server.server_id == server_id)
                                    }) {
                                        server.settings = Some(saved);
                                    }
                                },
                                cx,
                            );
                        }
                    }
                    Err(error) => settings.error = Some(error),
                }
            },
            cx,
        );
    }

    fn settings_toggle(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        toggle: SettingsToggle,
        shown: &BridgeServerSettings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (key, title, hint, checked) = match toggle {
            SettingsToggle::InventorySync => (
                "inventory-sync",
                "settings:minecraftBridge.inventorySyncTitle",
                "settings:minecraftBridge.inventorySyncHint",
                shown.inventory_sync,
            ),
            SettingsToggle::RemoteModeration => (
                "remote-moderation",
                "settings:minecraftBridge.remoteModerationTitle",
                "settings:minecraftBridge.remoteModerationHint",
                shown.remote_moderation,
            ),
            SettingsToggle::RemoteInventoryEdit => (
                "remote-inventory-edit",
                "settings:minecraftBridge.remoteInventoryEditTitle",
                "settings:minecraftBridge.remoteInventoryEditHint",
                shown.remote_inventory_edit,
            ),
        };
        let bridge_id = detail.bridge.id.clone();
        let toggle_server_id = server_id.to_owned();
        let entity = cx.entity().downgrade();
        settings_toggle_row_with(
            SharedString::from(format!("server-{key}-{server_id}")),
            ToggleRowProps {
                title: t(title).into(),
                description: Some(t(hint).into()),
                checked,
                disabled: self.settings_pending.contains_key(server_id),
                before_switch: None,
                description_danger: None,
            },
            move |checked, _window, cx| {
                let _ = entity.update(cx, |settings, cx| {
                    settings.update_server_settings(
                        bridge_id.clone(),
                        toggle_server_id.clone(),
                        toggle.patch(checked),
                        cx,
                    )
                });
            },
            cx,
        )
        .into_any_element()
    }

    fn command_fields(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        settings: &BridgeServerSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let drafts = self.command_drafts.get(server_id)?;
        let ban = drafts.ban.clone();
        let unban = drafts.unban.clone();
        let ban_text = ban.read(cx).text().to_owned();
        let unban_text = unban.read(cx).text().to_owned();
        let ban_error = ban_command_error(&ban_text);
        let unban_error = ban_command_error(&unban_text);
        let pending = self.settings_pending.contains_key(server_id);
        let changed =
            ban_text.trim() != settings.ban_command || unban_text.trim() != settings.unban_command;
        let save_disabled = pending || !changed || ban_error.is_some() || unban_error.is_some();
        let shown_ban_error = (ban_text != settings.ban_command)
            .then_some(ban_error)
            .flatten();
        let shown_unban_error = (unban_text != settings.unban_command)
            .then_some(unban_error)
            .flatten();
        let bridge_id = detail.bridge.id.clone();
        let save_server_id = server_id.to_owned();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(COMMANDS_SPACING))
                .child(input_with_label(
                    InputWithLabelProps {
                        id: SharedString::from(format!("ban-command-{server_id}")).into(),
                        label: t("settings:minecraftBridge.banCommandLabel").into(),
                        description: Some(t("settings:minecraftBridge.banCommandHint").into()),
                        required: false,
                        api_error: shown_ban_error.map(SharedString::from),
                        disabled: false,
                        end_decorator: None,
                    },
                    &ban,
                    window,
                    cx,
                ))
                .child(input_with_label(
                    InputWithLabelProps {
                        id: SharedString::from(format!("unban-command-{server_id}")).into(),
                        label: t("settings:minecraftBridge.unbanCommandLabel").into(),
                        description: None,
                        required: false,
                        api_error: shown_unban_error.map(SharedString::from),
                        disabled: false,
                        end_decorator: None,
                    },
                    &unban,
                    window,
                    cx,
                ))
                .child(
                    div().flex().flex_row().justify_end().child(
                        small_button(
                            format!("server-commands-save-{server_id}"),
                            if pending {
                                t("settings:minecraftBridge.savingCommands")
                            } else {
                                t("settings:minecraftBridge.saveCommands")
                            },
                            ButtonProps {
                                disabled: save_disabled,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.update_server_settings(
                                    bridge_id.clone(),
                                    save_server_id.clone(),
                                    BridgeServerSettingsPatch {
                                        ban_command: Some(ban_text.trim().to_owned()),
                                        unban_command: Some(unban_text.trim().to_owned()),
                                        ..BridgeServerSettingsPatch::default()
                                    },
                                    cx,
                                )
                            },
                        )),
                    ),
                )
                .into_any_element(),
        )
    }

    pub(super) fn server_settings_section(
        &self,
        detail: &SpaceBridgeDetail,
        server_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let settings = detail.server(server_id)?.settings.clone()?;
        let shown = match self.settings_pending.get(server_id) {
            Some(patch) => patch.apply(&settings),
            None => settings.clone(),
        };
        let muted = cx.theme().typography.colors.muted;
        let separator = |cx: &mut Context<Self>| {
            divider(
                DividerProps {
                    line_color: DividerColor::Typography(TypographyColor::Muted),
                    ..DividerProps::default()
                },
                cx,
            )
            .opacity(DIVIDER_OPACITY)
            .into_any_element()
        };

        let mut children = vec![
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .child(t("settings:minecraftBridge.serverSettingsTitle"))
                .into_any_element(),
        ];
        if !detail.is_server_online(server_id) {
            children.push(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.serverSettingsOffline"))
                    .into_any_element(),
            );
        }
        children.push(self.settings_toggle(
            detail,
            server_id,
            SettingsToggle::InventorySync,
            &shown,
            cx,
        ));
        children.push(separator(cx));
        children.push(self.settings_toggle(
            detail,
            server_id,
            SettingsToggle::RemoteModeration,
            &shown,
            cx,
        ));
        if shown.remote_moderation
            && let Some(fields) = self.command_fields(detail, server_id, &settings, window, cx)
        {
            children.push(fields);
        }
        children.push(separator(cx));
        children.push(self.settings_toggle(
            detail,
            server_id,
            SettingsToggle::RemoteInventoryEdit,
            &shown,
            cx,
        ));

        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(SECTION_SPACING))
                .children(children)
                .into_any_element(),
        )
    }
}
