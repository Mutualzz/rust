use serde::Deserialize;

use super::ChildSafetyUser;

pub const LINK_SIGNAL_SUBJECT_TYPES: [&str; 2] = ["space", "user"];
pub const LINK_SIGNAL_PAGE_LIMIT: usize = 50;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkSignalSpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub locked_down: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkSignalUser {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinkSignalDomain {
    pub domain: String,
    pub count: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkSignal {
    pub subject_type: String,
    pub subject_id: String,
    #[serde(default)]
    pub space: Option<LinkSignalSpace>,
    #[serde(default)]
    pub user: Option<LinkSignalUser>,
    pub total: u64,
    pub bare_link_count: u64,
    pub ratio: f64,
    #[serde(default)]
    pub authors: Option<u64>,
    #[serde(default)]
    pub top_domains: Vec<LinkSignalDomain>,
    pub flagged: bool,
    #[serde(default)]
    pub first_flagged_at: Option<String>,
    pub computed_at: String,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    #[serde(default)]
    pub reviewed_by: Option<ChildSafetyUser>,
}

impl LinkSignal {
    pub fn is_space(&self) -> bool {
        self.subject_type == "space"
    }

    pub fn percent(&self) -> u64 {
        (self.ratio * 100.0).round().max(0.0) as u64
    }

    pub fn needs_review(&self) -> bool {
        self.flagged && self.reviewed_at.is_none()
    }

    pub fn shown_on_detail_page(&self) -> bool {
        self.flagged || self.bare_link_count > 0
    }

    pub fn subject_name(&self) -> Option<&str> {
        if self.is_space() {
            return self.space.as_ref().map(|space| space.name.as_str());
        }
        self.user.as_ref().map(|user| {
            user.global_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&user.username)
        })
    }

    pub fn domains_text(&self) -> String {
        self.top_domains
            .iter()
            .map(|entry| format!("{} ({})", entry.domain, entry.count))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn stats_key(&self) -> &'static str {
        if self.is_space() {
            "staff:linkSignals.messageStats"
        } else {
            "staff:linkSignals.postStats"
        }
    }
}

pub fn link_signal_subject_label_key(subject_type: &str) -> &'static str {
    if subject_type == "user" {
        "staff:linkSignals.users"
    } else {
        "staff:linkSignals.spaces"
    }
}

pub fn next_link_signal_offset(pages: &[Vec<LinkSignal>]) -> Option<usize> {
    let last = pages.last()?;
    (last.len() == LINK_SIGNAL_PAGE_LIMIT).then(|| pages.len() * LINK_SIGNAL_PAGE_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(value: serde_json::Value) -> LinkSignal {
        serde_json::from_value(value).expect("link signal")
    }

    fn space_signal() -> LinkSignal {
        signal(serde_json::json!({
            "subjectType": "space",
            "subjectId": "5",
            "space": { "id": "5", "name": "Drops", "icon": null, "lockedDown": true },
            "user": null,
            "total": 61,
            "bareLinkCount": 40,
            "ratio": 0.6557,
            "authors": 1,
            "topDomains": [
                { "domain": "mega.nz", "count": 30 },
                { "domain": "gofile.io", "count": 10 }
            ],
            "flagged": true,
            "firstFlaggedAt": "2026-12-12T10:00:00.000Z",
            "computedAt": "2026-12-12T10:00:00.000Z",
            "reviewedAt": null,
            "reviewedBy": null,
        }))
    }

    #[test]
    fn a_space_signal_reads_its_numbers() {
        let signal = space_signal();
        assert!(signal.is_space());
        assert_eq!(signal.percent(), 66);
        assert!(signal.needs_review());
        assert!(signal.shown_on_detail_page());
        assert_eq!(signal.subject_name(), Some("Drops"));
        assert_eq!(signal.domains_text(), "mega.nz (30), gofile.io (10)");
        assert_eq!(signal.stats_key(), "staff:linkSignals.messageStats");
        assert!(signal.space.as_ref().is_some_and(|space| space.locked_down));
    }

    #[test]
    fn a_user_signal_uses_the_global_name_and_post_text() {
        let signal = signal(serde_json::json!({
            "subjectType": "user",
            "subjectId": "7",
            "space": null,
            "user": { "id": "7", "username": "owner", "globalName": "", "disabled": false },
            "total": 0,
            "bareLinkCount": 0,
            "ratio": 0,
            "authors": null,
            "topDomains": [],
            "flagged": false,
            "firstFlaggedAt": null,
            "computedAt": "2026-12-12T10:00:00.000Z",
            "reviewedAt": "2026-12-12T11:00:00.000Z",
            "reviewedBy": { "id": "2", "username": "admin", "createdAt": "2026-01-01T00:00:00.000Z" },
        }));
        assert_eq!(signal.subject_name(), Some("owner"));
        assert_eq!(signal.stats_key(), "staff:linkSignals.postStats");
        assert!(!signal.needs_review());
        assert!(!signal.shown_on_detail_page());
    }

    #[test]
    fn the_next_offset_follows_full_pages() {
        let full: Vec<LinkSignal> = (0..LINK_SIGNAL_PAGE_LIMIT)
            .map(|_index| space_signal())
            .collect();
        assert_eq!(
            next_link_signal_offset(std::slice::from_ref(&full)),
            Some(LINK_SIGNAL_PAGE_LIMIT)
        );
        assert_eq!(next_link_signal_offset(&[full, vec![space_signal()]]), None);
        assert_eq!(next_link_signal_offset(&[]), None);
    }
}
