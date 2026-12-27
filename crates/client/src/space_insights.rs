use serde::Deserialize;

use crate::query::QueryKey;

pub const SPACE_INSIGHTS_RANGES: [u16; 4] = [7, 30, 90, 120];
pub const SPACE_INSIGHTS_DEFAULT_RANGE: u16 = 30;
pub const SPACE_INSIGHTS_STALE_SECS: u64 = 5 * 60;

pub const JOIN_SOURCE_INVITE: u8 = 1;
pub const JOIN_SOURCE_VANITY: u8 = 2;
pub const JOIN_SOURCE_EXPLORE: u8 = 3;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsightsDay {
    pub day: String,
    #[serde(default)]
    pub members: f64,
    #[serde(default)]
    pub joins: f64,
    #[serde(default)]
    pub leaves: f64,
    #[serde(default)]
    pub kicks: f64,
    #[serde(default)]
    pub bans: f64,
    #[serde(default)]
    pub messages: f64,
    #[serde(default)]
    pub communicators: f64,
    #[serde(default)]
    pub visitors: f64,
    #[serde(default)]
    pub voice_minutes: f64,
    #[serde(default)]
    pub voice_members: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsightsSummary {
    #[serde(default)]
    pub members: f64,
    #[serde(default)]
    pub joins: f64,
    #[serde(default)]
    pub leaves: f64,
    #[serde(default)]
    pub kicks: f64,
    #[serde(default)]
    pub bans: f64,
    #[serde(default)]
    pub messages: f64,
    #[serde(default)]
    pub communicators: f64,
    #[serde(default)]
    pub visitors: f64,
    #[serde(default)]
    pub voice_minutes: f64,
    #[serde(default)]
    pub voice_members: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpaceInsightsJoinSource {
    pub source: u8,
    #[serde(default)]
    pub joins: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpaceInsightsInvite {
    pub code: String,
    #[serde(default)]
    pub joins: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsightsChannel {
    pub channel_id: String,
    #[serde(default)]
    pub messages: f64,
    #[serde(default)]
    pub talkers: f64,
    #[serde(default)]
    pub voice_minutes: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsightsActivation {
    #[serde(default)]
    pub new_members: f64,
    #[serde(default)]
    pub activated: f64,
    #[serde(default)]
    pub first_week_eligible: f64,
    #[serde(default)]
    pub first_week_retained: f64,
    #[serde(default)]
    pub first_month_eligible: f64,
    #[serde(default)]
    pub first_month_retained: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsightsOnboardingOption {
    pub option_id: String,
    #[serde(default)]
    pub members: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SpaceInsightsOnboarding {
    #[serde(default)]
    pub respondents: f64,
    #[serde(default)]
    pub options: Vec<SpaceInsightsOnboardingOption>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInsights {
    pub from: String,
    #[serde(default)]
    pub tracking_since: Option<String>,
    #[serde(default)]
    pub summary: SpaceInsightsSummary,
    #[serde(default)]
    pub days: Vec<SpaceInsightsDay>,
    #[serde(default)]
    pub join_sources: Vec<SpaceInsightsJoinSource>,
    #[serde(default)]
    pub top_invites: Vec<SpaceInsightsInvite>,
    #[serde(default)]
    pub top_channels: Vec<SpaceInsightsChannel>,
    #[serde(default)]
    pub activation: SpaceInsightsActivation,
    #[serde(default)]
    pub onboarding: SpaceInsightsOnboarding,
}

pub fn space_insights_query_key(space_id: &str, range: u16) -> QueryKey {
    QueryKey::new(["space-insights", space_id, &range.to_string()])
}

pub fn join_source_key(source: u8) -> &'static str {
    match source {
        JOIN_SOURCE_VANITY => "vanity",
        JOIN_SOURCE_EXPLORE => "explore",
        _ => "invite",
    }
}

pub fn share(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then(|| part / whole)
}

pub fn tracking_note_date(insights: &SpaceInsights) -> Option<Option<&str>> {
    match insights.tracking_since.as_deref() {
        None => Some(None),
        Some(since) if since > insights.from.as_str() => Some(Some(since)),
        Some(_) => None,
    }
}

pub fn shows_visitor_share(summary: &SpaceInsightsSummary) -> bool {
    summary.visitors >= summary.communicators && summary.visitors > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insights(from: &str, tracking_since: Option<&str>) -> SpaceInsights {
        serde_json::from_value(serde_json::json!({
            "spaceId": "1",
            "range": 30,
            "from": from,
            "to": "2026-12-26",
            "trackingSince": tracking_since,
        }))
        .unwrap()
    }

    #[test]
    fn tracking_note_shows_only_when_tracking_started_late_or_not_at_all() {
        assert_eq!(
            tracking_note_date(&insights("2026-11-27", None)),
            Some(None)
        );
        assert_eq!(
            tracking_note_date(&insights("2026-11-27", Some("2026-12-20"))),
            Some(Some("2026-12-20"))
        );
        assert_eq!(
            tracking_note_date(&insights("2026-11-27", Some("2026-11-01"))),
            None
        );
    }

    #[test]
    fn shares_need_a_whole_and_visitor_share_never_passes_one() {
        assert_eq!(share(1.0, 0.0), None);
        assert_eq!(share(1.0, 4.0), Some(0.25));
        let summary = SpaceInsightsSummary {
            communicators: 3.0,
            visitors: 1.0,
            ..SpaceInsightsSummary::default()
        };
        assert!(!shows_visitor_share(&summary));
    }

    #[test]
    fn join_sources_map_to_translation_keys() {
        assert_eq!(join_source_key(JOIN_SOURCE_INVITE), "invite");
        assert_eq!(join_source_key(JOIN_SOURCE_VANITY), "vanity");
        assert_eq!(join_source_key(JOIN_SOURCE_EXPLORE), "explore");
    }
}
