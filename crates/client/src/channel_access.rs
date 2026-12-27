use mutualzz_protocol::{PermissionOverwrite, Role};

use crate::channel_overwrites::{
    OverwriteDraft, OverwriteDraftMap, OverwriteState, OverwriteTargetKind, apply_overwrite_state,
    dirty_overwrite_keys, draft_for, make_overwrite_key, overwrite_state, parse_overwrite_key,
    remove_draft, set_draft,
};
use crate::permissions::{
    OverwriteTarget, PERMISSION_ADMINISTRATOR, PERMISSION_VIEW_CHANNEL, has_permission,
    resolve_base_bits, resolve_effective_channel_bits,
};

#[derive(Debug, Clone, Default)]
pub struct ChannelAccessContext {
    pub space_id: String,
    pub roles: Vec<Role>,
    pub parent_drafts: Option<OverwriteDraftMap>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelAccessEntry {
    pub key: String,
    pub id: String,
    pub kind: OverwriteTargetKind,
    pub is_administrator: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelAccess {
    pub is_private: bool,
    pub entries: Vec<ChannelAccessEntry>,
}

impl ChannelAccess {
    pub fn includes_member(&self, user_id: &str, member_role_ids: &[String]) -> bool {
        self.entries.iter().any(|entry| match entry.kind {
            OverwriteTargetKind::Member => entry.id == user_id,
            OverwriteTargetKind::Role => member_role_ids.contains(&entry.id),
        })
    }
}

fn is_empty_draft(draft: &OverwriteDraft) -> bool {
    *draft == OverwriteDraft::default()
}

fn to_overwrites(drafts: &OverwriteDraftMap) -> Vec<PermissionOverwrite> {
    drafts
        .iter()
        .map(|(key, draft)| {
            let (id, kind) = parse_overwrite_key(key);
            let (role_id, user_id) = match kind {
                OverwriteTargetKind::Role => (Some(id), None),
                OverwriteTargetKind::Member => (None, Some(id)),
            };
            PermissionOverwrite {
                role_id,
                user_id,
                allow: draft.allow,
                deny: draft.deny,
            }
        })
        .collect()
}

pub fn set_overwrite_draft(
    drafts: &mut OverwriteDraftMap,
    key: &str,
    draft: OverwriteDraft,
    space_id: &str,
) {
    let is_everyone = key == make_overwrite_key(space_id, OverwriteTargetKind::Role);
    if is_everyone && is_empty_draft(&draft) {
        remove_draft(drafts, key);
    } else {
        set_draft(drafts, key, draft);
    }
}

fn with_view_state(
    drafts: &OverwriteDraftMap,
    key: &str,
    state: OverwriteState,
) -> OverwriteDraftMap {
    let mut next = drafts.clone();
    let current = draft_for(drafts, key).copied().unwrap_or_default();
    let draft = apply_overwrite_state(&current, PERMISSION_VIEW_CHANNEL, state);
    if state == OverwriteState::Neutral && is_empty_draft(&draft) {
        remove_draft(&mut next, key);
    } else {
        set_draft(&mut next, key, draft);
    }
    next
}

fn can_view(
    drafts: &OverwriteDraftMap,
    context: &ChannelAccessContext,
    user_id: &str,
    member_role_ids: &[String],
) -> bool {
    let parent_overwrites = context
        .parent_drafts
        .as_ref()
        .map(to_overwrites)
        .unwrap_or_default();
    has_permission(
        resolve_effective_channel_bits(
            resolve_base_bits(&context.space_id, &context.roles, member_role_ids),
            &OverwriteTarget {
                everyone_role_id: &context.space_id,
                member_role_ids,
                user_id,
            },
            &parent_overwrites,
            &to_overwrites(drafts),
        ),
        PERMISSION_VIEW_CHANNEL,
    )
}

pub fn is_channel_private(drafts: &OverwriteDraftMap, context: &ChannelAccessContext) -> bool {
    let base_bits = resolve_base_bits(&context.space_id, &context.roles, &[]);
    !has_permission(base_bits, PERMISSION_ADMINISTRATOR) && !can_view(drafts, context, "", &[])
}

pub fn channel_access(drafts: &OverwriteDraftMap, context: &ChannelAccessContext) -> ChannelAccess {
    if !is_channel_private(drafts, context) {
        return ChannelAccess::default();
    }
    let mut entries: Vec<ChannelAccessEntry> = Vec::new();
    for role in &context.roles {
        if role.id == context.space_id {
            continue;
        }
        let role_ids = [role.id.clone()];
        let is_administrator = has_permission(
            resolve_base_bits(&context.space_id, &context.roles, &role_ids),
            PERMISSION_ADMINISTRATOR,
        );
        if is_administrator || can_view(drafts, context, "", &role_ids) {
            entries.push(ChannelAccessEntry {
                key: make_overwrite_key(&role.id, OverwriteTargetKind::Role),
                id: role.id.clone(),
                kind: OverwriteTargetKind::Role,
                is_administrator,
            });
        }
    }
    for (key, _draft) in context.parent_drafts.iter().flatten().chain(drafts) {
        let (id, kind) = parse_overwrite_key(key);
        let is_listed = entries.iter().any(|entry| entry.key == *key);
        if kind == OverwriteTargetKind::Member && !is_listed && can_view(drafts, context, &id, &[])
        {
            entries.push(ChannelAccessEntry {
                key: key.clone(),
                id,
                kind,
                is_administrator: false,
            });
        }
    }
    ChannelAccess {
        is_private: true,
        entries,
    }
}

pub fn set_channel_private(
    drafts: &OverwriteDraftMap,
    is_private: bool,
    context: &ChannelAccessContext,
) -> OverwriteDraftMap {
    let everyone_key = make_overwrite_key(&context.space_id, OverwriteTargetKind::Role);
    if is_private {
        return with_view_state(drafts, &everyone_key, OverwriteState::Deny);
    }
    let inherited = with_view_state(drafts, &everyone_key, OverwriteState::Neutral);
    if is_channel_private(&inherited, context) {
        with_view_state(drafts, &everyone_key, OverwriteState::Allow)
    } else {
        inherited
    }
}

pub fn grant_channel_access(drafts: &OverwriteDraftMap, key: &str) -> OverwriteDraftMap {
    with_view_state(drafts, key, OverwriteState::Allow)
}

pub fn revoke_channel_access(
    drafts: &OverwriteDraftMap,
    key: &str,
    context: &ChannelAccessContext,
) -> OverwriteDraftMap {
    let without_target = with_view_state(drafts, key, OverwriteState::Neutral);
    let still_has_access = channel_access(&without_target, context)
        .entries
        .iter()
        .any(|entry| entry.key == key);
    if !still_has_access {
        return without_target;
    }
    channel_access(drafts, context)
        .entries
        .iter()
        .filter(|entry| entry.key != key && !entry.is_administrator)
        .fold(
            set_channel_private(&without_target, true, context),
            |next, entry| with_view_state(&next, &entry.key, OverwriteState::Allow),
        )
}

pub fn is_overwrite_map_synced(drafts: &OverwriteDraftMap) -> bool {
    drafts.iter().all(|(_key, draft)| is_empty_draft(draft))
}

pub fn inherited_overwrite_state(
    parent_drafts: Option<&OverwriteDraftMap>,
    key: &str,
    bit: u64,
) -> OverwriteState {
    parent_drafts
        .and_then(|drafts| draft_for(drafts, key))
        .map_or(OverwriteState::Neutral, |draft| overwrite_state(draft, bit))
}

pub fn has_overwrite_changes(drafts: &OverwriteDraftMap, bases: &OverwriteDraftMap) -> bool {
    !dirty_overwrite_keys(drafts, bases).is_empty()
        || bases
            .iter()
            .any(|(key, _draft)| draft_for(drafts, key).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: u64 = PERMISSION_VIEW_CHANNEL;
    const ALLOW_VIEW: OverwriteDraft = OverwriteDraft {
        allow: VIEW,
        deny: 0,
    };
    const DENY_VIEW: OverwriteDraft = OverwriteDraft {
        allow: 0,
        deny: VIEW,
    };

    fn role(id: &str, allow: u64) -> Role {
        Role {
            id: id.to_owned(),
            allow,
            ..Role::default()
        }
    }

    fn context(parent_drafts: Option<OverwriteDraftMap>) -> ChannelAccessContext {
        ChannelAccessContext {
            space_id: "1".to_owned(),
            roles: vec![
                role("1", VIEW),
                role("2", 0),
                role("3", 0),
                role("4", PERMISSION_ADMINISTRATOR),
            ],
            parent_drafts,
        }
    }

    fn drafts(entries: &[(&str, OverwriteDraft)]) -> OverwriteDraftMap {
        entries
            .iter()
            .map(|(key, draft)| ((*key).to_owned(), *draft))
            .collect()
    }

    fn keys(drafts: &OverwriteDraftMap, context: &ChannelAccessContext) -> Vec<String> {
        channel_access(drafts, context)
            .entries
            .into_iter()
            .map(|entry| entry.key)
            .collect()
    }

    #[test]
    fn private_toggles_and_lists_who_has_access() {
        let context = context(None);
        let public = OverwriteDraftMap::new();
        assert!(!channel_access(&public, &context).is_private);

        let private = set_channel_private(&public, true, &context);
        assert_eq!(private, drafts(&[("r:1", DENY_VIEW)]));
        assert_eq!(keys(&private, &context), ["r:4"]);

        let granted = grant_channel_access(&grant_channel_access(&private, "r:2"), "u:9");
        let access = channel_access(&granted, &context);
        assert_eq!(keys(&granted, &context), ["r:2", "r:4", "u:9"]);
        assert!(access.includes_member("9", &[]));
        assert!(access.includes_member("8", &["2".to_owned()]));
        assert!(!access.includes_member("8", &["3".to_owned()]));

        let revoked = revoke_channel_access(&granted, "u:9", &context);
        assert_eq!(keys(&revoked, &context), ["r:2", "r:4"]);
        assert!(set_channel_private(&private, false, &context).is_empty());
    }

    #[test]
    fn a_private_category_applies_until_the_channel_overrides_it() {
        let parent = drafts(&[
            ("r:1", DENY_VIEW),
            ("r:2", ALLOW_VIEW),
            ("r:3", ALLOW_VIEW),
            ("u:9", ALLOW_VIEW),
        ]);
        let context = context(Some(parent.clone()));
        let synced = OverwriteDraftMap::new();
        assert!(is_overwrite_map_synced(&synced));
        assert_eq!(keys(&synced, &context), ["r:2", "r:3", "r:4", "u:9"]);
        assert_eq!(
            inherited_overwrite_state(Some(&parent), "r:2", VIEW),
            OverwriteState::Allow
        );

        let revoked = revoke_channel_access(&synced, "r:2", &context);
        assert!(!is_overwrite_map_synced(&revoked));
        assert_eq!(keys(&revoked, &context), ["r:3", "r:4", "u:9"]);

        let public = set_channel_private(&synced, false, &context);
        assert_eq!(public, drafts(&[("r:1", ALLOW_VIEW)]));
        assert!(!is_channel_private(&public, &context));
    }

    #[test]
    fn removed_targets_count_as_changes() {
        let bases = drafts(&[("r:2", ALLOW_VIEW)]);
        assert!(!has_overwrite_changes(&bases, &bases));
        assert!(has_overwrite_changes(&OverwriteDraftMap::new(), &bases));

        let mut edited = drafts(&[("r:1", DENY_VIEW)]);
        set_overwrite_draft(&mut edited, "r:1", OverwriteDraft::default(), "1");
        assert!(edited.is_empty());
        set_overwrite_draft(&mut edited, "r:2", OverwriteDraft::default(), "1");
        assert_eq!(edited.len(), 1);
    }
}
