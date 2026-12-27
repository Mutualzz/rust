use std::collections::HashSet;

use mutualzz_protocol::PermissionOverwrite;

use crate::permission_groups::{PermissionGroup, PermissionItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteState {
    Allow,
    Deny,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteTargetKind {
    Role,
    Member,
}

impl OverwriteTargetKind {
    pub fn query_value(self) -> &'static str {
        match self {
            OverwriteTargetKind::Role => "role",
            OverwriteTargetKind::Member => "member",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OverwriteDraft {
    pub allow: u64,
    pub deny: u64,
}

pub type OverwriteDraftMap = Vec<(String, OverwriteDraft)>;

pub fn overwrite_key(overwrite: &PermissionOverwrite) -> String {
    if let Some(role_id) = overwrite.role_id.as_deref().filter(|id| !id.is_empty()) {
        return format!("r:{role_id}");
    }
    if let Some(user_id) = overwrite.user_id.as_deref().filter(|id| !id.is_empty()) {
        return format!("u:{user_id}");
    }
    "x".to_owned()
}

pub fn make_overwrite_key(id: &str, kind: OverwriteTargetKind) -> String {
    match kind {
        OverwriteTargetKind::Role => format!("r:{id}"),
        OverwriteTargetKind::Member => format!("u:{id}"),
    }
}

pub fn parse_overwrite_key(key: &str) -> (String, OverwriteTargetKind) {
    let mut parts = key.split(':');
    let prefix = parts.next().unwrap_or_default();
    let id = parts.next().unwrap_or_default().to_owned();
    let kind = if prefix == "r" {
        OverwriteTargetKind::Role
    } else {
        OverwriteTargetKind::Member
    };
    (id, kind)
}

pub fn overwrite_state(draft: &OverwriteDraft, bit: u64) -> OverwriteState {
    if draft.allow & bit == bit {
        OverwriteState::Allow
    } else if draft.deny & bit == bit {
        OverwriteState::Deny
    } else {
        OverwriteState::Neutral
    }
}

pub fn apply_overwrite_state(
    draft: &OverwriteDraft,
    bit: u64,
    next: OverwriteState,
) -> OverwriteDraft {
    let mut allow = draft.allow & !bit;
    let mut deny = draft.deny & !bit;
    match next {
        OverwriteState::Allow => allow |= bit,
        OverwriteState::Deny => deny |= bit,
        OverwriteState::Neutral => {}
    }
    OverwriteDraft { allow, deny }
}

pub fn toggle_overwrite_state(
    draft: &OverwriteDraft,
    bit: u64,
    next: OverwriteState,
) -> OverwriteDraft {
    let current = overwrite_state(draft, bit);
    apply_overwrite_state(
        draft,
        bit,
        if current == next {
            OverwriteState::Neutral
        } else {
            next
        },
    )
}

pub fn build_overwrite_draft_map(overwrites: &[PermissionOverwrite]) -> OverwriteDraftMap {
    let mut map: OverwriteDraftMap = Vec::new();
    for overwrite in overwrites {
        let key = overwrite_key(overwrite);
        let draft = OverwriteDraft {
            allow: overwrite.allow,
            deny: overwrite.deny,
        };
        match map.iter_mut().find(|(existing, _draft)| *existing == key) {
            Some(entry) => entry.1 = draft,
            None => map.push((key, draft)),
        }
    }
    map
}

pub fn draft_for<'map>(map: &'map OverwriteDraftMap, key: &str) -> Option<&'map OverwriteDraft> {
    map.iter()
        .find(|(existing, _draft)| existing == key)
        .map(|(_key, draft)| draft)
}

pub fn set_draft(map: &mut OverwriteDraftMap, key: &str, draft: OverwriteDraft) {
    match map.iter_mut().find(|(existing, _draft)| existing == key) {
        Some(entry) => entry.1 = draft,
        None => map.push((key.to_owned(), draft)),
    }
}

pub fn remove_draft(map: &mut OverwriteDraftMap, key: &str) {
    map.retain(|(existing, _draft)| existing != key);
}

pub fn dirty_overwrite_keys(
    drafts: &OverwriteDraftMap,
    bases: &OverwriteDraftMap,
) -> HashSet<String> {
    drafts
        .iter()
        .filter(|(key, draft)| draft_for(bases, key) != Some(draft))
        .map(|(key, _draft)| key.clone())
        .collect()
}

pub fn sync_overwrite_drafts(
    previous_drafts: &OverwriteDraftMap,
    previous_bases: &OverwriteDraftMap,
    synced: &OverwriteDraftMap,
) -> OverwriteDraftMap {
    let mut next = synced.clone();
    for (key, _draft) in previous_bases {
        if draft_for(previous_drafts, key).is_none() {
            remove_draft(&mut next, key);
        }
    }
    for (key, draft) in previous_drafts {
        let base = draft_for(previous_bases, key);
        let edited = base.is_some_and(|base| base != draft);
        let added = base.is_none() && draft_for(synced, key).is_none();
        if edited || added {
            set_draft(&mut next, key, *draft);
        }
    }
    next
}

pub fn channel_permission_groups(kind: &str) -> Vec<&'static PermissionGroup> {
    crate::permission_groups::CHANNEL_PERMISSION_GROUPS
        .iter()
        .filter(|group| group.channel_types.contains(&kind))
        .collect()
}

pub fn filter_permission_groups(
    groups: &[&'static PermissionGroup],
    query: &str,
) -> Vec<(&'static PermissionGroup, Vec<&'static PermissionItem>)> {
    let query = query.trim().to_lowercase();
    groups
        .iter()
        .map(|group| {
            let items: Vec<&'static PermissionItem> = group
                .items
                .iter()
                .filter(|item| {
                    query.is_empty()
                        || item.label.to_lowercase().contains(&query)
                        || item.description.to_lowercase().contains(&query)
                })
                .collect();
            (*group, items)
        })
        .filter(|(_group, items)| query.is_empty() || !items.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overwrite(
        role: Option<&str>,
        user: Option<&str>,
        allow: u64,
        deny: u64,
    ) -> PermissionOverwrite {
        PermissionOverwrite {
            role_id: role.map(str::to_owned),
            user_id: user.map(str::to_owned),
            allow,
            deny,
        }
    }

    #[test]
    fn toggling_a_state_twice_returns_to_neutral() {
        let draft = OverwriteDraft::default();
        let allowed = toggle_overwrite_state(&draft, 4, OverwriteState::Allow);
        assert_eq!(overwrite_state(&allowed, 4), OverwriteState::Allow);
        let denied = toggle_overwrite_state(&allowed, 4, OverwriteState::Deny);
        assert_eq!(denied, OverwriteDraft { allow: 0, deny: 4 });
        let neutral = toggle_overwrite_state(&denied, 4, OverwriteState::Deny);
        assert_eq!(neutral, OverwriteDraft::default());
    }

    #[test]
    fn drafts_keep_order_track_dirty_keys_and_survive_syncs() {
        let bases = build_overwrite_draft_map(&[
            overwrite(Some("1"), None, 4, 0),
            overwrite(None, Some("9"), 0, 8),
        ]);
        assert_eq!(bases[0].0, "r:1");
        assert_eq!(
            parse_overwrite_key("u:9"),
            ("9".to_owned(), OverwriteTargetKind::Member)
        );
        let mut drafts = bases.clone();
        set_draft(&mut drafts, "r:1", OverwriteDraft { allow: 6, deny: 0 });
        set_draft(&mut drafts, "r:2", OverwriteDraft::default());
        let dirty = dirty_overwrite_keys(&drafts, &bases);
        assert!(dirty.contains("r:1") && dirty.contains("r:2") && !dirty.contains("u:9"));
        let synced = build_overwrite_draft_map(&[overwrite(None, Some("9"), 0, 16)]);
        let merged = sync_overwrite_drafts(&drafts, &bases, &synced);
        assert_eq!(
            draft_for(&merged, "u:9"),
            Some(&OverwriteDraft { allow: 0, deny: 16 })
        );
        assert_eq!(
            draft_for(&merged, "r:1"),
            Some(&OverwriteDraft { allow: 6, deny: 0 })
        );
        assert!(draft_for(&merged, "r:2").is_some());
        let emptied = sync_overwrite_drafts(&bases, &bases, &Vec::new());
        assert!(emptied.is_empty());
        let mut removed = bases.clone();
        remove_draft(&mut removed, "r:1");
        let still_removed = sync_overwrite_drafts(&removed, &bases, &bases);
        assert!(draft_for(&still_removed, "r:1").is_none());
        assert!(draft_for(&still_removed, "u:9").is_some());
    }

    #[test]
    fn permission_groups_filter_by_label_or_description() {
        let groups = channel_permission_groups("text");
        assert!(!groups.is_empty());
        assert!(filter_permission_groups(&groups, "").len() == groups.len());
        assert!(filter_permission_groups(&groups, "zzzz-not-a-permission").is_empty());
    }
}
