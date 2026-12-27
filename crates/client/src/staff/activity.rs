use mutualzz_i18n::{t, t_args};

use super::{StaffAction, StaffPage, describe_action};

pub const ANY_ACTIVITY_FILTER: &str = "any";

pub const STAFF_ACTION_CATEGORIES: [(&str, &str); 5] = [
    ("users", "staff:nav.users"),
    ("spaces", "staff:nav.spaces"),
    ("content", "staff:activity.contentCategory"),
    ("reports", "staff:nav.reports"),
    ("changelogs", "staff:nav.changelogs"),
];

pub fn staff_action_list_fields(
    actor_id: &str,
    category: &str,
    before: Option<&str>,
) -> serde_json::Value {
    let mut fields = serde_json::Map::new();
    if actor_id != ANY_ACTIVITY_FILTER {
        fields.insert("actorId".to_owned(), actor_id.into());
    }
    if category != ANY_ACTIVITY_FILTER {
        fields.insert("category".to_owned(), category.into());
    }
    if let Some(before) = before {
        fields.insert("before".to_owned(), before.into());
    }
    fields.into()
}

pub fn staff_action_page(entry: &StaffAction) -> Option<StaffPage> {
    entry
        .space_id
        .clone()
        .filter(|_| entry.action != "space.delete")
        .map(StaffPage::Space)
        .or_else(|| {
            entry
                .target
                .as_ref()
                .map(|target| StaffPage::User(target.id.clone()))
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalActionKind {
    Fixed(&'static str),
    Flag { key: &'static str, flag: String },
    Takedown { content_type: String },
}

pub fn global_action_kind(action: &str) -> Option<GlobalActionKind> {
    let fixed = match action {
        "user.disable" => Some("staff:auditActions.global.disabled"),
        "user.enable" => Some("staff:auditActions.global.enabled"),
        "user.delete" => Some("staff:auditActions.global.softDeleted"),
        "user.hard_delete" => Some("staff:auditActions.global.hardDeleted"),
        "user.force_logout" => Some("staff:auditActions.global.forcedLogout"),
        "user.session_revoke" => Some("staff:auditActions.global.revokedSession"),
        "user.profile_update" => Some("staff:auditActions.global.updatedProfile"),
        "user.warn" => Some("staff:auditActions.global.warned"),
        "user.restrict" => Some("staff:auditActions.global.restricted"),
        "user.restrict_lift" => Some("staff:auditActions.global.liftedRestriction"),
        "space.delete" => Some("staff:auditActions.global.shutDownSpace"),
        "space.lockdown" => Some("staff:auditActions.global.lockedDownSpace"),
        "space.lockdown_lift" => Some("staff:auditActions.global.liftedSpaceLockdown"),
        "space.vanity_update" => Some("staff:auditActions.global.changedSpaceVanity"),
        "space.application_reject" => Some("staff:auditActions.global.rejectedApplication"),
        "changelog.publish" => Some("staff:auditActions.global.publishedChangelog"),
        "child_safety.purge" => Some("staff:auditActions.global.purgedQuarantine"),
        "child_safety.legal_hold" => Some("staff:auditActions.global.placedLegalHold"),
        "child_safety.legal_hold_clear" => Some("staff:auditActions.global.clearedLegalHold"),
        "child_safety.retry" => Some("staff:auditActions.global.retriedReport"),
        "child_safety.link_signal_review" => Some("staff:auditActions.global.reviewedLinkSignal"),
        "changelog.delete" => Some("staff:auditActions.global.deletedChangelog"),
        "status.maintenance_start" => Some("staff:auditActions.global.startedMaintenance"),
        "status.maintenance_end" => Some("staff:auditActions.global.endedMaintenance"),
        "status.incident_create" => Some("staff:auditActions.global.postedIncident"),
        "status.incident_update" => Some("staff:auditActions.global.updatedIncident"),
        "status.incident_delete" => Some("staff:auditActions.global.deletedIncident"),
        _ => None,
    };
    if let Some(key) = fixed {
        return Some(GlobalActionKind::Fixed(key));
    }
    let flag_actions = [
        (
            "user.flag.",
            "staff:auditActions.global.grantedFlag",
            "staff:auditActions.global.revokedFlag",
        ),
        (
            "space.flag.",
            "staff:auditActions.global.grantedSpaceFlag",
            "staff:auditActions.global.revokedSpaceFlag",
        ),
    ];
    for (prefix, granted_key, revoked_key) in flag_actions {
        let Some(rest) = action.strip_prefix(prefix) else {
            continue;
        };
        let flag_and_key = rest
            .strip_suffix(".grant")
            .map(|flag| (flag, granted_key))
            .or_else(|| rest.strip_suffix(".revoke").map(|flag| (flag, revoked_key)));
        if let Some((flag, key)) = flag_and_key.filter(|(flag, _key)| !flag.is_empty()) {
            return Some(GlobalActionKind::Flag {
                key,
                flag: flag.to_owned(),
            });
        }
    }
    action
        .strip_prefix("content.takedown.")
        .filter(|content_type| !content_type.is_empty())
        .map(|content_type| GlobalActionKind::Takedown {
            content_type: content_type.to_owned(),
        })
}

pub fn removed_user_name(reason: &str) -> Option<&str> {
    let name = reason.strip_prefix('@')?;
    let end = name
        .find(|character: char| character.is_whitespace() || character == '(')
        .unwrap_or(name.len());
    (end > 0).then(|| &name[..end])
}

pub fn global_action_target(entry: &StaffAction) -> String {
    if let Some(target) = &entry.target {
        return target.display_name().to_owned();
    }
    if entry.action == "user.hard_delete"
        && let Some(name) = entry.reason.as_deref().and_then(removed_user_name)
    {
        return t_args("staff:activity.removedUserNamed", &[("name", &name)]);
    }
    t("staff:activity.removedUser")
}

pub fn describe_global_action(entry: &StaffAction) -> String {
    let actor = entry.actor.display_name().to_owned();
    let target = global_action_target(entry);
    if (entry.action.starts_with("nsfw.") || entry.action.starts_with("content.remove_media."))
        && let Ok(description) = describe_action(&entry.action)
    {
        let args: Vec<(&str, &dyn std::fmt::Display)> = description
            .args
            .iter()
            .map(|(name, value)| (*name, value as &dyn std::fmt::Display))
            .collect();
        return format!("{actor} {}", t_args(description.key, &args));
    }
    match global_action_kind(&entry.action) {
        Some(GlobalActionKind::Fixed(key)) => {
            t_args(key, &[("actor", &actor), ("target", &target)])
        }
        Some(GlobalActionKind::Flag { key, flag }) => t_args(
            key,
            &[("actor", &actor), ("flag", &flag), ("target", &target)],
        ),
        Some(GlobalActionKind::Takedown { content_type }) => t_args(
            "staff:auditActions.global.tookDownContent",
            &[("actor", &actor), ("type", &content_type)],
        ),
        None => format!("{actor} {} {target}", entry.action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_actions_map_to_their_keys() {
        assert_eq!(
            global_action_kind("changelog.publish"),
            Some(GlobalActionKind::Fixed(
                "staff:auditActions.global.publishedChangelog"
            ))
        );
        assert_eq!(
            global_action_kind("user.flag.Developer.revoke"),
            Some(GlobalActionKind::Flag {
                key: "staff:auditActions.global.revokedFlag",
                flag: "Developer".to_owned(),
            })
        );
        assert_eq!(
            global_action_kind("space.flag.Partnered.grant"),
            Some(GlobalActionKind::Flag {
                key: "staff:auditActions.global.grantedSpaceFlag",
                flag: "Partnered".to_owned(),
            })
        );
        assert_eq!(
            global_action_kind("content.takedown.post"),
            Some(GlobalActionKind::Takedown {
                content_type: "post".to_owned(),
            })
        );
        assert_eq!(global_action_kind("unknown.thing"), None);
    }

    #[test]
    fn activity_filters_leave_out_any() {
        assert_eq!(
            staff_action_list_fields(ANY_ACTIVITY_FILTER, ANY_ACTIVITY_FILTER, None),
            serde_json::json!({})
        );
        assert_eq!(
            staff_action_list_fields("1", "spaces", Some("7")),
            serde_json::json!({ "actorId": "1", "category": "spaces", "before": "7" })
        );
    }

    #[test]
    fn space_actions_open_the_space_unless_it_was_deleted() {
        let entry = |action: &str| -> StaffAction {
            serde_json::from_value(serde_json::json!({
                "id": "1",
                "action": action,
                "spaceId": "5",
                "createdAt": "2026-11-28T00:00:00.000Z",
                "actor": { "id": "2", "username": "staff" },
                "target": { "id": "3", "username": "owner" },
            }))
            .expect("action")
        };
        assert_eq!(
            staff_action_page(&entry("space.lockdown")),
            Some(StaffPage::Space("5".to_owned()))
        );
        assert_eq!(
            staff_action_page(&entry("space.delete")),
            Some(StaffPage::User("3".to_owned()))
        );
    }

    #[test]
    fn removed_user_names_come_from_the_reason_prefix() {
        assert_eq!(removed_user_name("@bob (spam)"), Some("bob"));
        assert_eq!(removed_user_name("@bob"), Some("bob"));
        assert_eq!(removed_user_name("@ bob"), None);
        assert_eq!(removed_user_name("bob"), None);
    }
}
