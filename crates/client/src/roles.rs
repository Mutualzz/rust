use std::sync::LazyLock;

use mutualzz_protocol::{DisplayNameStyle, Role, Space};
use regex::Regex;

use crate::markdown::{MarkdownRole, emoji_for_unicode, markdown_plain_text};

static ROLE_NAME_STYLE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[(?:color|effect|anim)=[^\]]*\]|\[/(?:color|effect|anim)\]")
        .expect("role name style tag pattern")
});

pub fn strip_role_name_style_tags(name: &str) -> String {
    ROLE_NAME_STYLE_TAG.replace_all(name, "").into_owned()
}

pub fn role_name_plain(name: &str) -> String {
    markdown_plain_text(&strip_role_name_style_tags(name), MarkdownRole::Label)
}

pub fn role_name_style(role: &Role) -> DisplayNameStyle {
    let style = role.style.as_ref();
    DisplayNameStyle {
        color: style
            .and_then(|style| style.gradient.clone())
            .or_else(|| role.color.clone()),
        font: None,
        effect: style.and_then(|style| style.effect.clone()),
        effect_color: style.and_then(|style| style.effect_color.clone()),
    }
}

pub fn role_overrides_member_style(role: &Role) -> bool {
    role.style
        .as_ref()
        .and_then(|style| style.r#override)
        .unwrap_or(false)
}

pub fn role_has_icon(role: &Role) -> bool {
    role.icon.is_some() || role.unicode_emoji.is_some()
}

pub fn role_unicode_icon_url(role: &Role) -> Option<String> {
    let emoji = emoji_for_unicode(role.unicode_emoji.as_deref()?)?;
    Some(format!(
        "{}/{}.svg",
        crate::markdown::TWEMOJI_URL,
        emoji.hexcode.to_lowercase()
    ))
}

pub fn with_role_name_style(
    role_style: Option<DisplayNameStyle>,
    user_style: Option<DisplayNameStyle>,
    override_member_style: bool,
) -> Option<DisplayNameStyle> {
    let Some(role_style) = role_style else {
        return user_style;
    };
    let Some(user_style) = user_style else {
        return Some(role_style);
    };
    if override_member_style {
        return Some(DisplayNameStyle {
            font: user_style.font.or(role_style.font),
            ..role_style
        });
    }
    let effect_color = if user_style.effect.is_some() {
        user_style.effect_color
    } else {
        role_style.effect_color
    };
    Some(DisplayNameStyle {
        color: user_style.color.or(role_style.color),
        font: user_style.font.or(role_style.font),
        effect: user_style.effect.or(role_style.effect),
        effect_color,
    })
}

pub fn highest_role<'space>(
    space: &'space Space,
    member_role_ids: impl IntoIterator<Item = &'space str>,
) -> Option<&'space Role> {
    pick_highest_role(space, member_role_ids, |_role| true)
}

pub fn icon_role<'space>(
    space: &'space Space,
    member_role_ids: impl IntoIterator<Item = &'space str>,
) -> Option<&'space Role> {
    pick_highest_role(space, member_role_ids, role_has_icon)
}

fn pick_highest_role<'space>(
    space: &'space Space,
    member_role_ids: impl IntoIterator<Item = &'space str>,
    matches: impl Fn(&Role) -> bool,
) -> Option<&'space Role> {
    let roles = space.roles.as_deref().unwrap_or_default();
    let mut highest: Option<&Role> = None;
    for role_id in member_role_ids {
        if role_id == space.id {
            continue;
        }
        let Some(role) = roles
            .iter()
            .find(|role| role.id == role_id && matches(role))
        else {
            continue;
        };
        highest = match highest {
            None => Some(role),
            Some(current) if role.position > current.position => Some(role),
            Some(current)
                if role.position == current.position
                    && snowflake(&role.id) > snowflake(&current.id) =>
            {
                Some(role)
            }
            keep => keep,
        };
    }
    highest
}

pub fn message_author_color(
    show_role_colors: bool,
    role_color: Option<&str>,
    accent_color: Option<&str>,
) -> Option<String> {
    if !show_role_colors {
        return None;
    }
    role_color.or(accent_color).map(str::to_owned)
}

pub fn roles_by_hierarchy(space: &Space) -> Vec<&Role> {
    let mut roles: Vec<&Role> = space
        .roles
        .iter()
        .flatten()
        .filter(|role| role.id != space.id)
        .collect();
    roles.sort_by(|left, right| {
        right
            .position
            .cmp(&left.position)
            .then_with(|| snowflake(&right.id).cmp(&snowflake(&left.id)))
    });
    roles
}

pub fn compare_role_hierarchy<'space>(
    space: &'space Space,
    actor_role_ids: impl IntoIterator<Item = &'space str>,
    target_role_ids: impl IntoIterator<Item = &'space str>,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (
        highest_role(space, actor_role_ids),
        highest_role(space, target_role_ids),
    ) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (Some(actor), Some(target)) => actor
            .position
            .cmp(&target.position)
            .then_with(|| snowflake(&actor.id).cmp(&snowflake(&target.id))),
    }
}

pub struct ManageCheck<'space> {
    pub space: &'space Space,
    pub actor_id: &'space str,
    pub actor_role_ids: &'space [String],
    pub actor_permissions: u64,
    pub target_id: &'space str,
    pub target_role_ids: &'space [String],
}

pub fn can_manage_member(check: &ManageCheck, permission: u64) -> bool {
    if check.actor_permissions & permission != permission {
        return false;
    }
    if check.space.owner_id.as_deref() == Some(check.actor_id) {
        return true;
    }
    if check.space.owner_id.as_deref() == Some(check.target_id) {
        return false;
    }
    compare_role_hierarchy(
        check.space,
        check.actor_role_ids.iter().map(String::as_str),
        check.target_role_ids.iter().map(String::as_str),
    ) == std::cmp::Ordering::Greater
}

pub struct MinecraftPlayerCheck<'space> {
    pub space: &'space Space,
    pub actor_id: &'space str,
    pub actor_role_ids: &'space [String],
    pub actor_permissions: u64,
    pub linked_user_id: Option<&'space str>,
    pub linked_role_ids: Option<&'space [String]>,
}

pub fn can_act_on_minecraft_player(check: &MinecraftPlayerCheck, permission: u64) -> bool {
    if !crate::permissions::has_minecraft_permission(check.actor_permissions, permission) {
        return false;
    }
    let Some(linked_user_id) = check.linked_user_id else {
        return true;
    };
    let owner_id = check.space.owner_id.as_deref();
    if linked_user_id == check.actor_id || owner_id == Some(check.actor_id) {
        return true;
    }
    if owner_id == Some(linked_user_id) {
        return false;
    }
    if crate::permissions::has_permission(
        check.actor_permissions,
        crate::permissions::PERMISSION_ADMINISTRATOR,
    ) {
        return true;
    }
    let Some(linked_role_ids) = check.linked_role_ids else {
        return true;
    };
    let top_position = |role_ids: &[String]| {
        highest_role(check.space, role_ids.iter().map(String::as_str)).map(|role| role.position)
    };
    top_position(check.actor_role_ids) > top_position(linked_role_ids)
}

pub fn can_time_out_member(check: &ManageCheck) -> bool {
    if check.target_id == check.actor_id {
        return false;
    }
    if check.space.owner_id.as_deref() == Some(check.target_id) {
        return false;
    }
    let target_permissions = crate::permissions::member_base_permissions(
        check.space,
        check.target_id,
        check.target_role_ids,
    );
    if crate::permissions::has_permission(
        target_permissions,
        crate::permissions::PERMISSION_ADMINISTRATOR,
    ) {
        return false;
    }
    if !crate::permissions::has_permission(
        check.actor_permissions,
        crate::permissions::PERMISSION_MODERATE_MEMBERS,
    ) {
        return false;
    }
    if check.space.owner_id.as_deref() == Some(check.actor_id)
        || crate::permissions::has_permission(
            check.actor_permissions,
            crate::permissions::PERMISSION_ADMINISTRATOR,
        )
    {
        return true;
    }
    compare_role_hierarchy(
        check.space,
        check.actor_role_ids.iter().map(String::as_str),
        check.target_role_ids.iter().map(String::as_str),
    ) == std::cmp::Ordering::Greater
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleHierarchy {
    pub actor_is_owner: bool,
    pub actor_is_admin: bool,
    pub actor_top_position: i64,
}

impl RoleHierarchy {
    pub fn new(space: &Space, actor_id: &str, actor_role_ids: &[String], is_admin: bool) -> Self {
        Self {
            actor_is_owner: space.owner_id.as_deref() == Some(actor_id),
            actor_is_admin: is_admin,
            actor_top_position: highest_role(space, actor_role_ids.iter().map(String::as_str))
                .map_or(-1, |role| role.position),
        }
    }

    pub fn can_assign(&self, role: &Role) -> bool {
        self.actor_is_owner || self.actor_is_admin || role.position < self.actor_top_position
    }
}

impl RoleHierarchy {
    pub fn can_reorder(&self, can_manage_roles: bool) -> bool {
        can_manage_roles
            && (self.actor_is_owner || self.actor_is_admin || self.actor_top_position > 0)
    }

    pub fn split<'space>(
        &self,
        roles: Vec<&'space Role>,
    ) -> (Vec<&'space Role>, Vec<&'space Role>) {
        if self.actor_is_owner || self.actor_is_admin {
            return (Vec::new(), roles);
        }
        roles
            .into_iter()
            .partition(|role| role.position >= self.actor_top_position)
    }
}

pub fn position_ceiling(fixed_roles: &[&Role], reorderable_count: usize) -> i64 {
    fixed_roles
        .iter()
        .map(|role| role.position)
        .min()
        .map_or(reorderable_count as i64, |lowest| lowest - 1)
}

pub fn filter_roles<'space>(roles: &[&'space Role], search: &str) -> Vec<&'space Role> {
    let query = search.trim().to_lowercase();
    if query.is_empty() {
        return roles.to_vec();
    }
    roles
        .iter()
        .copied()
        .filter(|role| {
            role_name_plain(&role.name).to_lowercase().contains(&query)
                || role.id.to_lowercase().contains(&query)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoleReorder {
    Unchanged,
    AboveActor,
    Positions(Vec<(String, i64)>),
}

pub fn reorder_roles_from_drag(
    reorderable: &[&Role],
    active_id: &str,
    over_id: &str,
    hierarchy: &RoleHierarchy,
    ceiling: i64,
) -> RoleReorder {
    let Some(old_index) = reorderable.iter().position(|role| role.id == active_id) else {
        return RoleReorder::Unchanged;
    };
    let Some(new_index) = reorderable.iter().position(|role| role.id == over_id) else {
        return RoleReorder::Unchanged;
    };
    let mut order: Vec<&Role> = reorderable.to_vec();
    let moved = order.remove(old_index);
    order.insert(new_index, moved);
    let moved_position = ceiling - new_index as i64;
    if !hierarchy.actor_is_owner
        && !hierarchy.actor_is_admin
        && moved_position >= hierarchy.actor_top_position
    {
        return RoleReorder::AboveActor;
    }
    let updates: Vec<(String, i64)> = order
        .iter()
        .enumerate()
        .filter_map(|(index, role)| {
            let position = ceiling - index as i64;
            (role.position != position).then(|| (role.id.clone(), position))
        })
        .collect();
    if updates.is_empty() {
        RoleReorder::Unchanged
    } else {
        RoleReorder::Positions(updates)
    }
}

pub const DEFAULT_ROLE_COLOR: &str = "#ffffff";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleDraft {
    pub name: String,
    pub color: String,
    pub position: i64,
    pub allow: u64,
    pub hoist: bool,
    pub mentionable: bool,
    pub gradient: Option<String>,
    pub effect: Option<String>,
    pub effect_color: Option<String>,
    pub override_member_style: bool,
}

impl RoleDraft {
    pub fn from_role(role: &Role) -> Self {
        Self {
            name: role.name.clone(),
            color: role
                .color
                .clone()
                .unwrap_or_else(|| DEFAULT_ROLE_COLOR.to_owned()),
            position: role.position,
            allow: role.allow,
            hoist: role.hoist,
            mentionable: role.mentionable,
            gradient: role.style.as_ref().and_then(|style| style.gradient.clone()),
            effect: role.style.as_ref().and_then(|style| style.effect.clone()),
            effect_color: role
                .style
                .as_ref()
                .and_then(|style| style.effect_color.clone()),
            override_member_style: role_overrides_member_style(role),
        }
    }

    pub fn name_style(&self) -> DisplayNameStyle {
        DisplayNameStyle {
            color: Some(self.gradient.clone().unwrap_or_else(|| self.color.clone())),
            font: None,
            effect: self.effect.clone(),
            effect_color: self.effect_color.clone(),
        }
    }

    fn style_changed(&self, base: &RoleDraft) -> bool {
        self.gradient != base.gradient
            || self.effect != base.effect
            || self.effect_color != base.effect_color
            || self.override_member_style != base.override_member_style
    }

    fn style_value(&self) -> serde_json::Value {
        let has_style = self.gradient.is_some()
            || self.effect.is_some()
            || self.effect_color.is_some()
            || self.override_member_style;
        if !has_style {
            return serde_json::Value::Null;
        }
        serde_json::json!({
            "gradient": self.gradient,
            "effect": self.effect,
            "effectColor": self.effect_color,
            "override": self.override_member_style,
        })
    }

    pub fn patch_against(&self, base: &RoleDraft) -> serde_json::Map<String, serde_json::Value> {
        let mut patch = serde_json::Map::new();
        if self.name != base.name {
            patch.insert("name".to_owned(), self.name.clone().into());
        }
        if self.color != base.color {
            patch.insert("color".to_owned(), self.color.clone().into());
        }
        if self.position != base.position {
            patch.insert("position".to_owned(), self.position.into());
        }
        if self.allow != base.allow {
            patch.insert("allow".to_owned(), self.allow.to_string().into());
        }
        if self.hoist != base.hoist {
            patch.insert("hoist".to_owned(), self.hoist.into());
        }
        if self.mentionable != base.mentionable {
            patch.insert("mentionable".to_owned(), self.mentionable.into());
        }
        if self.style_changed(base) {
            patch.insert("style".to_owned(), self.style_value());
        }
        patch
    }
}

fn snowflake(id: &str) -> u128 {
    id.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hierarchy(owner: bool, top: i64) -> RoleHierarchy {
        RoleHierarchy {
            actor_is_owner: owner,
            actor_is_admin: false,
            actor_top_position: top,
        }
    }

    #[test]
    fn non_owners_only_reorder_roles_below_their_top_role() {
        let roles = [role("5", 5), role("4", 4), role("2", 2), role("1", 1)];
        let refs: Vec<&Role> = roles.iter().collect();
        let actor = hierarchy(false, 4);
        let (fixed, reorderable) = actor.split(refs.clone());
        assert_eq!(fixed.len(), 2);
        assert_eq!(reorderable.len(), 2);
        assert_eq!(position_ceiling(&fixed, reorderable.len()), 3);
        assert!(actor.can_reorder(true));
        assert!(!hierarchy(false, 0).can_reorder(true));
        assert!(!actor.can_reorder(false));
        let owner = hierarchy(true, -1);
        let (owner_fixed, owner_reorderable) = owner.split(refs);
        assert!(owner_fixed.is_empty());
        assert_eq!(position_ceiling(&owner_fixed, owner_reorderable.len()), 4);
    }

    #[test]
    fn dragging_reassigns_positions_from_the_ceiling() {
        let roles = [role("a", 3), role("b", 2), role("c", 1)];
        let refs: Vec<&Role> = roles.iter().collect();
        let owner = hierarchy(true, -1);
        assert_eq!(
            reorder_roles_from_drag(&refs, "c", "a", &owner, 3),
            RoleReorder::Positions(vec![
                ("c".to_owned(), 3),
                ("a".to_owned(), 2),
                ("b".to_owned(), 1),
            ])
        );
        assert_eq!(
            reorder_roles_from_drag(&refs, "a", "a", &owner, 3),
            RoleReorder::Unchanged
        );
        assert_eq!(
            reorder_roles_from_drag(&refs, "c", "a", &hierarchy(false, 3), 3),
            RoleReorder::AboveActor
        );
    }

    #[test]
    fn role_drafts_patch_only_changed_fields_with_allow_as_a_string() {
        let mut base_role = role("9", 2);
        base_role.color = None;
        base_role.allow = 8;
        let base = RoleDraft::from_role(&base_role);
        assert_eq!(base.color, DEFAULT_ROLE_COLOR);
        let mut draft = base.clone();
        assert!(draft.patch_against(&base).is_empty());
        draft.allow = 12;
        draft.mentionable = true;
        let patch = draft.patch_against(&base);
        assert_eq!(patch.len(), 2);
        assert_eq!(patch["allow"], serde_json::json!("12"));
        assert_eq!(patch["mentionable"], serde_json::json!(true));
    }

    #[test]
    fn role_search_matches_name_or_id_ignoring_case() {
        let mut admin = role("77", 1);
        admin.name = "Admin".to_owned();
        let roles = [admin];
        let refs: Vec<&Role> = roles.iter().collect();
        assert_eq!(filter_roles(&refs, " adm ").len(), 1);
        assert_eq!(filter_roles(&refs, "77").len(), 1);
        assert!(filter_roles(&refs, "mod").is_empty());
    }

    fn role(id: &str, position: i64) -> Role {
        Role {
            id: id.to_owned(),
            name: format!("role {id}"),
            space_id: Some("1".to_owned()),
            color: Some(format!("#{id:0>6}")),
            position,
            allow: 0,
            deny: 0,
            mentionable: false,
            hoist: false,
            ..Role::default()
        }
    }

    #[test]
    fn highest_role_skips_everyone_and_breaks_ties_by_id() {
        let space = Space {
            id: "1".to_owned(),
            name: "space".to_owned(),
            description: None,
            theme_id: None,
            theme: None,
            icon: None,
            owner_id: None,
            channels: None,
            members: None,
            expressions: None,
            flags: None,
            vanity_code: None,
            vanity_channel_id: None,
            system_channel_id: None,
            system_channel_flags: None,
            nsfw: None,
            roles: Some(vec![
                role("1", 99),
                role("10", 2),
                role("20", 5),
                role("30", 5),
            ]),
            ..Default::default()
        };
        let highest = highest_role(&space, ["1", "10", "20", "30"]).unwrap();
        assert_eq!(highest.id, "30");
        assert!(highest_role(&space, ["1"]).is_none());
    }

    fn space(owner_id: &str) -> Space {
        Space {
            id: "1".to_owned(),
            name: "space".to_owned(),
            description: None,
            theme_id: None,
            theme: None,
            icon: None,
            owner_id: Some(owner_id.to_owned()),
            channels: None,
            members: None,
            expressions: None,
            flags: None,
            vanity_code: None,
            vanity_channel_id: None,
            system_channel_id: None,
            system_channel_flags: None,
            nsfw: None,
            roles: Some(vec![
                role("1", 0),
                role("10", 1),
                role("20", 5),
                role("30", 5),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn hierarchy_matches_the_space_settings_rules() {
        let space = space("99");
        let order: Vec<&str> = roles_by_hierarchy(&space)
            .iter()
            .map(|role| role.id.as_str())
            .collect();
        assert_eq!(order, ["30", "20", "10"]);
        let moderator = vec!["20".to_owned()];
        let member = vec!["10".to_owned()];
        let manage =
            |actor: &str, actor_roles: &[String], target: &str, target_roles: &[String]| {
                can_manage_member(
                    &ManageCheck {
                        space: &space,
                        actor_id: actor,
                        actor_role_ids: actor_roles,
                        actor_permissions: 1 << 28,
                        target_id: target,
                        target_role_ids: target_roles,
                    },
                    1 << 28,
                )
            };
        assert!(manage("5", &moderator, "6", &member));
        assert!(!manage("6", &member, "5", &moderator));
        assert!(!manage("5", &moderator, "99", &[]));
        assert!(manage("99", &[], "5", &moderator));
        let hierarchy = RoleHierarchy::new(&space, "5", &moderator, false);
        assert!(hierarchy.can_assign(&role("10", 1)));
        assert!(!hierarchy.can_assign(&role("30", 5)));
        assert!(RoleHierarchy::new(&space, "99", &[], false).can_assign(&role("30", 5)));
    }

    #[test]
    fn author_color_prefers_role_then_accent_only_when_enabled() {
        assert_eq!(
            message_author_color(false, Some("#f00"), Some("#0f0")),
            None
        );
        assert_eq!(
            message_author_color(true, Some("#f00"), Some("#0f0")).as_deref(),
            Some("#f00")
        );
        assert_eq!(
            message_author_color(true, None, Some("#0f0")).as_deref(),
            Some("#0f0")
        );
    }

    #[test]
    fn minecraft_players_follow_the_role_hierarchy() {
        use crate::permissions::{
            ALL_BITS, PERMISSION_BAN_MINECRAFT_PLAYERS, PERMISSION_KICK_MINECRAFT_PLAYERS,
            PERMISSION_MANAGE_SPACE,
        };
        let space: Space = serde_json::from_value(serde_json::json!({
            "id": "1",
            "name": "Space",
            "ownerId": "owner",
            "roles": [
                { "id": "1", "name": "everyone", "position": 0 },
                { "id": "10", "name": "low", "position": 1 },
                { "id": "20", "name": "high", "position": 2 }
            ]
        }))
        .unwrap();
        let low = ["10".to_owned()];
        let high = ["20".to_owned()];
        let allowed = |actor_id: &str,
                       actor_role_ids: &[String],
                       actor_permissions: u64,
                       linked_user_id: Option<&str>,
                       linked_role_ids: Option<&[String]>| {
            can_act_on_minecraft_player(
                &MinecraftPlayerCheck {
                    space: &space,
                    actor_id,
                    actor_role_ids,
                    actor_permissions,
                    linked_user_id,
                    linked_role_ids,
                },
                PERMISSION_BAN_MINECRAFT_PLAYERS,
            )
        };
        let ban = PERMISSION_BAN_MINECRAFT_PLAYERS;
        assert!(!allowed("mod", &high, 0, None, None));
        assert!(!allowed(
            "mod",
            &high,
            PERMISSION_KICK_MINECRAFT_PLAYERS,
            None,
            None
        ));
        assert!(allowed("mod", &low, PERMISSION_MANAGE_SPACE, None, None));
        assert!(allowed("mod", &low, ban, Some("stranger"), None));
        assert!(allowed("mod", &low, ban, Some("mod"), Some(&low)));
        assert!(allowed("mod", &high, ban, Some("other"), Some(&low)));
        assert!(allowed("mod", &low, ban, Some("other"), Some(&[])));
        assert!(!allowed("mod", &low, ban, Some("other"), Some(&low)));
        assert!(!allowed("mod", &low, ban, Some("other"), Some(&high)));
        assert!(allowed("mod", &low, ALL_BITS, Some("other"), Some(&high)));
        assert!(!allowed("mod", &high, ALL_BITS, Some("owner"), Some(&[])));
        assert!(allowed("owner", &[], ALL_BITS, Some("other"), Some(&high)));
    }
}
