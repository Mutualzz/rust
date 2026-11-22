pub mod activities_list;
pub mod activity_icon;

use gpui::App;
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{TWEMOJI_URL, emoji_for_shortcode, emoji_for_unicode};
use mutualzz_client::presence::{
    PresenceActivity, custom_activity, non_custom_activities, parse_activities,
};
use mutualzz_protocol::PresencePayload;

use crate::stores::expression_store;

#[derive(Debug, Clone, PartialEq)]
pub enum StatusEmoji {
    Image(String),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomStatus {
    pub text: String,
    pub emoji: Option<StatusEmoji>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActivitySummary {
    pub status: String,
    pub custom: Option<CustomStatus>,
    pub activities: Vec<PresenceActivity>,
    pub lyric_line: Option<String>,
}

pub fn request_custom_status_emojis(
    presences: Vec<&PresencePayload>,
    rest: &RestClient,
    cx: &mut App,
) {
    let ids: Vec<String> = presences
        .into_iter()
        .flat_map(|presence| parse_activities(&presence.activities))
        .filter(|activity| activity.activity_type == "custom")
        .filter_map(|activity| activity.emoji().and_then(|emoji| emoji.id))
        .collect();
    for id in ids {
        let _ = expression_store::lookup(&id, rest, cx);
    }
}

fn status_emoji(activity: &PresenceActivity, rest: &RestClient, cx: &App) -> Option<StatusEmoji> {
    let emoji = activity.emoji()?;
    if let Some(id) = &emoji.id {
        return expression_store::peek(id, cx)
            .map(|expression| StatusEmoji::Image(rest.expression_url(&expression)));
    }
    if emoji.name.is_empty() {
        return None;
    }
    let shortcode = emoji.name.trim_matches(':');
    match emoji_for_unicode(&emoji.name).or_else(|| emoji_for_shortcode(shortcode)) {
        Some(standard) => Some(StatusEmoji::Image(format!(
            "{TWEMOJI_URL}/{}.svg",
            standard.hexcode.to_lowercase()
        ))),
        None => Some(StatusEmoji::Text(emoji.name)),
    }
}

pub fn summarize(
    presence: Option<&PresencePayload>,
    restricted: bool,
    rest: &RestClient,
    cx: &App,
) -> Option<ActivitySummary> {
    let presence = presence?;
    let activities = parse_activities(&presence.activities);
    let custom = custom_activity(&activities).and_then(|activity| {
        let text = activity.custom_status_text();
        let emoji = status_emoji(activity, rest, cx);
        (!text.is_empty() || emoji.is_some()).then_some(CustomStatus { text, emoji })
    });
    let others = if restricted {
        Vec::new()
    } else {
        non_custom_activities(&activities)
            .into_iter()
            .cloned()
            .collect()
    };
    let lyric_line = (!restricted)
        .then(|| {
            mutualzz_client::lyrics::find_lyrics_activity(&activities)
                .and_then(|activity| crate::stores::lyrics_store::current_line(activity, cx))
        })
        .flatten();
    Some(ActivitySummary {
        status: presence.status.clone(),
        custom,
        activities: others,
        lyric_line,
    })
}
