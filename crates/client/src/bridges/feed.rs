use chrono::{DateTime, Local, NaiveDate};

use super::{BridgeFeedEntry, BridgeFeedKind, BridgeFeedSource};

const GROUP_GAP_MINUTES: i64 = 10;
pub const ACTIVITY_COLLAPSE_THRESHOLD: usize = 3;
pub const ACTIVITY_SUMMARY_NAME_LIMIT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityFamily {
    Server,
    Voice,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeFeedRow {
    Date {
        key: String,
        at: DateTime<Local>,
    },
    Message {
        key: String,
        entry: Box<BridgeFeedEntry>,
        header: bool,
    },
    Activity {
        key: String,
        family: ActivityFamily,
        entries: Vec<BridgeFeedEntry>,
    },
}

impl BridgeFeedRow {
    pub fn key(&self) -> &str {
        match self {
            Self::Date { key, .. } | Self::Message { key, .. } | Self::Activity { key, .. } => key,
        }
    }
}

impl BridgeFeedSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minecraft => "minecraft",
            Self::Discord => "discord",
            Self::App => "app",
            Self::Unknown => "unknown",
        }
    }
}

pub fn local_time(at: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(at)
        .ok()
        .map(|time| time.with_timezone(&Local))
}

fn local_day(at: &str) -> Option<NaiveDate> {
    local_time(at).map(|time| time.date_naive())
}

pub fn bridge_author_key(entry: &BridgeFeedEntry) -> String {
    entry
        .uuid
        .clone()
        .or_else(|| entry.user_id.clone())
        .or_else(|| entry.linked_user.as_ref().map(|user| user.id.clone()))
        .unwrap_or_else(|| format!("{}:{}", entry.source.as_str(), entry.name))
}

pub fn should_start_bridge_group(
    previous: Option<&BridgeFeedEntry>,
    entry: &BridgeFeedEntry,
) -> bool {
    let Some(previous) = previous else {
        return true;
    };
    if entry.kind != BridgeFeedKind::Chat || previous.kind != BridgeFeedKind::Chat {
        return true;
    }
    if bridge_author_key(previous) != bridge_author_key(entry) {
        return true;
    }
    if previous.source != entry.source {
        return true;
    }
    let (Some(previous_at), Some(at)) = (local_time(&previous.at), local_time(&entry.at)) else {
        return false;
    };
    if previous_at.date_naive() != at.date_naive() {
        return true;
    }
    (at - previous_at).num_milliseconds() > GROUP_GAP_MINUTES * 60 * 1000
}

fn activity_family_of(entry: &BridgeFeedEntry) -> Option<ActivityFamily> {
    match entry.kind {
        BridgeFeedKind::Join | BridgeFeedKind::Leave => Some(ActivityFamily::Server),
        BridgeFeedKind::VoiceJoin | BridgeFeedKind::VoiceLeave => Some(ActivityFamily::Voice),
        _ => None,
    }
}

pub fn build_feed_rows(entries: &[BridgeFeedEntry]) -> Vec<BridgeFeedRow> {
    let mut rows: Vec<BridgeFeedRow> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let previous = index.checked_sub(1).map(|previous| &entries[previous]);
        let at = local_time(&entry.at);
        let show_date = match at {
            Some(at) => previous
                .and_then(|previous| local_day(&previous.at))
                .is_none_or(|previous_day| previous_day != at.date_naive()),
            None => false,
        };

        if let (true, Some(at)) = (show_date, at) {
            rows.push(BridgeFeedRow::Date {
                key: format!("date:{}:{}", at.date_naive(), entry.id),
                at,
            });
        }

        if let Some(family) = activity_family_of(entry) {
            if !show_date
                && let Some(BridgeFeedRow::Activity {
                    family: last_family,
                    entries: group,
                    ..
                }) = rows.last_mut()
                && *last_family == family
            {
                group.push(entry.clone());
                continue;
            }
            rows.push(BridgeFeedRow::Activity {
                key: format!("activity:{}", entry.id),
                family,
                entries: vec![entry.clone()],
            });
            continue;
        }

        rows.push(BridgeFeedRow::Message {
            key: entry.id.clone(),
            entry: Box::new(entry.clone()),
            header: should_start_bridge_group(previous, entry),
        });
    }
    rows
}

pub fn row_splice<Row: PartialEq>(
    old_rows: &[Row],
    new_rows: &[Row],
) -> Option<(std::ops::Range<usize>, usize)> {
    let prefix = old_rows
        .iter()
        .zip(new_rows)
        .take_while(|(old_row, new_row)| old_row == new_row)
        .count();
    if prefix == old_rows.len() && prefix == new_rows.len() {
        return None;
    }
    let max_suffix = old_rows.len().min(new_rows.len()) - prefix;
    let suffix = old_rows
        .iter()
        .rev()
        .zip(new_rows.iter().rev())
        .take(max_suffix)
        .take_while(|(old_row, new_row)| old_row == new_row)
        .count();
    Some((
        prefix..old_rows.len() - suffix,
        new_rows.len() - prefix - suffix,
    ))
}

pub fn activity_players(entries: &[BridgeFeedEntry]) -> Vec<&BridgeFeedEntry> {
    let mut keys: Vec<String> = Vec::new();
    let mut players: Vec<&BridgeFeedEntry> = Vec::new();
    for entry in entries {
        let key = bridge_author_key(entry);
        match keys.iter().position(|existing| *existing == key) {
            Some(position) => players[position] = entry,
            None => {
                keys.push(key);
                players.push(entry);
            }
        }
    }
    players
}

pub fn split_event_label<'label>(
    label: &'label str,
    name: &str,
) -> (&'label str, bool, Vec<(&'label str, bool)>) {
    let name_index = (!name.is_empty()).then(|| label.find(name)).flatten();
    let (before, after) = match name_index {
        Some(index) => (&label[..index], &label[index + name.len()..]),
        None => ("", label),
    };
    let mut parts: Vec<(&str, bool)> = Vec::new();
    let mut rest = after;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find(']').map(|close| open + close) else {
            break;
        };
        if open > 0 {
            parts.push((&rest[..open], false));
        }
        parts.push((&rest[open..=close], true));
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        parts.push((rest, false));
    }
    (before, name_index.is_some(), parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: BridgeFeedKind, name: &str, at: &str) -> BridgeFeedEntry {
        BridgeFeedEntry {
            id: id.to_owned(),
            bridge_id: "bridge".to_owned(),
            server_id: "survival".to_owned(),
            source: BridgeFeedSource::Minecraft,
            kind,
            name: name.to_owned(),
            content: Some("hello".to_owned()),
            uuid: Some(format!("uuid-{name}")),
            user_id: None,
            avatar_url: None,
            advancement: None,
            prison: None,
            linked_user: None,
            at: at.to_owned(),
            pending: false,
            failed: false,
        }
    }

    fn at(minutes: i64) -> String {
        let base = Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap();
        (base + chrono::Duration::minutes(minutes)).to_rfc3339()
    }

    fn kinds(rows: &[BridgeFeedRow]) -> Vec<&'static str> {
        rows.iter()
            .map(|row| match row {
                BridgeFeedRow::Date { .. } => "date",
                BridgeFeedRow::Message { header: true, .. } => "header",
                BridgeFeedRow::Message { header: false, .. } => "message",
                BridgeFeedRow::Activity { .. } => "activity",
            })
            .collect()
    }

    #[test]
    fn chat_from_one_author_groups_until_ten_minutes_pass() {
        let rows = build_feed_rows(&[
            entry("1", BridgeFeedKind::Chat, "Steve", &at(0)),
            entry("2", BridgeFeedKind::Chat, "Steve", &at(5)),
            entry("3", BridgeFeedKind::Chat, "Steve", &at(16)),
            entry("4", BridgeFeedKind::Chat, "Alex", &at(17)),
        ]);
        assert_eq!(
            kinds(&rows),
            ["date", "header", "message", "header", "header"]
        );
    }

    #[test]
    fn joins_and_voice_events_collapse_into_activity_rows_per_family() {
        let rows = build_feed_rows(&[
            entry("1", BridgeFeedKind::Join, "Steve", &at(0)),
            entry("2", BridgeFeedKind::Leave, "Alex", &at(1)),
            entry("3", BridgeFeedKind::VoiceJoin, "Steve", &at(2)),
            entry("4", BridgeFeedKind::Chat, "Steve", &at(3)),
            entry("5", BridgeFeedKind::Join, "Steve", &at(4)),
        ]);
        assert_eq!(
            kinds(&rows),
            ["date", "activity", "activity", "header", "activity"]
        );
        let BridgeFeedRow::Activity {
            entries, family, ..
        } = &rows[1]
        else {
            panic!("expected activity");
        };
        assert_eq!(*family, ActivityFamily::Server);
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn a_new_day_starts_a_date_row_and_a_new_group() {
        let yesterday = (Local::now() - chrono::Duration::days(1)).to_rfc3339();
        let rows = build_feed_rows(&[
            entry("1", BridgeFeedKind::Chat, "Steve", &yesterday),
            entry("2", BridgeFeedKind::Chat, "Steve", &at(0)),
        ]);
        assert_eq!(kinds(&rows), ["date", "header", "date", "header"]);
    }

    #[test]
    fn author_key_prefers_uuid_then_user_then_source_and_name() {
        let mut chat = entry("1", BridgeFeedKind::Chat, "Steve", &at(0));
        assert_eq!(bridge_author_key(&chat), "uuid-Steve");
        chat.uuid = None;
        chat.user_id = Some("42".to_owned());
        assert_eq!(bridge_author_key(&chat), "42");
        chat.user_id = None;
        assert_eq!(bridge_author_key(&chat), "minecraft:Steve");
    }

    #[test]
    fn row_splice_finds_prepends_appends_and_no_change() {
        let first = entry("1", BridgeFeedKind::Chat, "Steve", &at(0));
        let second = entry("2", BridgeFeedKind::Chat, "Alex", &at(1));
        let third = entry("3", BridgeFeedKind::Chat, "Steve", &at(2));
        let base = build_feed_rows(std::slice::from_ref(&second));
        let prepended = build_feed_rows(&[first.clone(), second.clone()]);
        let appended = build_feed_rows(&[second.clone(), third.clone()]);
        assert_eq!(row_splice(&base, &base), None);
        assert_eq!(row_splice(&base, &prepended), Some((0..1, 2)));
        assert_eq!(row_splice(&base, &appended), Some((2..2, 1)));
    }

    #[test]
    fn activity_players_keep_first_order_with_the_latest_entry() {
        let entries = [
            entry("1", BridgeFeedKind::Join, "Steve", &at(0)),
            entry("2", BridgeFeedKind::Join, "Alex", &at(1)),
            entry("3", BridgeFeedKind::Leave, "Steve", &at(2)),
        ];
        let players = activity_players(&entries);
        assert_eq!(
            players
                .iter()
                .map(|player| player.id.as_str())
                .collect::<Vec<_>>(),
            ["3", "2"]
        );
    }

    #[test]
    fn event_labels_split_out_the_name_and_bracketed_parts() {
        let (before, has_name, parts) =
            split_event_label("Steve has made the advancement [Stone Age]", "Steve");
        assert_eq!(before, "");
        assert!(has_name);
        assert_eq!(
            parts,
            vec![(" has made the advancement ", false), ("[Stone Age]", true)]
        );

        let (before, has_name, parts) = split_event_label("Server restarted", "Steve");
        assert_eq!(before, "");
        assert!(!has_name);
        assert_eq!(parts, vec![("Server restarted", false)]);
    }
}
