use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, Hsla, SharedString, Transformation, Window, div, img, percentage,
    prelude::*, px, svg,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::bridges::{
    ACTIVITY_COLLAPSE_THRESHOLD, ACTIVITY_SUMMARY_NAME_LIMIT, ActivityFamily,
    BridgeAdvancementDetails, BridgeFeedEntry, BridgeFeedKind, BridgeFeedSource,
    BridgePrisonMilestone, activity_players, split_event_label,
};
use mutualzz_client::markdown::parse_markdown;
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, StyledTypography, Tooltip, TooltipPlacement, TooltipProps};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing, with_alpha};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::minecraft::minecraft_avatar::{MINECRAFT_AVATAR_LARGE, minecraft_avatar};
use crate::components::minecraft::{cube_avatar, remote_avatar::remote_avatar};
use crate::components::user::user_avatar::user_avatar;
use crate::components::views::text_channel_view::message::{
    chat_text_size, compact_time, full_timestamp, header_time, message_layout,
};
use crate::stores::account_settings_store;

const MESSAGE_INFO_WIDTH: f32 = 62.0;
const MESSAGE_INFO_PADDING_TOP: f32 = 2.0;
const MESSAGE_CONTENT_PADDING_RIGHT: f32 = 12.0;
const MESSAGE_TIME_FONT_SIZE: f32 = 12.0;
const SENDING_OPACITY: f32 = 0.5;
const EVENT_ICON_SIZE: f32 = 18.0;
const EVENT_AVATAR_SIZE: f32 = 20.0;
const SOURCE_BADGE_SIZE: f32 = 18.0;
const SOURCE_BADGE_RADIUS: f32 = 4.0;
const SOURCE_BADGE_MARGIN: f32 = 1.5;
const SOURCE_BADGE_ICON_SIZE: f32 = 12.0;
const SOURCE_BADGE_ALPHA: u8 = 18;
const STATUS_PADDING_LEFT: f32 = 1.5;
const NAME_WEIGHT: f32 = 600.0;
const ADVANCEMENT_CARD_MAX_WIDTH: f32 = 420.0;
const ADVANCEMENT_CARD_PADDING_X: f32 = 3.0;
const ADVANCEMENT_CARD_PADDING_Y: f32 = 2.0;
const ADVANCEMENT_CARD_RADIUS: f32 = 6.0;
const ADVANCEMENT_CARD_BORDER: f32 = 3.0;
const ADVANCEMENT_CARD_ALPHA: u8 = 8;
const ADVANCEMENT_ICON_BOX: f32 = 40.0;
const ADVANCEMENT_ICON_RADIUS: f32 = 4.0;
const ADVANCEMENT_ICON_ALPHA: u8 = 6;
const ACTIVITY_RADIUS: f32 = 6.0;
const ACTIVITY_HOVER_ALPHA: u8 = 4;
const ACTIVITY_AVATAR_OVERLAP: f32 = -6.0;
const ACTIVITY_CARET_SIZE: f32 = 12.0;
const MINECRAFT_COLOR: &str = "#62B246";
const DISCORD_COLOR: &str = "#5865F2";
const CHALLENGE_COLOR: &str = "#A855F7";

pub type ActivityToggle = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct BridgeMessageContext<'a> {
    pub rest: &'a RestClient,
    pub users: &'a HashMap<String, User>,
}

fn hex(color: &str) -> Hsla {
    parse_color(color).unwrap_or_default()
}

fn source_label(source: BridgeFeedSource) -> String {
    match source {
        BridgeFeedSource::Discord => t("settings:minecraftBridge.liveSourceDiscord"),
        BridgeFeedSource::App => t("settings:minecraftBridge.liveSourceApp"),
        BridgeFeedSource::Minecraft | BridgeFeedSource::Unknown => {
            t("settings:minecraftBridge.liveSourceMinecraft")
        }
    }
}

fn event_style(entry: &BridgeFeedEntry, cx: &App) -> (IconName, Hsla) {
    let colors = cx.theme().colors;
    let muted = cx.theme().typography.colors.muted;
    match entry.kind {
        BridgeFeedKind::Join => (IconName::SignIn, colors.success),
        BridgeFeedKind::Leave => (IconName::SignOut, muted),
        BridgeFeedKind::VoiceJoin => (IconName::SpeakerHigh, colors.success),
        BridgeFeedKind::VoiceLeave => (IconName::SpeakerSlash, muted),
        BridgeFeedKind::Death => (IconName::Skull, colors.danger),
        BridgeFeedKind::Prison => match entry.prison.as_ref().map(|prison| prison.milestone) {
            Some(BridgePrisonMilestone::Rank) => (IconName::Medal, colors.success),
            Some(BridgePrisonMilestone::Enchant) => (IconName::Sparkle, colors.primary),
            Some(BridgePrisonMilestone::Prestige | BridgePrisonMilestone::Unknown) | None => {
                (IconName::Star, colors.warning)
            }
        },
        BridgeFeedKind::Advancement | BridgeFeedKind::Chat | BridgeFeedKind::Unknown => {
            (IconName::Trophy, colors.warning)
        }
    }
}

fn source_badge(entry: &BridgeFeedEntry, cx: &App) -> AnyElement {
    let color = match entry.source {
        BridgeFeedSource::Discord => hex(DISCORD_COLOR),
        BridgeFeedSource::App => cx.theme().colors.primary,
        BridgeFeedSource::Minecraft | BridgeFeedSource::Unknown => hex(MINECRAFT_COLOR),
    };
    let icon: AnyElement = match entry.source {
        BridgeFeedSource::App => img(crate::components::logo::BASE_IMAGE.clone())
            .size(px(SOURCE_BADGE_ICON_SIZE))
            .into_any_element(),
        BridgeFeedSource::Discord => Icon::new(IconName::DiscordLogo)
            .weight(Weight::Fill)
            .size(px(SOURCE_BADGE_ICON_SIZE))
            .into_any_element(),
        BridgeFeedSource::Minecraft | BridgeFeedSource::Unknown => Icon::new(IconName::Cube)
            .weight(Weight::Fill)
            .size(px(SOURCE_BADGE_ICON_SIZE))
            .into_any_element(),
    };
    Tooltip::new(
        SharedString::from(format!("bridge-source-{}", entry.id)),
        crate::components::tooltip::props(source_label(entry.source)),
    )
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .self_center()
            .mx(theme_spacing(SOURCE_BADGE_MARGIN))
            .size(px(SOURCE_BADGE_SIZE))
            .rounded(px(SOURCE_BADGE_RADIUS))
            .text_color(color)
            .bg(with_alpha(color, SOURCE_BADGE_ALPHA))
            .child(icon),
    )
    .into_any_element()
}

fn left_timestamp(
    entry: &BridgeFeedEntry,
    placement: TooltipPlacement,
    hidden_until_hover: Option<SharedString>,
) -> AnyElement {
    let time = div()
        .text_size(px(MESSAGE_TIME_FONT_SIZE))
        .child(compact_time(&entry.at));
    let time = match hidden_until_hover {
        Some(group) => time
            .opacity(0.0)
            .group_hover(group, |style| style.opacity(1.0)),
        None => time,
    };
    Tooltip::new(
        SharedString::from(format!("bridge-time-{}", entry.id)),
        TooltipProps {
            placement,
            ..crate::components::tooltip::props(full_timestamp(&entry.at))
        },
    )
    .child(time)
    .into_any_element()
}

fn header_timestamp(entry: &BridgeFeedEntry, muted: Hsla) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .self_center()
        .text_size(px(MESSAGE_TIME_FONT_SIZE))
        .text_color(muted)
        .child(
            Tooltip::new(
                SharedString::from(format!("bridge-header-time-{}", entry.id)),
                crate::components::tooltip::props(full_timestamp(&entry.at)),
            )
            .child(div().child(header_time(&entry.at))),
        )
        .into_any_element()
}

fn bridge_avatar(entry: &BridgeFeedEntry, context: &BridgeMessageContext, cx: &App) -> AnyElement {
    if let Some(avatar_url) = entry.avatar_url.as_deref() {
        return remote_avatar(Some(avatar_url), MINECRAFT_AVATAR_LARGE, cx);
    }
    let linked_id = entry
        .linked_user
        .as_ref()
        .map(|user| user.id.as_str())
        .or(entry.user_id.as_deref());
    if let Some(user) = linked_id.and_then(|linked_id| context.users.get(linked_id)) {
        return user_avatar(Some(user), context.rest, MINECRAFT_AVATAR_LARGE, false, cx)
            .into_any_element();
    }
    if entry.uuid.is_some() {
        return minecraft_avatar(entry.uuid.as_deref(), MINECRAFT_AVATAR_LARGE, cx);
    }
    cube_avatar(MINECRAFT_AVATAR_LARGE, cx)()
}

fn event_label(entry: &BridgeFeedEntry) -> String {
    let voice_channel = entry
        .content
        .as_ref()
        .map(|channel| format!("#{channel}"))
        .unwrap_or_else(|| t("settings:minecraftBridge.liveVoiceFallback"));
    match entry.kind {
        BridgeFeedKind::Join => t_args(
            "settings:minecraftBridge.liveJoined",
            &[("name", &entry.name)],
        ),
        BridgeFeedKind::Leave => t_args(
            "settings:minecraftBridge.liveLeft",
            &[("name", &entry.name)],
        ),
        BridgeFeedKind::VoiceJoin => t_args(
            "settings:minecraftBridge.liveVoiceJoined",
            &[("name", &entry.name), ("channel", &voice_channel)],
        ),
        BridgeFeedKind::VoiceLeave => t_args(
            "settings:minecraftBridge.liveVoiceLeft",
            &[("name", &entry.name), ("channel", &voice_channel)],
        ),
        BridgeFeedKind::Death
        | BridgeFeedKind::Advancement
        | BridgeFeedKind::Prison
        | BridgeFeedKind::Unknown => entry.content.clone().unwrap_or_else(|| entry.name.clone()),
        BridgeFeedKind::Chat => entry.content.clone().unwrap_or_default(),
    }
}

fn event_text(label: &str, name: &str, accent: Hsla, primary: Hsla) -> Vec<AnyElement> {
    let (before, has_name, parts) = split_event_label(label, name);
    let mut elements: Vec<AnyElement> = Vec::new();
    if !before.is_empty() {
        elements.push(div().child(before.to_owned()).into_any_element());
    }
    if has_name {
        elements.push(
            div()
                .text_color(primary)
                .font_weight(FontWeight(NAME_WEIGHT))
                .child(name.to_owned())
                .into_any_element(),
        );
    }
    for (part, bracketed) in parts {
        elements.push(
            div()
                .when(bracketed, |text| {
                    text.text_color(accent).font_weight(FontWeight(NAME_WEIGHT))
                })
                .child(part.to_owned())
                .into_any_element(),
        );
    }
    elements
}

fn system_base(header: bool, cx: &App) -> gpui::Div {
    let layout = message_layout(cx);
    div()
        .flex()
        .flex_row()
        .flex_none()
        .max_w_full()
        .overflow_hidden()
        .when(header, |base| base.mt(px(layout.header_margin_top)))
        .py(px(layout.padding_y))
}

fn message_info() -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .justify_center()
        .w(px(MESSAGE_INFO_WIDTH))
        .pt(px(MESSAGE_INFO_PADDING_TOP))
}

fn event_row(entry: &BridgeFeedEntry, header: bool, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let (icon, color) = event_style(entry, cx);
    system_base(header, cx)
        .items_center()
        .child(
            message_info().pt_0().child(
                Icon::new(icon)
                    .weight(Weight::Fill)
                    .size(px(EVENT_ICON_SIZE))
                    .text_color(color),
            ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .flex_1()
                .min_w_0()
                .when(entry.uuid.is_some(), |row| {
                    row.child(minecraft_avatar(
                        entry.uuid.as_deref(),
                        EVENT_AVATAR_SIZE,
                        cx,
                    ))
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .min_w_0()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.secondary)
                        .children(event_text(
                            &event_label(entry),
                            &entry.name,
                            color,
                            text_colors.primary,
                        )),
                )
                .child(
                    div()
                        .flex_none()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .child(left_timestamp(entry, TooltipPlacement::Right, None)),
                ),
        )
        .into_any_element()
}

fn advancement_card(
    entry: &BridgeFeedEntry,
    header: bool,
    details: &BridgeAdvancementDetails,
    cx: &mut App,
) -> AnyElement {
    let icon = details
        .icon
        .as_deref()
        .map(|icon| crate::components::minecraft::inventory::item_icons::slot_icon(icon, cx));
    let text_colors = cx.theme().typography.colors;
    let (color, label_key) = match details.frame.as_str() {
        "goal" => (
            cx.theme().colors.warning,
            "settings:minecraftBridge.advancementFrameGoal",
        ),
        "challenge" => (
            hex(CHALLENGE_COLOR),
            "settings:minecraftBridge.advancementFrameChallenge",
        ),
        _ => (
            cx.theme().colors.warning,
            "settings:minecraftBridge.advancementFrameTask",
        ),
    };
    system_base(header, cx)
        .child(
            message_info().child(
                Icon::new(IconName::Trophy)
                    .weight(Weight::Fill)
                    .size(px(EVENT_ICON_SIZE))
                    .text_color(color),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .min_w_0()
                        .when(entry.uuid.is_some(), |row| {
                            row.child(minecraft_avatar(
                                entry.uuid.as_deref(),
                                EVENT_AVATAR_SIZE,
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .min_w_0()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.secondary)
                                .child(
                                    div()
                                        .text_color(text_colors.primary)
                                        .font_weight(FontWeight(NAME_WEIGHT))
                                        .child(entry.name.clone()),
                                )
                                .child(t(label_key)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(text_colors.muted)
                                .child(left_timestamp(entry, TooltipPlacement::Right, None)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .max_w(px(ADVANCEMENT_CARD_MAX_WIDTH))
                        .px(theme_spacing(ADVANCEMENT_CARD_PADDING_X))
                        .py(theme_spacing(ADVANCEMENT_CARD_PADDING_Y))
                        .rounded(px(ADVANCEMENT_CARD_RADIUS))
                        .border_l(px(ADVANCEMENT_CARD_BORDER))
                        .border_color(color)
                        .bg(with_alpha(color, ADVANCEMENT_CARD_ALPHA))
                        .children(icon.map(|icon| {
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(ADVANCEMENT_ICON_BOX))
                                .rounded(px(ADVANCEMENT_ICON_RADIUS))
                                .bg(with_alpha(text_colors.primary, ADVANCEMENT_ICON_ALPHA))
                                .child(icon)
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(color)
                                        .font_weight(FontWeight::BOLD)
                                        .child(details.title.clone()),
                                )
                                .when(!details.description.is_empty(), |text| {
                                    text.child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(text_colors.secondary)
                                            .child(details.description.clone()),
                                    )
                                }),
                        ),
                ),
        )
        .into_any_element()
}

pub fn bridge_message(
    entry: &BridgeFeedEntry,
    header: bool,
    context: &BridgeMessageContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if entry.kind == BridgeFeedKind::Advancement
        && let Some(details) = entry.advancement.as_ref()
    {
        return advancement_card(entry, header, details, cx);
    }
    if entry.kind != BridgeFeedKind::Chat {
        return event_row(entry, header, cx);
    }

    let layout = message_layout(cx);
    let text_colors = cx.theme().typography.colors;
    let danger = cx.theme().colors.danger;
    let group = SharedString::from(format!("bridge-message-{}", entry.id));
    let content = entry.content.as_deref().map(|content| {
        let blocks = parse_markdown(content);
        let key = format!("bridge-content-{}", entry.id);
        markdown_renderer(
            &blocks,
            MarkdownContext {
                key: &key,
                rest: context.rest,
                users: context.users,
                member_names: None,
                member_cosmetics: None,
                roles: &[],
                text_color: if entry.failed {
                    danger
                } else {
                    text_colors.primary
                },
                font_weight: None,
                level: None,
                emoji_only: false,
                font_scale: account_settings_store::messages(cx).chat_font_scale,
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
                line_clamp: None,
                line_height: None,
            },
            window,
            cx,
        )
    });
    let status_label = |key: &str| {
        div()
            .pl(theme_spacing(STATUS_PADDING_LEFT))
            .typography(TypographyLevel::BodyXs)
            .text_color(text_colors.muted)
            .child(t(key))
    };

    div()
        .group(group.clone())
        .flex()
        .flex_col()
        .flex_none()
        .max_w_full()
        .overflow_hidden()
        .when(header, |base| base.mt(px(layout.header_margin_top)))
        .py(px(layout.padding_y))
        .child(
            div()
                .flex()
                .flex_row()
                .when(!header, |row| row.items_center())
                .child(
                    message_info()
                        .text_color(text_colors.muted)
                        .child(if header {
                            bridge_avatar(entry, context, cx)
                        } else {
                            left_timestamp(entry, TooltipPlacement::Left, Some(group.clone()))
                        }),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .flex_1()
                        .min_w_0()
                        .pr(theme_spacing(MESSAGE_CONTENT_PADDING_RIGHT))
                        .when(header, |column| {
                            column.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_none()
                                    .items_baseline()
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .text_size(px(chat_text_size(cx)))
                                            .child(entry.name.clone()),
                                    )
                                    .child(source_badge(entry, cx))
                                    .child(header_timestamp(entry, text_colors.muted))
                                    .when(entry.pending, |row| {
                                        row.child(status_label(
                                            "settings:minecraftBridge.pendingSend",
                                        ))
                                    })
                                    .when(entry.failed, |row| {
                                        row.child(status_label(
                                            "settings:minecraftBridge.failedSend",
                                        ))
                                    }),
                            )
                        })
                        .child(
                            div()
                                .when(entry.pending, |text| text.opacity(SENDING_OPACITY))
                                .children(content),
                        ),
                ),
        )
        .into_any_element()
}

pub struct BridgeActivityGroupProps<'a> {
    pub key: &'a str,
    pub family: ActivityFamily,
    pub entries: &'a [BridgeFeedEntry],
    pub expanded: bool,
    pub on_toggle: ActivityToggle,
}

pub fn bridge_activity_group(
    props: BridgeActivityGroupProps,
    context: &BridgeMessageContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let BridgeActivityGroupProps {
        key,
        family,
        entries,
        expanded,
        on_toggle,
    } = props;
    if entries.len() < ACTIVITY_COLLAPSE_THRESHOLD {
        let rows: Vec<AnyElement> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| bridge_message(entry, index == 0, context, window, cx))
            .collect();
        return div().flex().flex_col().children(rows).into_any_element();
    }

    let text_colors = cx.theme().typography.colors;
    let players = activity_players(entries);
    let shown_players = &players[..players.len().min(ACTIVITY_SUMMARY_NAME_LIMIT)];
    let hidden_count = players.len() - shown_players.len();
    let first_at = compact_time(&entries[0].at);
    let last_at = compact_time(&entries[entries.len() - 1].at);
    let (group_icon, summary_key) = match family {
        ActivityFamily::Server => (
            IconName::UsersThree,
            "settings:minecraftBridge.activitySummary",
        ),
        ActivityFamily::Voice => (
            IconName::SpeakerHigh,
            "settings:minecraftBridge.activityVoiceSummary",
        ),
    };
    let names = {
        let joined = shown_players
            .iter()
            .map(|player| player.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if hidden_count > 0 {
            format!("{joined} +{hidden_count}")
        } else {
            joined
        }
    };
    let avatars: Vec<AnyElement> = shown_players
        .iter()
        .enumerate()
        .filter(|(_index, player)| player.uuid.is_some())
        .map(|(index, player)| {
            div()
                .when(index > 0, |avatar| avatar.ml(px(ACTIVITY_AVATAR_OVERLAP)))
                .child(minecraft_avatar(
                    player.uuid.as_deref(),
                    EVENT_AVATAR_SIZE,
                    cx,
                ))
                .into_any_element()
        })
        .collect();
    let expanded_rows: Vec<AnyElement> = if expanded {
        entries
            .iter()
            .map(|entry| bridge_message(entry, false, context, window, cx))
            .collect()
    } else {
        Vec::new()
    };
    let hover_background = with_alpha(text_colors.primary, ACTIVITY_HOVER_ALPHA);

    div()
        .flex()
        .flex_col()
        .child(
            system_base(true, cx)
                .id(SharedString::from(format!("bridge-{key}")))
                .items_center()
                .cursor_pointer()
                .rounded(px(ACTIVITY_RADIUS))
                .hover(move |style| style.bg(hover_background))
                .on_click(move |_event, window, cx| on_toggle(window, cx))
                .child(
                    message_info().pt_0().child(
                        Icon::new(group_icon)
                            .weight(Weight::Fill)
                            .size(px(EVENT_ICON_SIZE))
                            .text_color(text_colors.muted),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .flex_1()
                        .min_w_0()
                        .child(div().flex().flex_row().flex_none().children(avatars))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_1()
                                .min_w_0()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.secondary)
                                .child(
                                    div()
                                        .text_color(text_colors.primary)
                                        .font_weight(FontWeight(NAME_WEIGHT))
                                        .child(names),
                                )
                                .child(t_count(summary_key, entries.len() as i64, &[])),
                        )
                        .child(
                            div()
                                .flex_none()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(text_colors.muted)
                                .child(format!("{first_at} – {last_at}")),
                        )
                        .child(div().flex_none().flex().children(
                            Icon::new(IconName::CaretDown).path().ok().map(|path| {
                                svg()
                                    .path(path)
                                    .size(px(ACTIVITY_CARET_SIZE))
                                    .text_color(text_colors.muted)
                                    .when(expanded, |caret| {
                                        caret.with_transformation(Transformation::rotate(
                                            percentage(0.5),
                                        ))
                                    })
                            }),
                        )),
                ),
        )
        .children(expanded_rows)
        .into_any_element()
}
