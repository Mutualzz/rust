use mutualzz_i18n::{t, t_args};

use super::StaffAction;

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
        "changelog.publish" => Some("staff:auditActions.global.publishedChangelog"),
        "changelog.delete" => Some("staff:auditActions.global.deletedChangelog"),
        _ => None,
    };
    if let Some(key) = fixed {
        return Some(GlobalActionKind::Fixed(key));
    }
    if let Some(rest) = action.strip_prefix("user.flag.") {
        let flag_and_key = rest
            .strip_suffix(".grant")
            .map(|flag| (flag, "staff:auditActions.global.grantedFlag"))
            .or_else(|| {
                rest.strip_suffix(".revoke")
                    .map(|flag| (flag, "staff:auditActions.global.revokedFlag"))
            });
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
            global_action_kind("content.takedown.post"),
            Some(GlobalActionKind::Takedown {
                content_type: "post".to_owned(),
            })
        );
        assert_eq!(global_action_kind("unknown.thing"), None);
    }

    #[test]
    fn removed_user_names_come_from_the_reason_prefix() {
        assert_eq!(removed_user_name("@bob (spam)"), Some("bob"));
        assert_eq!(removed_user_name("@bob"), Some("bob"));
        assert_eq!(removed_user_name("@ bob"), None);
        assert_eq!(removed_user_name("bob"), None);
    }
}
