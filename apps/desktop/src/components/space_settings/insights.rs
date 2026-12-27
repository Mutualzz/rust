use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use mutualzz_client::number_format::{format_number, format_percent};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_insights::{
    SPACE_INSIGHTS_DEFAULT_RANGE, SPACE_INSIGHTS_RANGES, SPACE_INSIGHTS_STALE_SECS, SpaceInsights,
    join_source_key, share, shows_visitor_share, space_insights_query_key, tracking_note_date,
};
use mutualzz_client::space_onboarding::{SpaceOnboarding, onboarding_query_key};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{current_locale, t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Chart, ChartFormatter, ChartLabelFormatter, ChartProps, ChartSeries, ChartType,
    CircularProgress, CircularProgressProps, LinearProgress, LinearProgressLength,
    LinearProgressProps, PaperProps, PaperVariant, Select, SelectOption, SelectProps,
    StyledTypography,
};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::paper::{self, paper};
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::settings::settings_tabs::{
    SettingsTabItem, SettingsTabsVariant, settings_tabs_with,
};
use crate::stores::query_client;
use crate::stores::space_guide_queries::ensure_space_onboarding;

const PAGE_MAX_WIDTH: f32 = 880.0;
const RANGE_SELECT_WIDTH: f32 = 220.0;
const STAT_TILE_MIN_WIDTH: f32 = 150.0;
const CHANNEL_STAT_WIDTH: f32 = 90.0;
const CHANNEL_VOICE_WIDTH: f32 = 110.0;
const SOURCE_COLUMN_MIN_WIDTH: f32 = 240.0;
const SHARE_BAR_THICKNESS: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InsightsTab {
    Overview,
    Growth,
    Engagement,
    Voice,
    Retention,
    Onboarding,
}

impl InsightsTab {
    const ALL: [InsightsTab; 6] = [
        InsightsTab::Overview,
        InsightsTab::Growth,
        InsightsTab::Engagement,
        InsightsTab::Voice,
        InsightsTab::Retention,
        InsightsTab::Onboarding,
    ];

    fn key(self) -> &'static str {
        match self {
            InsightsTab::Overview => "overview",
            InsightsTab::Growth => "growth",
            InsightsTab::Engagement => "engagement",
            InsightsTab::Voice => "voice",
            InsightsTab::Retention => "retention",
            InsightsTab::Onboarding => "onboarding",
        }
    }
}

pub struct SpaceInsightsSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    range: u16,
    tab: InsightsTab,
}

fn number(value: f64) -> String {
    format_number(value, current_locale())
}

fn share_text(part: f64, whole: f64) -> String {
    share(part, whole)
        .map(|fraction| format_percent(fraction, current_locale()))
        .unwrap_or_else(|| "—".to_owned())
}

fn parse_day(day: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(day.get(..10)?, "%Y-%m-%d").ok()
}

fn format_day(format: &str, day: &str) -> SharedString {
    parse_day(day)
        .map(|date| mutualzz_client::date_format::format_naive_date(format, date))
        .unwrap_or_else(|| day.to_owned())
        .into()
}

fn muted_text(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .child(text.into())
        .into_any_element()
}

fn block_title(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::BOLD)
        .text_color(cx.theme().typography.colors.secondary)
        .child(text.into())
        .into_any_element()
}

fn chart_block(title: String, chart: AnyElement, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(block_title(title, cx))
        .child(chart)
        .into_any_element()
}

fn stat_tile(label: String, value: String, detail: Option<String>, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_1()
    .min_w(px(STAT_TILE_MIN_WIDTH))
    .rounded(px(12.0))
    .p(theme_spacing(2.5))
    .gap(theme_spacing(0.5))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(label),
    )
    .child(
        div()
            .typography(TypographyLevel::H5)
            .font_weight(FontWeight::BOLD)
            .child(value),
    )
    .children(detail.map(|detail| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(detail)
    }))
    .into_any_element()
}

fn stat_row(tiles: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(2.0))
        .children(tiles)
        .into_any_element()
}

fn share_row(label: AnyElement, value: String, fraction: Option<f64>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(div().flex().flex_1().min_w_0().child(label))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::BOLD)
                        .child(value),
                ),
        )
        .child(LinearProgress::determinate(LinearProgressProps {
            thickness: SizeValue::Pixels(SHARE_BAR_THICKNESS),
            length: LinearProgressLength::Fraction(1.0),
            color: ColorValue::Theme(Color::Primary),
            value: (fraction.unwrap_or(0.0) * 100.0) as f32,
            ..LinearProgressProps::default()
        }))
        .into_any_element()
}

fn plain_label(text: impl Into<SharedString>) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .child(text.into())
        .into_any_element()
}

struct ChartContext {
    labels: Vec<SharedString>,
    format_value: ChartFormatter,
    format_label: ChartLabelFormatter,
    format_tick: ChartLabelFormatter,
}

impl ChartContext {
    fn new(insights: &SpaceInsights) -> Self {
        Self {
            labels: insights
                .days
                .iter()
                .map(|day| SharedString::from(day.day.clone()))
                .collect(),
            format_value: Rc::new(|value| number(value).into()),
            format_label: Rc::new(|day: &str| format_day("ddd, MMM D, YYYY", day)),
            format_tick: Rc::new(|day: &str| format_day("MMM D", day)),
        }
    }

    fn chart(
        &self,
        id: &'static str,
        title: &str,
        chart_type: ChartType,
        series: Vec<ChartSeries>,
    ) -> AnyElement {
        Chart::new(
            id,
            ChartProps {
                labels: self.labels.clone(),
                series,
                chart_type,
                aria_label: title.to_owned().into(),
                format_value: Some(self.format_value.clone()),
                format_label: Some(self.format_label.clone()),
                format_tick: Some(self.format_tick.clone()),
                ..ChartProps::default()
            },
        )
        .into_any_element()
    }
}

fn series(id: &'static str, label: String, values: Vec<f64>, color: Option<Color>) -> ChartSeries {
    ChartSeries {
        id: id.into(),
        label: label.into(),
        values,
        color: color.map(ColorValue::Theme),
    }
}

impl SpaceInsightsSettings {
    pub fn new(rest: RestClient, client_state: Entity<ClientState>, space_id: String) -> Self {
        Self {
            rest,
            client_state,
            space_id,
            range: SPACE_INSIGHTS_DEFAULT_RANGE,
            tab: InsightsTab::Overview,
        }
    }

    fn ensure_insights(&self, cx: &mut App) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let range = self.range;
        query_client::ensure(
            &space_insights_query_key(&self.space_id, range),
            QueryOptions::stale_after(Duration::from_secs(SPACE_INSIGHTS_STALE_SECS)),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.space_insights(&space_id, range).await }
            },
            cx,
        );
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.ensure_insights(cx);
        ensure_space_onboarding(&self.rest, &self.space_id, cx);
        cx.notify();
    }

    fn set_range(&mut self, range: u16, cx: &mut Context<Self>) {
        if self.range == range {
            return;
        }
        self.range = range;
        self.ensure_insights(cx);
        cx.notify();
    }

    fn header(
        &self,
        insights: Option<&SpaceInsights>,
        tabs: Vec<InsightsTab>,
        visible_tab: InsightsTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let options: Vec<SelectOption> = SPACE_INSIGHTS_RANGES
            .iter()
            .map(|days| SelectOption {
                value: days.to_string().into(),
                label: t_count("space:insights.lastDays", i64::from(*days), &[]).into(),
                variant: None,
                content: None,
            })
            .collect();
        let range_entity = cx.entity();
        let select = Select::new(
            "space-insights-range",
            SelectProps::default(),
            options,
            Some(self.range.to_string().into()),
        )
        .on_change(move |value, _window, cx| {
            if let Ok(range) = value.parse::<u16>() {
                range_entity.update(cx, |settings, cx| settings.set_range(range, cx));
            }
        });
        let tracking_note = insights
            .and_then(tracking_note_date)
            .map(|since| match since {
                Some(since) => t_args(
                    "space:insights.trackingSince",
                    &[("date", &format_day("MMM D, YYYY", since))],
                ),
                None => t("space:insights.trackingSoon"),
            });
        let tab_entity = cx.entity();
        let tabs_element = settings_tabs_with(
            "space-insights-tabs",
            tabs.into_iter()
                .map(|tab| SettingsTabItem {
                    id: tab,
                    label: t(&format!("space:insights.tabs.{}", tab.key())).into(),
                    badge: None,
                })
                .collect(),
            visible_tab,
            SettingsTabsVariant::Underline,
            Rc::new(move |tab, _window, cx| {
                tab_entity.update(cx, |settings, cx| {
                    settings.tab = tab;
                    cx.notify();
                });
            }),
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .w(px(RANGE_SELECT_WIDTH))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(t("space:insights.range")),
                            )
                            .child(select),
                    )
                    .children(tracking_note.map(|note| muted_text(note, cx))),
            )
            .child(tabs_element)
            .into_any_element()
    }

    fn overview(&self, insights: &SpaceInsights, charts: &ChartContext, cx: &App) -> AnyElement {
        let summary = &insights.summary;
        let first_members = insights.days.first().map_or(0.0, |day| day.members);
        let change = summary.members - first_members;
        let change_text = format!("{}{}", if change >= 0.0 { "+" } else { "" }, number(change));
        let tiles = stat_row(vec![
            stat_tile(
                t("space:insights.stats.members"),
                number(summary.members),
                Some(t_args(
                    "space:insights.stats.memberChange",
                    &[("change", &change_text)],
                )),
                cx,
            ),
            stat_tile(
                t("space:insights.stats.communicators"),
                number(summary.communicators),
                shows_visitor_share(summary).then(|| {
                    t_args(
                        "space:insights.stats.ofVisitors",
                        &[(
                            "share",
                            &share_text(summary.communicators, summary.visitors),
                        )],
                    )
                }),
                cx,
            ),
            stat_tile(
                t("space:insights.stats.visitors"),
                number(summary.visitors),
                None,
                cx,
            ),
            stat_tile(
                t("space:insights.stats.messages"),
                number(summary.messages),
                None,
                cx,
            ),
        ]);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(tiles)
            .child(
                settings_card(cx)
                    .child(self.members_chart(
                        "space-insights-overview-members",
                        insights,
                        charts,
                        cx,
                    ))
                    .child(self.messages_chart(
                        "space-insights-overview-messages",
                        insights,
                        charts,
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn members_chart(
        &self,
        id: &'static str,
        insights: &SpaceInsights,
        charts: &ChartContext,
        cx: &App,
    ) -> AnyElement {
        let title = t("space:insights.growth.members");
        let chart = charts.chart(
            id,
            &title,
            ChartType::Line,
            vec![series(
                "members",
                t("space:insights.stats.members"),
                insights.days.iter().map(|day| day.members).collect(),
                None,
            )],
        );
        chart_block(title, chart, cx)
    }

    fn messages_chart(
        &self,
        id: &'static str,
        insights: &SpaceInsights,
        charts: &ChartContext,
        cx: &App,
    ) -> AnyElement {
        let title = t("space:insights.stats.messages");
        let chart = charts.chart(
            id,
            &title,
            ChartType::Bar,
            vec![series(
                "messages",
                title.clone(),
                insights.days.iter().map(|day| day.messages).collect(),
                None,
            )],
        );
        chart_block(title, chart, cx)
    }

    fn growth(&self, insights: &SpaceInsights, charts: &ChartContext, cx: &App) -> AnyElement {
        let summary = &insights.summary;
        let departures = summary.leaves + summary.kicks + summary.bans;
        let joins_title = t("space:insights.growth.joinsAndLeaves");
        let joins_chart = charts.chart(
            "space-insights-joins",
            &joins_title,
            ChartType::Bar,
            vec![
                series(
                    "joins",
                    t("space:insights.growth.joins"),
                    insights.days.iter().map(|day| day.joins).collect(),
                    None,
                ),
                series(
                    "leaves",
                    t("space:insights.growth.leaves"),
                    insights
                        .days
                        .iter()
                        .map(|day| day.leaves + day.kicks + day.bans)
                        .collect(),
                    None,
                ),
            ],
        );
        let totals = div()
            .typography(TypographyLevel::BodyXs)
            .text_color(cx.theme().typography.colors.muted)
            .child(t_args(
                "space:insights.growth.totals",
                &[
                    ("joins", &number(summary.joins)),
                    ("leaves", &number(departures)),
                    ("kicks", &number(summary.kicks)),
                    ("bans", &number(summary.bans)),
                ],
            ));
        let total_source_joins: f64 = insights.join_sources.iter().map(|entry| entry.joins).sum();
        let sources: Vec<AnyElement> = if insights.join_sources.is_empty() {
            vec![muted_text(t("space:insights.growth.noJoins"), cx)]
        } else {
            insights
                .join_sources
                .iter()
                .map(|entry| {
                    share_row(
                        plain_label(t(&format!(
                            "space:insights.growth.sourceNames.{}",
                            join_source_key(entry.source)
                        ))),
                        number(entry.joins),
                        share(entry.joins, total_source_joins),
                    )
                })
                .collect()
        };
        let invites: Vec<AnyElement> = if insights.top_invites.is_empty() {
            vec![muted_text(t("space:insights.growth.noInvites"), cx)]
        } else {
            insights
                .top_invites
                .iter()
                .map(|invite| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .typography(TypographyLevel::BodySm)
                                .font_family("monospace")
                                .child(invite.code.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::BOLD)
                                .child(number(invite.joins)),
                        )
                        .into_any_element()
                })
                .collect()
        };
        let column = |title: String, rows: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.5))
                .flex_1()
                .min_w(px(SOURCE_COLUMN_MIN_WIDTH))
                .child(block_title(title, cx))
                .children(rows)
        };
        settings_card(cx)
            .children(card_heading(
                Some(t("space:insights.growth.title").into()),
                Some(t("space:insights.growth.description").into()),
                cx,
            ))
            .child(self.members_chart("space-insights-growth-members", insights, charts, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(chart_block(joins_title, joins_chart, cx))
                    .child(totals),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(4.0))
                    .child(column(t("space:insights.growth.sources"), sources))
                    .child(column(t("space:insights.growth.topInvites"), invites)),
            )
            .into_any_element()
    }

    fn engagement(
        &self,
        insights: &SpaceInsights,
        charts: &ChartContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let people_title = t("space:insights.engagement.people");
        let people_chart = charts.chart(
            "space-insights-people",
            &people_title,
            ChartType::Line,
            vec![
                series(
                    "visitors",
                    t("space:insights.stats.visitors"),
                    insights.days.iter().map(|day| day.visitors).collect(),
                    Some(Color::Neutral),
                ),
                series(
                    "communicators",
                    t("space:insights.stats.communicators"),
                    insights.days.iter().map(|day| day.communicators).collect(),
                    Some(Color::Primary),
                ),
            ],
        );
        let muted = cx.theme().typography.colors.muted;
        let header_cell = |text: String, width: Option<f32>| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .map(|cell| match width {
                    Some(width) => cell.w(px(width)).flex_none().text_right(),
                    None => cell.flex_1(),
                })
                .child(text)
        };
        let value_cell = |value: f64, width: f32| {
            div()
                .typography(TypographyLevel::BodySm)
                .w(px(width))
                .flex_none()
                .text_right()
                .child(number(value))
        };
        let channel_names: Vec<Option<String>> = {
            let state = self.client_state.read(cx);
            insights
                .top_channels
                .iter()
                .map(|entry| {
                    state
                        .channels
                        .get(&entry.channel_id)
                        .map(|channel| channel.name.clone().unwrap_or_default())
                })
                .collect()
        };
        let primary = cx.theme().typography.colors.primary;
        let channels: AnyElement = if insights.top_channels.is_empty() {
            muted_text(t("space:insights.engagement.noChannels"), cx)
        } else {
            let mut rows = vec![
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.5))
                    .child(header_cell(t("space:insights.engagement.channel"), None))
                    .child(header_cell(
                        t("space:insights.stats.messages"),
                        Some(CHANNEL_STAT_WIDTH),
                    ))
                    .child(header_cell(
                        t("space:insights.engagement.talkers"),
                        Some(CHANNEL_STAT_WIDTH),
                    ))
                    .child(header_cell(
                        t("space:insights.voice.minutes"),
                        Some(CHANNEL_VOICE_WIDTH),
                    ))
                    .into_any_element(),
            ];
            for (entry, name) in insights.top_channels.iter().zip(channel_names) {
                let label = match name {
                    Some(name) => channel_name(
                        &format!("space-insights-channel-{}", entry.channel_id),
                        &name,
                        ChannelNameLook {
                            level: Some(TypographyLevel::BodySm),
                            text_color: primary,
                            hash: true,
                        },
                        window,
                        cx,
                    ),
                    None => muted_text(t("space:insights.engagement.deletedChannel"), cx),
                };
                rows.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .child(div().flex().flex_1().min_w_0().child(label))
                        .child(value_cell(entry.messages, CHANNEL_STAT_WIDTH))
                        .child(value_cell(entry.talkers, CHANNEL_STAT_WIDTH))
                        .child(value_cell(entry.voice_minutes, CHANNEL_VOICE_WIDTH))
                        .into_any_element(),
                );
            }
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .children(rows)
                .into_any_element()
        };
        settings_card(cx)
            .children(card_heading(
                Some(t("space:insights.engagement.title").into()),
                Some(t("space:insights.engagement.description").into()),
                cx,
            ))
            .child(chart_block(people_title, people_chart, cx))
            .child(self.messages_chart("space-insights-engagement-messages", insights, charts, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(block_title(t("space:insights.engagement.topChannels"), cx))
                    .child(channels),
            )
            .into_any_element()
    }

    fn voice(&self, insights: &SpaceInsights, charts: &ChartContext, cx: &App) -> AnyElement {
        let summary = &insights.summary;
        let title = t("space:insights.voice.minutes");
        let chart = charts.chart(
            "space-insights-voice",
            &title,
            ChartType::Bar,
            vec![series(
                "voiceMinutes",
                title.clone(),
                insights.days.iter().map(|day| day.voice_minutes).collect(),
                None,
            )],
        );
        settings_card(cx)
            .children(card_heading(
                Some(t("space:insights.voice.title").into()),
                Some(t("space:insights.voice.description").into()),
                cx,
            ))
            .child(stat_row(vec![
                stat_tile(title.clone(), number(summary.voice_minutes), None, cx),
                stat_tile(
                    t("space:insights.voice.members"),
                    number(summary.voice_members),
                    None,
                    cx,
                ),
            ]))
            .child(chart_block(title, chart, cx))
            .into_any_element()
    }

    fn retention(&self, insights: &SpaceInsights, cx: &App) -> AnyElement {
        let activation = &insights.activation;
        let retention_detail = |retained: f64, eligible: f64| {
            t_args(
                "space:insights.activation.retentionDetail",
                &[
                    ("retained", &number(retained)),
                    ("eligible", &number(eligible)),
                ],
            )
        };
        settings_card(cx)
            .children(card_heading(
                Some(t("space:insights.activation.title").into()),
                Some(t("space:insights.activation.description").into()),
                cx,
            ))
            .child(stat_row(vec![
                stat_tile(
                    t("space:insights.activation.newMembers"),
                    number(activation.new_members),
                    None,
                    cx,
                ),
                stat_tile(
                    t("space:insights.activation.activated"),
                    share_text(activation.activated, activation.new_members),
                    Some(t("space:insights.activation.activatedDetail")),
                    cx,
                ),
                stat_tile(
                    t("space:insights.activation.firstWeek"),
                    share_text(
                        activation.first_week_retained,
                        activation.first_week_eligible,
                    ),
                    Some(retention_detail(
                        activation.first_week_retained,
                        activation.first_week_eligible,
                    )),
                    cx,
                ),
                stat_tile(
                    t("space:insights.activation.firstMonth"),
                    share_text(
                        activation.first_month_retained,
                        activation.first_month_eligible,
                    ),
                    Some(retention_detail(
                        activation.first_month_retained,
                        activation.first_month_eligible,
                    )),
                    cx,
                ),
            ]))
            .into_any_element()
    }

    fn onboarding(
        &self,
        insights: &SpaceInsights,
        onboarding: &SpaceOnboarding,
        cx: &App,
    ) -> AnyElement {
        let respondents = insights.onboarding.respondents;
        let counts: std::collections::HashMap<&str, f64> = insights
            .onboarding
            .options
            .iter()
            .map(|option| (option.option_id.as_str(), option.members))
            .collect();
        settings_card(cx)
            .children(card_heading(
                Some(t("space:insights.onboarding.title").into()),
                Some(
                    t_args(
                        "space:insights.onboarding.description",
                        &[("respondents", &number(respondents))],
                    )
                    .into(),
                ),
                cx,
            ))
            .children(onboarding.prompts.iter().map(|prompt| {
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .child(block_title(prompt.title.clone(), cx))
                    .children(prompt.options.iter().map(|option| {
                        let members = counts.get(option.id.as_str()).copied().unwrap_or(0.0);
                        share_row(
                            plain_label(option.title.clone()),
                            number(members),
                            share(members, respondents),
                        )
                    }))
            }))
            .into_any_element()
    }

    pub fn render_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let key = space_insights_query_key(&self.space_id, self.range);
        let state = query_client::state(&key, cx);
        let insights = query_client::data::<SpaceInsights>(&key, cx).cloned();
        let onboarding =
            query_client::data::<SpaceOnboarding>(&onboarding_query_key(&self.space_id), cx)
                .cloned()
                .filter(|onboarding| !onboarding.prompts.is_empty());
        let tabs: Vec<InsightsTab> = InsightsTab::ALL
            .into_iter()
            .filter(|tab| *tab != InsightsTab::Onboarding || onboarding.is_some())
            .collect();
        let visible_tab = if tabs.contains(&self.tab) {
            self.tab
        } else {
            InsightsTab::Overview
        };
        let header = self.header(insights.as_ref(), tabs, visible_tab, cx);

        let content = match insights {
            None if state.error.is_none() => div()
                .flex()
                .justify_center()
                .py(theme_spacing(6.0))
                .child(CircularProgress::new(
                    "space-insights-loading",
                    CircularProgressProps {
                        size: SizeValue::Size(Size::Sm),
                        ..CircularProgressProps::default()
                    },
                ))
                .into_any_element(),
            None => div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().colors.danger)
                .child(t("space:insights.loadError"))
                .into_any_element(),
            Some(insights) => {
                let charts = ChartContext::new(&insights);
                match (visible_tab, onboarding.as_ref()) {
                    (InsightsTab::Overview, _) => self.overview(&insights, &charts, cx),
                    (InsightsTab::Growth, _) => self.growth(&insights, &charts, cx),
                    (InsightsTab::Engagement, _) => self.engagement(&insights, &charts, window, cx),
                    (InsightsTab::Voice, _) => self.voice(&insights, &charts, cx),
                    (InsightsTab::Retention, _) => self.retention(&insights, cx),
                    (InsightsTab::Onboarding, Some(onboarding)) => {
                        self.onboarding(&insights, onboarding, cx)
                    }
                    (InsightsTab::Onboarding, None) => self.overview(&insights, &charts, cx),
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .max_w(px(PAGE_MAX_WIDTH))
            .child(header)
            .child(content)
            .into_any_element()
    }
}
