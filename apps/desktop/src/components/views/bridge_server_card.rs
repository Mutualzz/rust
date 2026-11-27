use gpui::{AnyElement, App, FontWeight, Hsla, SharedString, div, prelude::*, px};
use mutualzz_client::bridges::{
    BridgeDetail, BridgeOnlinePlayer, TpsLevel, bridge_server_label, tps_level,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, PaperProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 10.0;
const STATS_RADIUS: f32 = 8.0;
const CARD_ELEVATION: u8 = 1;
const CARD_ELEVATION_EMBOSSED: u8 = 3;
const STATS_ELEVATION: u8 = 2;
const STATS_ELEVATION_EMBOSSED: u8 = 4;

fn tps_color(tps: f64, cx: &App) -> Hsla {
    let colors = cx.theme().colors;
    match tps_level(tps) {
        TpsLevel::Success => colors.success,
        TpsLevel::Warning => colors.warning,
        TpsLevel::Danger => colors.danger,
    }
}

fn stat(
    id: String,
    value: String,
    label: String,
    hint: String,
    color: Option<Hsla>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    Tooltip::new(
        SharedString::from(id),
        TooltipProps {
            placement: TooltipPlacement::Bottom,
            ..crate::components::tooltip::props(hint)
        },
    )
    .child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .when_some(color, |value, color| value.text_color(color))
                    .child(value),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(label),
            ),
    )
    .into_any_element()
}

pub fn bridge_server_card(
    detail: Option<&BridgeDetail>,
    players: &[BridgeOnlinePlayer],
    cx: &App,
) -> Option<AnyElement> {
    let statuses = detail.map(|detail| detail.server_statuses.as_slice())?;
    if statuses.is_empty() {
        return None;
    }
    let muted = cx.theme().typography.colors.muted;
    let mut sorted: Vec<_> = statuses
        .iter()
        .map(|status| (bridge_server_label(detail, &status.server_id), status))
        .collect();
    sorted.sort_by(|(first_label, _first), (second_label, _second)| first_label.cmp(second_label));

    let cards: Vec<AnyElement> = sorted
        .into_iter()
        .map(|(label, status)| {
            let online = players
                .iter()
                .filter(|player| player.server_id == status.server_id)
                .count();
            let status_color = tps_color(status.tps, cx);
            paper(
                PaperProps {
                    elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .gap(theme_spacing(1.75))
            .p(theme_spacing(2.0))
            .rounded(px(CARD_RADIUS))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(status_color)
                                    .child("●"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::BOLD)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(label),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(status.version.clone()),
                            ),
                    )
                    .when(!status.motd.is_empty(), |column| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(status.motd.clone()),
                        )
                    }),
            )
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(STATS_ELEVATION_EMBOSSED, STATS_ELEVATION),
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_row()
                .gap(theme_spacing(0.5))
                .py(theme_spacing(1.0))
                .px(theme_spacing(0.5))
                .rounded(px(STATS_RADIUS))
                .child(stat(
                    format!("bridge-stat-players-{}", status.server_id),
                    format!("{online}/{}", status.max_players),
                    t("settings:minecraftBridge.serverCardPlayersLabel"),
                    t("settings:minecraftBridge.serverCardPlayersHint"),
                    None,
                    cx,
                ))
                .child(stat(
                    format!("bridge-stat-tps-{}", status.server_id),
                    format!("{:.1}", status.tps),
                    "TPS".to_owned(),
                    t("settings:minecraftBridge.serverCardTpsHint"),
                    Some(status_color),
                    cx,
                ))
                .child(stat(
                    format!("bridge-stat-mspt-{}", status.server_id),
                    format!("{} ms", status.mspt.round() as i64),
                    "MSPT".to_owned(),
                    t("settings:minecraftBridge.serverCardMsptHint"),
                    None,
                    cx,
                )),
            )
            .into_any_element()
        })
        .collect();

    Some(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .mb(theme_spacing(2.0))
            .children(cards)
            .into_any_element(),
    )
}
