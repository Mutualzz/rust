use chrono::{DateTime, Local, NaiveDate, Utc};
use mutualzz_protocol::User;
use serde::Deserialize;

use super::{USER_FLAGS, has_user_flag};
use crate::date_format::{format_date, format_naive_date};

pub const STAFF_PAGE_LIMIT: usize = 50;
pub const DATE_FORMAT: &str = "MMM D, YYYY";
pub const DATE_TIME_FORMAT: &str = "MMM D, YYYY h:mm A";

pub const STAFF_TOGGLEABLE_USER_FLAGS: [&str; 10] = [
    "Staff",
    "Verified",
    "Tester",
    "Employee",
    "Developer",
    "EarlySupporter",
    "BugHunter",
    "CommunityHelper",
    "Artist",
    "Creator",
];

pub const RESTRICT_DURATIONS: [(u32, &str); 6] = [
    (1, "staff:user.modals.restrict.durations.1h"),
    (6, "staff:user.modals.restrict.durations.6h"),
    (24, "staff:user.modals.restrict.durations.1d"),
    (72, "staff:user.modals.restrict.durations.3d"),
    (168, "staff:user.modals.restrict.durations.7d"),
    (720, "staff:user.modals.restrict.durations.30d"),
];

pub const DEFAULT_RESTRICT_HOURS: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffSection {
    Info,
    Flags,
    Actions,
    Sessions,
    Notes,
    Reports,
    Audit,
    SpaceLog,
}

impl StaffSection {
    pub const USER: [StaffSection; 7] = [
        StaffSection::Info,
        StaffSection::Flags,
        StaffSection::Actions,
        StaffSection::Sessions,
        StaffSection::Notes,
        StaffSection::Reports,
        StaffSection::Audit,
    ];

    pub const SPACE: [StaffSection; 7] = [
        StaffSection::Info,
        StaffSection::Flags,
        StaffSection::Actions,
        StaffSection::Notes,
        StaffSection::Reports,
        StaffSection::Audit,
        StaffSection::SpaceLog,
    ];

    pub fn title_key(self) -> &'static str {
        match self {
            StaffSection::Info => "staff:sections.info",
            StaffSection::Flags => "staff:sections.flags",
            StaffSection::Actions => "staff:sections.actions",
            StaffSection::Sessions => "staff:sections.sessions",
            StaffSection::Notes => "staff:sections.notes",
            StaffSection::Reports => "staff:nav.reports",
            StaffSection::Audit => "staff:sections.audit",
            StaffSection::SpaceLog => "staff:sections.spaceLog",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffUser {
    #[serde(flatten)]
    pub user: User,
    #[serde(default)]
    pub date_of_birth: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub age_verified_at: Option<String>,
    #[serde(default)]
    pub upload_quota: Option<crate::upload_quota::UploadQuota>,
    #[serde(default)]
    pub restricted_until: Option<String>,
}

impl StaffUser {
    pub fn flag_names(&self) -> Vec<&'static str> {
        USER_FLAGS
            .iter()
            .filter(|(name, _bit)| has_user_flag(&self.user, name))
            .map(|(name, _bit)| *name)
            .collect()
    }

    pub fn has_flag(&self, name: &str) -> bool {
        has_user_flag(&self.user, name)
    }

    pub fn is_restricted(&self, now: DateTime<Utc>) -> bool {
        self.restricted_until
            .as_deref()
            .and_then(parse_instant)
            .is_some_and(|until| until > now)
    }

    pub fn is_protected_from(&self, viewer: Option<&User>) -> bool {
        self.has_flag("Founder") && !viewer.is_some_and(|viewer| has_user_flag(viewer, "Founder"))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffPerson {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

impl StaffPerson {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffSession {
    pub session_id: String,
    pub created_at: i64,
    pub last_used_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffNote {
    pub id: String,
    pub content: String,
    pub created_at: String,
    pub author: StaffPerson,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffAction {
    pub id: String,
    pub action: String,
    #[serde(default)]
    pub reason: Option<String>,
    pub created_at: String,
    pub actor: StaffPerson,
    #[serde(default)]
    pub target: Option<StaffPerson>,
    #[serde(default)]
    pub space_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffNotesPage {
    pub notes: Vec<StaffNote>,
    pub has_more: bool,
}

impl StaffNotesPage {
    pub fn from_full_page(notes: Vec<StaffNote>) -> Self {
        let has_more = notes.len() == STAFF_PAGE_LIMIT;
        Self { notes, has_more }
    }

    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| self.notes.last().map(|note| note.id.clone()))
            .flatten()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffActionsPage {
    pub actions: Vec<StaffAction>,
    pub has_more: bool,
}

impl StaffActionsPage {
    pub fn from_full_page(actions: Vec<StaffAction>) -> Self {
        let has_more = actions.len() == STAFF_PAGE_LIMIT;
        Self { actions, has_more }
    }

    pub fn next_before(&self) -> Option<String> {
        self.has_more
            .then(|| self.actions.last().map(|action| action.id.clone()))
            .flatten()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StaffActors {
    pub actors: Vec<StaffPerson>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteMode {
    Soft,
    Hard,
}

impl DeleteMode {
    pub fn as_str(self) -> &'static str {
        match self {
            DeleteMode::Soft => "soft",
            DeleteMode::Hard => "hard",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DeleteOutcome {
    Hard { hard: bool },
    Soft(Box<StaffUser>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarnOutcome {
    #[serde(default)]
    pub email_sent: bool,
}

pub fn next_page_before<T>(page: &[T], id: impl Fn(&T) -> &str) -> Option<String> {
    (page.len() == STAFF_PAGE_LIMIT)
        .then(|| page.last().map(|last| id(last).to_owned()))
        .flatten()
}

pub fn confirm_username_matches(typed: &str, username: &str) -> bool {
    typed.trim().to_lowercase() == username.to_lowercase()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDescription {
    pub key: &'static str,
    pub args: Vec<(&'static str, String)>,
}

pub fn describe_action(action: &str) -> Result<ActionDescription, String> {
    let fixed = match action {
        "user.disable" => Some("staff:auditActions.disabledAccount"),
        "user.enable" => Some("staff:auditActions.enabledAccount"),
        "user.delete" => Some("staff:auditActions.softDeletedAccount"),
        "user.hard_delete" => Some("staff:auditActions.hardDeletedAccount"),
        "user.force_logout" => Some("staff:auditActions.forcedLogout"),
        "user.session_revoke" => Some("staff:auditActions.revokedSession"),
        "user.profile_update" => Some("staff:auditActions.updatedProfile"),
        "user.warn" => Some("staff:auditActions.warnedUser"),
        "user.restrict" => Some("staff:auditActions.restrictedUser"),
        "user.restrict_lift" => Some("staff:auditActions.liftedRestriction"),
        "space.delete" => Some("staff:auditActions.shutDownSpace"),
        "space.lockdown" => Some("staff:auditActions.lockedDownSpace"),
        "space.lockdown_lift" => Some("staff:auditActions.liftedSpaceLockdown"),
        "space.vanity_update" => Some("staff:auditActions.changedSpaceVanity"),
        "space.application_reject" => Some("staff:auditActions.rejectedApplication"),
        "child_safety.purge" => Some("staff:auditActions.purgedQuarantine"),
        "child_safety.legal_hold" => Some("staff:auditActions.placedLegalHold"),
        "child_safety.legal_hold_clear" => Some("staff:auditActions.clearedLegalHold"),
        "child_safety.retry" => Some("staff:auditActions.retriedReport"),
        "child_safety.link_signal_review" => Some("staff:auditActions.reviewedLinkSignal"),
        _ => None,
    };
    if let Some(key) = fixed {
        return Ok(ActionDescription {
            key,
            args: Vec::new(),
        });
    }
    let flag_actions = [
        (
            "user.flag.",
            "staff:auditActions.grantedFlag",
            "staff:auditActions.revokedFlag",
        ),
        (
            "space.flag.",
            "staff:auditActions.grantedSpaceFlag",
            "staff:auditActions.revokedSpaceFlag",
        ),
    ];
    for (prefix, granted_key, revoked_key) in flag_actions {
        let Some(rest) = action.strip_prefix(prefix) else {
            continue;
        };
        let flag_and_verb = rest
            .strip_suffix(".grant")
            .map(|flag| (flag, granted_key))
            .or_else(|| rest.strip_suffix(".revoke").map(|flag| (flag, revoked_key)));
        if let Some((flag, key)) = flag_and_verb.filter(|(flag, _key)| !flag.is_empty()) {
            return Ok(ActionDescription {
                key,
                args: vec![("flag", flag.to_owned())],
            });
        }
    }
    if let Some(rest) = action.strip_prefix("nsfw.") {
        let type_and_key = rest
            .strip_suffix(".mark")
            .map(|content_type| (content_type, "staff:auditActions.markedNsfw"))
            .or_else(|| {
                rest.strip_suffix(".unmark")
                    .map(|content_type| (content_type, "staff:auditActions.unmarkedNsfw"))
            });
        if let Some((content_type, key)) =
            type_and_key.filter(|(content_type, _key)| !content_type.is_empty())
        {
            return Ok(ActionDescription {
                key,
                args: vec![("type", content_type.to_owned())],
            });
        }
    }
    if let Some(content_type) = action
        .strip_prefix("content.remove_media.")
        .filter(|content_type| !content_type.is_empty())
    {
        return Ok(ActionDescription {
            key: "staff:auditActions.removedMedia",
            args: vec![("type", content_type.to_owned())],
        });
    }
    if let Some(content_type) = action
        .strip_prefix("content.takedown.")
        .filter(|content_type| !content_type.is_empty())
    {
        return Ok(ActionDescription {
            key: "staff:auditActions.tookDownContent",
            args: vec![("type", content_type.to_owned())],
        });
    }
    Err(action.to_owned())
}

fn parse_instant(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

pub fn format_staff_date(value: &str, format: &str) -> String {
    if let Some(instant) = parse_instant(value) {
        return format_date(format, &instant.with_timezone(&Local));
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|date| format_naive_date(format, date))
        .unwrap_or_else(|_| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nsfw_and_media_actions_have_labels() {
        let marked = describe_action("nsfw.channel.mark").expect("mark");
        assert_eq!(marked.key, "staff:auditActions.markedNsfw");
        assert_eq!(marked.args, vec![("type", "channel".to_owned())]);
        assert_eq!(
            describe_action("nsfw.post.unmark").map(|description| description.key),
            Ok("staff:auditActions.unmarkedNsfw")
        );
        assert_eq!(
            describe_action("content.remove_media.message").map(|description| description.key),
            Ok("staff:auditActions.removedMedia")
        );
    }

    fn staff_user(flags: u64, restricted_until: Option<&str>) -> StaffUser {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "username": "bob",
            "email": "bob@example.com",
            "flags": flags.to_string(),
            "dateOfBirth": "2000-01-02",
            "createdAt": "2024-05-06T07:08:09.000Z",
            "restrictedUntil": restricted_until,
        }))
        .expect("staff user")
    }

    #[test]
    fn staff_user_decodes_private_fields_next_to_the_user() {
        let user = staff_user(0b11, None);
        assert_eq!(user.user.username, "bob");
        assert_eq!(user.user.email.as_deref(), Some("bob@example.com"));
        assert_eq!(user.date_of_birth.as_deref(), Some("2000-01-02"));
        assert_eq!(user.flag_names(), vec!["Staff", "Verified"]);
    }

    #[test]
    fn restriction_only_counts_while_it_is_in_the_future() {
        let now = parse_instant("2025-01-01T00:00:00Z").expect("now");
        assert!(staff_user(0, Some("2025-01-02T00:00:00.000Z")).is_restricted(now));
        assert!(!staff_user(0, Some("2024-12-31T00:00:00.000Z")).is_restricted(now));
        assert!(!staff_user(0, None).is_restricted(now));
    }

    #[test]
    fn founders_are_protected_from_non_founders() {
        let founder = staff_user(1 << 5, None);
        let staff = staff_user(1, None);
        assert!(founder.is_protected_from(Some(&staff.user)));
        assert!(!founder.is_protected_from(Some(&founder.user)));
        assert!(!staff.is_protected_from(Some(&staff.user)));
    }

    #[test]
    fn delete_outcome_tells_hard_and_soft_deletes_apart() {
        let hard: DeleteOutcome =
            serde_json::from_value(serde_json::json!({ "success": true, "hard": true }))
                .expect("hard");
        assert!(matches!(hard, DeleteOutcome::Hard { hard: true }));
        let soft: DeleteOutcome =
            serde_json::from_value(serde_json::json!({ "id": "1", "username": "bob" }))
                .expect("soft");
        assert!(matches!(soft, DeleteOutcome::Soft(_)));
    }

    #[test]
    fn actions_map_to_their_audit_labels() {
        assert_eq!(
            describe_action("user.warn").map(|description| description.key),
            Ok("staff:auditActions.warnedUser")
        );
        let granted = describe_action("user.flag.Staff.grant").expect("grant");
        assert_eq!(granted.key, "staff:auditActions.grantedFlag");
        assert_eq!(granted.args, vec![("flag", "Staff".to_owned())]);
        let takedown = describe_action("content.takedown.message").expect("takedown");
        assert_eq!(takedown.args, vec![("type", "message".to_owned())]);
        assert_eq!(
            describe_action("something.else").map(|description| description.key),
            Err("something.else".to_owned())
        );
    }

    #[test]
    fn confirm_username_ignores_case_and_whitespace() {
        assert!(confirm_username_matches("  BoB ", "bob"));
        assert!(!confirm_username_matches("bobby", "bob"));
    }

    #[test]
    fn staff_pages_continue_from_the_last_id_of_a_full_page() {
        let full: Vec<String> = (0..STAFF_PAGE_LIMIT)
            .map(|index| index.to_string())
            .collect();
        assert_eq!(
            next_page_before(&full, String::as_str),
            Some("49".to_owned())
        );
        assert_eq!(next_page_before(&full[..2], String::as_str), None);
    }
}
