use gpui::{
    AnyElement, Context, FontWeight, ScrollEvent, SharedString, Window, div, prelude::*, px,
};
use mutualzz_client::bridges::{
    BRIDGE_LIMIT, BridgeBans, BridgeMembers, BridgeRole, PlayerModerationAction, PluginConfig,
    SpaceBridgeDetail, owned_bridge_count, plugin_config_template_yaml, plugin_config_yaml,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, HorizontalAlign, Input, InputProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};

use super::parts::{bridge_card, bridge_section, notice_card};
use super::{BridgeSettingsModal, CopiedSetting, MinecraftBridgeSettings, members_key};

const CARD_TITLE_SIZE: f32 = 18.0;
const MEMBERS_LIST_MAX_HEIGHT: f32 = 360.0;
const SERVER_NAME_MIN_WIDTH: f32 = 180.0;
const LAST_SEEN_FORMAT: &str = "M/D/YYYY, h:mm:ss A";
const BANNED_ON_FORMAT: &str = "M/D/YYYY";
const BAN_AVATAR_SIZE: f32 = 28.0;

fn small_button(id: impl Into<SharedString>, label: String, props: ButtonProps) -> Button {
    Button::new(
        id.into(),
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..props
        },
    )
}

fn format_last_seen(at: Option<&str>) -> Option<String> {
    let time = mutualzz_client::bridges::local_time(at?)?;
    Some(mutualzz_client::date_format::format_date(
        LAST_SEEN_FORMAT,
        &time,
    ))
}

fn card_title(text: String) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyMd)
        .text_size(px(CARD_TITLE_SIZE))
        .font_weight(FontWeight::BOLD)
        .child(text)
        .into_any_element()
}

impl MinecraftBridgeSettings {
    pub(super) fn tab_gate(
        &self,
        ready: bool,
        detail: Option<&SpaceBridgeDetail>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        if !ready {
            return notice_card(
                vec![
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:minecraftBridge.selectBridgeFirst"))
                        .into_any_element(),
                    div()
                        .flex()
                        .flex_row()
                        .child(
                            small_button(
                                "bridge-go-to-setup",
                                t("settings:minecraftBridge.goToSetup"),
                                button::default_props(),
                            )
                            .on_click(cx.listener(
                                |settings, _event, _window, cx| {
                                    settings.select_tab(
                                        mutualzz_client::bridges::BridgeSettingsTab::Bridges,
                                        cx,
                                    )
                                },
                            )),
                        )
                        .into_any_element(),
                ],
                cx,
            );
        }
        if detail.is_some_and(SpaceBridgeDetail::is_member) {
            return notice_card(
                vec![
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:minecraftBridge.adminOnlySettings"))
                        .into_any_element(),
                ],
                cx,
            );
        }
        div().into_any_element()
    }

    fn fresh_config_card(&self, config: &PluginConfig, cx: &mut Context<Self>) -> AnyElement {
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
            vec![
                card_title(t("settings:minecraftBridge.pluginStepsTitle")),
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(warning)
                    .child(t("settings:minecraftBridge.tokenOnce"))
                    .into_any_element(),
                muted_line("settings:minecraftBridge.pluginStep1"),
                muted_line("settings:minecraftBridge.pluginStep2"),
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_family(MONOSPACE_FONT)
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
                            button::default_props(),
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.copy(copy_yaml.clone(), CopiedSetting::Config, cx)
                            },
                        )),
                    )
                    .child(
                        Button::new(
                            "bridge-go-to-discord",
                            t("settings:minecraftBridge.goToDiscord"),
                            ButtonProps {
                                variant: Variant::Soft,
                                color: Color::Neutral.into(),
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |settings, _event, _window, cx| {
                                settings.select_tab(
                                    mutualzz_client::bridges::BridgeSettingsTab::Discord,
                                    cx,
                                )
                            },
                        )),
                    )
                    .into_any_element(),
                muted_line("settings:minecraftBridge.pluginStep3"),
            ],
            cx,
        )
    }

    fn bridge_row(
        &self,
        bridge: &SpaceBridgeDetail,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let summary = &bridge.bridge;
        let is_member = summary.role == Some(BridgeRole::Member);
        let online_label = if summary.online_count == 0 {
            t("settings:minecraftBridge.onlineNone")
        } else {
            t_count(
                "settings:minecraftBridge.onlineCount",
                summary.online_count as i64,
                &[],
            )
        };
        let caption = if is_member {
            Some(format!(
                "{} · {online_label}",
                t("settings:minecraftBridge.joinedViaMinecraft")
            ))
        } else if summary.hub_connected {
            Some(online_label)
        } else {
            None
        };
        let select_id = summary.id.clone();
        let modal = if is_member {
            BridgeSettingsModal::Leave {
                bridge_id: summary.id.clone(),
                name: summary.name.clone(),
            }
        } else {
            BridgeSettingsModal::Delete {
                bridge_id: summary.id.clone(),
                name: summary.name.clone(),
            }
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .flex_1()
                    .min_w_0()
                    .child(
                        small_button(
                            format!("bridge-select-{}", summary.id),
                            summary.name.clone(),
                            ButtonProps {
                                variant: if selected {
                                    Variant::Soft
                                } else {
                                    Variant::Solid
                                },
                                color: if selected {
                                    Color::Success.into()
                                } else {
                                    button::default_props().color
                                },
                                horizontal_align: HorizontalAlign::Left,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.select_bridge(select_id.clone(), cx)
                            },
                        )),
                    )
                    .when_some(caption, |column, caption| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(caption),
                        )
                    }),
            )
            .child(
                small_button(
                    format!("bridge-remove-{}", summary.id),
                    if is_member {
                        t("settings:minecraftBridge.leave")
                    } else {
                        t("settings:minecraftBridge.delete")
                    },
                    ButtonProps {
                        variant: Variant::Soft,
                        color: Color::Danger.into(),
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, _window, cx| {
                    settings.open_modal(modal.clone(), cx)
                })),
            )
            .into_any_element()
    }

    fn bridge_management(
        &self,
        bridge: &SpaceBridgeDetail,
        at_limit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let rename_value = self.rename_input.read(cx).text().trim().to_owned();
        let rename_disabled =
            self.renaming || rename_value.is_empty() || rename_value == bridge.bridge.name;
        let status = bridge.bridge.status;
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(input_with_label(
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
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.0))
                    .child(
                        small_button(
                            "bridge-rename-save",
                            t("settings:minecraftBridge.rename"),
                            ButtonProps {
                                disabled: rename_disabled,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            move |settings, _event, _window, cx| {
                                settings.rename_bridge(rename_value.clone(), cx)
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
                                variant: Variant::Soft,
                                color: Color::Warning.into(),
                                disabled: self.archiving,
                                ..button::default_props()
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
                            "bridge-create-another",
                            t("settings:minecraftBridge.create"),
                            ButtonProps {
                                disabled: at_limit,
                                ..button::default_props()
                            },
                        )
                        .on_click(
                            cx.listener(|settings, _event, _window, cx| settings.open_create(cx)),
                        ),
                    ),
            )
            .when(at_limit, |column| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t_args(
                            "settings:minecraftBridge.bridgeLimitReached",
                            &[("limit", &BRIDGE_LIMIT)],
                        )),
                )
            })
            .into_any_element()
    }

    fn servers_section(
        &self,
        detail: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let rows: Vec<AnyElement> = if detail.servers.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.none"))
                    .into_any_element(),
            ]
        } else {
            detail
                .servers
                .iter()
                .map(|server| {
                    let seen = format_last_seen(server.last_seen_at.as_deref());
                    let label = server.label();
                    let draft = self.server_drafts.get(&server.server_id).cloned();
                    let draft_text = draft
                        .as_ref()
                        .map(|draft| draft.read(cx).text().to_owned())
                        .unwrap_or_else(|| label.clone());
                    let dirty = draft_text.trim() != label.trim();
                    let saving = self.saving_server.as_deref() == Some(server.server_id.as_str());
                    let bridge_id = detail.bridge.id.clone();
                    let server_id = server.server_id.clone();
                    let save_name = draft_text.trim().to_owned();
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .w_full()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(format!(
                                    "{} — {}",
                                    t_args(
                                        "settings:minecraftBridge.serverIdLabel",
                                        &[("id", &server.server_id)],
                                    ),
                                    match seen {
                                        Some(when) => t_args(
                                            "settings:minecraftBridge.lastSeen",
                                            &[("when", &when)],
                                        ),
                                        None => t("settings:minecraftBridge.lastSeenNever"),
                                    }
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_end()
                                .gap(theme_spacing(1.0))
                                .w_full()
                                .when_some(draft, |row, draft| {
                                    row.child(
                                        div()
                                            .flex_1()
                                            .min_w(px(SERVER_NAME_MIN_WIDTH))
                                            .child(input_with_label(
                                            InputWithLabelProps {
                                                id: SharedString::from(format!(
                                                    "server-display-{}",
                                                    server.server_id
                                                ))
                                                .into(),
                                                label: t(
                                                    "settings:minecraftBridge.serverDisplayName",
                                                )
                                                .into(),
                                                description: None,
                                                required: false,
                                                api_error: None,
                                                disabled: false,
                                                end_decorator: None,
                                            },
                                            &draft,
                                            window,
                                            cx,
                                        )),
                                    )
                                })
                                .child(
                                    small_button(
                                        format!("server-display-save-{}", server.server_id),
                                        if saving {
                                            t("settings:minecraftBridge.savingServerName")
                                        } else {
                                            t("settings:minecraftBridge.saveServerName")
                                        },
                                        ButtonProps {
                                            disabled: !dirty || save_name.is_empty() || saving,
                                            ..button::default_props()
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |settings, _event, _window, cx| {
                                            settings.rename_server(
                                                bridge_id.clone(),
                                                server_id.clone(),
                                                save_name.clone(),
                                                cx,
                                            )
                                        },
                                    )),
                                ),
                        )
                        .into_any_element()
                })
                .collect()
        };
        bridge_section(
            t("settings:minecraftBridge.servers"),
            Some(t("settings:minecraftBridge.serverDisplayNameHint")),
            rows,
            cx,
        )
    }

    fn plugin_setup_section(
        &self,
        detail: &SpaceBridgeDetail,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let template = plugin_config_template_yaml(
            detail
                .servers
                .first()
                .map(|server| server.server_id.as_str())
                .unwrap_or("my-server"),
        );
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
                        .on_click(
                            cx.listener(|settings, _event, _window, cx| settings.rotate_token(cx)),
                        ),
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

    fn bans_section(&self, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let key = mutualzz_client::query::QueryKey::new([
            "space",
            self.space_id.as_str(),
            "bridge",
            "bans",
        ]);
        if enabled {
            let rest = self.rest.clone();
            let space_id = self.space_id.clone();
            crate::stores::query_client::ensure(
                &key,
                mutualzz_client::query::QueryOptions::default(),
                move || {
                    let rest = rest.clone();
                    let space_id = space_id.clone();
                    async move { rest.bridge_bans(&space_id).await }
                },
                cx,
            );
        }
        let muted = cx.theme().typography.colors.muted;
        let bans = crate::stores::query_client::data::<BridgeBans>(&key, cx)
            .map(|bans| bans.bans.clone())
            .unwrap_or_default();
        let rows: Vec<AnyElement> = if bans.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.bansEmpty"))
                    .into_any_element(),
            ]
        } else {
            bans.iter()
                .map(|ban| {
                    let banned_on = mutualzz_client::bridges::local_time(&ban.created_at)
                        .map(|time| mutualzz_client::date_format::format_date(BANNED_ON_FORMAT, &time))
                        .unwrap_or_default();
                    let admin = ban
                        .banned_by_name()
                        .unwrap_or_else(|| t("settings:minecraftBridge.unknownAdmin"));
                    let reason = ban
                        .reason
                        .as_ref()
                        .filter(|reason| !reason.is_empty())
                        .map(|reason| format!(" · {reason}"))
                        .unwrap_or_default();
                    let caption = format!(
                        "{}{reason}",
                        t_args(
                            "settings:minecraftBridge.bannedBy",
                            &[("name", &admin), ("date", &banned_on)],
                        )
                    );
                    let uuid = ban.minecraft_uuid.clone();
                    let unbanning = self.unbanning.as_deref() == Some(ban.minecraft_uuid.as_str());
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.25))
                                .min_w_0()
                                .child(crate::components::minecraft::minecraft_avatar::minecraft_avatar(
                                    Some(&ban.minecraft_uuid),
                                    BAN_AVATAR_SIZE,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodySm)
                                                .child(ban.minecraft_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .child(caption),
                                        ),
                                ),
                        )
                        .child(
                            small_button(
                                format!("bridge-unban-{}", ban.minecraft_uuid),
                                t("settings:minecraftBridge.unban"),
                                ButtonProps {
                                    variant: Variant::Soft,
                                    disabled: unbanning,
                                    ..button::default_props()
                                },
                            )
                            .on_click(cx.listener(move |settings, _event, _window, cx| {
                                settings.unban_player(uuid.clone(), cx)
                            })),
                        )
                        .into_any_element()
                })
                .collect()
        };
        bridge_section(
            t("settings:minecraftBridge.bansTitle"),
            Some(t("settings:minecraftBridge.bansHint")),
            rows,
            cx,
        )
    }

    fn members_section(
        &mut self,
        enabled: bool,
        bridge_id: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if enabled {
            self.ensure_members(cx);
        }
        let muted = cx.theme().typography.colors.muted;
        let key = members_key(&self.space_id, &self.members_query);
        let state = crate::stores::query_client::state(&key, cx);
        let members: Vec<_> = crate::stores::query_client::data::<BridgeMembers>(&key, cx)
            .map(|members| members.members().cloned().collect())
            .unwrap_or_default();
        let searching = !self.members_query.is_empty();
        let list: AnyElement = if enabled && state.is_loading() {
            list_skeleton(
                "bridge-members",
                4,
                ListRowSkeletonProps {
                    leading: ListRowSkeletonLeading::Avatar,
                    ..ListRowSkeletonProps::default()
                },
                cx,
            )
            .into_any_element()
        } else if members.is_empty() {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(if searching {
                    t("settings:minecraftBridge.membersNoResults")
                } else {
                    t("settings:minecraftBridge.membersEmpty")
                })
                .into_any_element()
        } else {
            div()
                .id("bridge-members-list")
                .flex()
                .flex_col()
                .max_h(px(MEMBERS_LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&self.members_scroll)
                .on_scroll(cx.listener(|settings, _event: &ScrollEvent, _window, cx| {
                    settings.check_members_end(cx)
                }))
                .children(members.iter().map(|member| {
                    let status = if member.online {
                        t("settings:minecraftBridge.membersOnline")
                    } else {
                        t("settings:minecraftBridge.membersOffline")
                    };
                    let minecraft = member
                        .minecraft_name
                        .as_ref()
                        .map(|name| format!(" · {name}"))
                        .unwrap_or_default();
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(1.0))
                        .py(theme_spacing(0.75))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .child(member.display_name()),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(format!("{status}{minecraft}")),
                                ),
                        )
                        .when_some(
                            member
                                .minecraft_uuid
                                .clone()
                                .zip(member.minecraft_name.clone()),
                            |row, (uuid, name)| {
                                let ban_bridge_id = bridge_id.clone();
                                row.child(
                                    small_button(
                                        format!("bridge-member-ban-{}", member.user_id),
                                        t("settings:minecraftBridge.ban"),
                                        ButtonProps {
                                            variant: Variant::Soft,
                                            color: Color::Danger.into(),
                                            ..button::default_props()
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |settings, _event, _window, cx| {
                                            settings.open_moderation(
                                                ban_bridge_id.clone(),
                                                PlayerModerationAction::Ban,
                                                uuid.clone(),
                                                name.clone(),
                                                cx,
                                            )
                                        },
                                    )),
                                )
                            },
                        )
                }))
                .into_any_element()
        };
        bridge_section(
            t("settings:minecraftBridge.membersTitle"),
            Some(t("settings:minecraftBridge.membersHint")),
            vec![
                Input::new(
                    "bridge-member-search",
                    &self.members_search,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                list,
            ],
            cx,
        )
    }

    pub(super) fn bridges_tab(
        &mut self,
        bridges: &[SpaceBridgeDetail],
        selected: Option<&SpaceBridgeDetail>,
        detail: Option<&SpaceBridgeDetail>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_bridge = !bridges.is_empty();
        let is_owner = detail.or(selected).is_none_or(|bridge| !bridge.is_member());
        let can_manage = selected.is_some_and(|bridge| !bridge.is_member());
        let at_limit = owned_bridge_count(bridges) >= BRIDGE_LIMIT;
        let fresh_config = self
            .fresh_config
            .clone()
            .map(|config| self.fresh_config_card(&config, cx));
        let muted = cx.theme().typography.colors.muted;

        let mut list_children: Vec<AnyElement> = bridges
            .iter()
            .map(|bridge| {
                let is_selected =
                    selected.is_some_and(|selected| selected.bridge.id == bridge.bridge.id);
                self.bridge_row(bridge, is_selected, cx)
            })
            .collect();
        list_children.push(self.bans_section(can_manage, cx));
        if let (Some(selected), true) = (selected, detail.is_some() && is_owner) {
            list_children.push(self.bridge_management(selected, at_limit, window, cx));
        }

        let mut column = div().flex().flex_col().gap(theme_spacing(10.0));
        if !has_bridge {
            column =
                column.child(notice_card(
                    vec![
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .child(t("settings:minecraftBridge.getStartedHint"))
                            .into_any_element(),
                        div()
                            .flex()
                            .flex_row()
                            .child(
                                Button::new(
                                    "bridge-create-first",
                                    t("settings:minecraftBridge.create"),
                                    button::default_props(),
                                )
                                .on_click(cx.listener(
                                    |settings, _event, _window, cx| settings.open_create(cx),
                                )),
                            )
                            .into_any_element(),
                    ],
                    cx,
                ));
        }
        column = column.children(fresh_config);
        if has_bridge {
            let mut sections = div()
                .flex()
                .flex_col()
                .gap(theme_spacing(3.0))
                .child(card_title(t("settings:minecraftBridge.spaceBridge")))
                .child(bridge_section(
                    t("settings:minecraftBridge.bridgeSection"),
                    None,
                    list_children,
                    cx,
                ));
            if let Some(detail) = detail {
                if is_owner {
                    sections = sections
                        .child(self.servers_section(detail, window, cx))
                        .child(self.plugin_setup_section(detail, cx))
                        .child(self.members_section(can_manage, detail.bridge.id.clone(), cx));
                } else {
                    sections = sections.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("settings:minecraftBridge.adminOnlySettings")),
                    );
                }
            }
            column = column.child(sections);
        }
        column.into_any_element()
    }
}
