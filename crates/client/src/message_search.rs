use std::sync::LazyLock;

use regex::Regex;

pub const MESSAGE_SEARCH_HAS_FILTERS: [&str; 6] =
    ["link", "embed", "file", "image", "video", "sticker"];

static MODIFIER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:^|\s)(from|in|mentions|has|pinned|before|after):(?:"([^"]+)"|(\S+))"#)
        .expect("valid modifier pattern")
});
static WHITESPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("valid whitespace pattern"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchModifier {
    From,
    In,
    Mentions,
    Pinned,
    Before,
    After,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedMessageSearchQuery {
    pub text: String,
    pub from: Option<String>,
    pub in_channel: Option<String>,
    pub mentions: Option<String>,
    pub has: Vec<String>,
    pub pinned: Option<bool>,
    pub before: Option<String>,
    pub after: Option<String>,
}

fn format_modifier(key: &str, value: &str) -> String {
    if value.chars().any(char::is_whitespace) {
        format!("{key}:\"{value}\"")
    } else {
        format!("{key}:{value}")
    }
}

pub fn parse_message_search_query(raw: &str) -> ParsedMessageSearchQuery {
    let mut parsed = ParsedMessageSearchQuery::default();
    for captures in MODIFIER_PATTERN.captures_iter(raw) {
        let key = captures[1].to_lowercase();
        let value = captures
            .get(2)
            .or_else(|| captures.get(3))
            .map(|value| value.as_str().trim().to_owned())
            .unwrap_or_default();
        if value.is_empty() {
            continue;
        }
        match key.as_str() {
            "from" => parsed.from = Some(value),
            "in" => parsed.in_channel = Some(value),
            "mentions" => parsed.mentions = Some(value),
            "has" => {
                let normalized = value.to_lowercase();
                if MESSAGE_SEARCH_HAS_FILTERS.contains(&normalized.as_str())
                    && !parsed.has.contains(&normalized)
                {
                    parsed.has.push(normalized);
                }
            }
            "pinned" => parsed.pinned = Some(value.eq_ignore_ascii_case("true")),
            "before" => parsed.before = Some(value),
            "after" => parsed.after = Some(value),
            _ => {}
        }
    }
    let stripped = MODIFIER_PATTERN.replace_all(raw.trim(), " ");
    parsed.text = WHITESPACE.replace_all(&stripped, " ").trim().to_owned();
    parsed
}

pub fn build_message_search_query(parsed: &ParsedMessageSearchQuery) -> String {
    let mut parts = Vec::new();
    if !parsed.text.trim().is_empty() {
        parts.push(parsed.text.trim().to_owned());
    }
    if let Some(from) = &parsed.from {
        parts.push(format_modifier("from", from));
    }
    if let Some(in_channel) = &parsed.in_channel {
        parts.push(format_modifier("in", in_channel));
    }
    if let Some(mentions) = &parsed.mentions {
        parts.push(format_modifier("mentions", mentions));
    }
    for filter in &parsed.has {
        parts.push(format!("has:{filter}"));
    }
    if parsed.pinned == Some(true) {
        parts.push("pinned:true".to_owned());
    }
    if let Some(before) = &parsed.before {
        parts.push(format_modifier("before", before));
    }
    if let Some(after) = &parsed.after {
        parts.push(format_modifier("after", after));
    }
    parts.join(" ").trim().to_owned()
}

pub fn is_message_search_query_ready(raw: &str) -> bool {
    let parsed = parse_message_search_query(raw);
    if parsed.text.trim().chars().count() >= 2 {
        return true;
    }
    parsed.from.is_some()
        || parsed.in_channel.is_some()
        || parsed.mentions.is_some()
        || !parsed.has.is_empty()
        || parsed.pinned == Some(true)
        || parsed.before.is_some()
        || parsed.after.is_some()
}

pub fn set_message_search_modifier(
    raw: &str,
    modifier: SearchModifier,
    value: Option<String>,
) -> String {
    let mut parsed = parse_message_search_query(raw);
    match modifier {
        SearchModifier::From => parsed.from = value,
        SearchModifier::In => parsed.in_channel = value,
        SearchModifier::Mentions => parsed.mentions = value,
        SearchModifier::Pinned => parsed.pinned = value.map(|_| true),
        SearchModifier::Before => parsed.before = value,
        SearchModifier::After => parsed.after = value,
    }
    build_message_search_query(&parsed)
}

pub fn toggle_message_search_has_filter(raw: &str, filter: &str) -> String {
    let mut parsed = parse_message_search_query(raw);
    if let Some(index) = parsed.has.iter().position(|existing| existing == filter) {
        parsed.has.remove(index);
    } else {
        parsed.has.push(filter.to_owned());
    }
    build_message_search_query(&parsed)
}

pub fn has_message_search_has_filter(raw: &str, filter: &str) -> bool {
    parse_message_search_query(raw)
        .has
        .iter()
        .any(|existing| existing == filter)
}

pub fn format_search_result_time(
    time: chrono::DateTime<chrono::Local>,
    now: chrono::DateTime<chrono::Local>,
) -> String {
    let clock = crate::date_format::format_date("h:mm A", &time);
    if time.date_naive() == now.date_naive() {
        return clock;
    }
    if now
        .date_naive()
        .pred_opt()
        .is_some_and(|yesterday| yesterday == time.date_naive())
    {
        return format!("Yesterday {clock}");
    }
    crate::date_format::format_date("M/D/YYYY h:mm A", &time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn result_times_use_today_yesterday_or_the_full_date() {
        let now = chrono::Local
            .with_ymd_and_hms(2026, 11, 20, 15, 0, 0)
            .unwrap();
        let today = chrono::Local
            .with_ymd_and_hms(2026, 11, 20, 9, 5, 0)
            .unwrap();
        let yesterday = chrono::Local
            .with_ymd_and_hms(2026, 11, 19, 21, 30, 0)
            .unwrap();
        let older = chrono::Local.with_ymd_and_hms(2026, 3, 4, 0, 7, 0).unwrap();
        assert_eq!(format_search_result_time(today, now), "9:05 AM");
        assert_eq!(
            format_search_result_time(yesterday, now),
            "Yesterday 9:30 PM"
        );
        assert_eq!(format_search_result_time(older, now), "3/4/2026 12:07 AM");
    }

    #[test]
    fn parses_modifiers_quoted_values_and_leftover_text() {
        let parsed = parse_message_search_query(
            r#"hello  from:alice in:"general chat" HAS:Image has:image has:nope pinned:TRUE world"#,
        );
        assert_eq!(parsed.text, "hello world");
        assert_eq!(parsed.from.as_deref(), Some("alice"));
        assert_eq!(parsed.in_channel.as_deref(), Some("general chat"));
        assert_eq!(parsed.has, vec!["image".to_owned()]);
        assert_eq!(parsed.pinned, Some(true));
        assert_eq!(
            build_message_search_query(&parsed),
            r#"hello world from:alice in:"general chat" has:image pinned:true"#
        );
    }

    #[test]
    fn readiness_needs_two_characters_or_a_modifier() {
        assert!(!is_message_search_query_ready("a"));
        assert!(is_message_search_query_ready("ab"));
        assert!(is_message_search_query_ready("has:link"));
        assert!(!is_message_search_query_ready("pinned:false"));
        assert!(!is_message_search_query_ready("has:nothing"));
    }

    #[test]
    fn edits_modifiers_and_toggles_has_filters() {
        let query = set_message_search_modifier("cats", SearchModifier::From, Some("bob".into()));
        assert_eq!(query, "cats from:bob");
        let query = toggle_message_search_has_filter(&query, "file");
        assert_eq!(query, "cats from:bob has:file");
        assert!(has_message_search_has_filter(&query, "file"));
        let query = toggle_message_search_has_filter(&query, "file");
        assert_eq!(query, "cats from:bob");
        assert_eq!(
            set_message_search_modifier(&query, SearchModifier::Pinned, Some(String::new())),
            "cats from:bob pinned:true"
        );
        assert_eq!(
            set_message_search_modifier(&query, SearchModifier::From, None),
            "cats"
        );
    }
}
