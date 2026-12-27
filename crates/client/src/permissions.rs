use chrono::{DateTime, Utc};
use mutualzz_protocol::{Role, Space};

pub const ALL_BITS: u64 = u64::MAX;
pub const PERMISSION_ADMINISTRATOR: u64 = 1;
pub const PERMISSION_MANAGE_SPACE: u64 = 1 << 1;
pub const PERMISSION_MANAGE_EXPRESSIONS: u64 = 1 << 5;
pub const PERMISSION_CREATE_EXPRESSIONS: u64 = 1 << 6;
pub const PERMISSION_MANAGE_NICKNAMES: u64 = 1 << 15;
pub const PERMISSION_CREATE_INVITES: u64 = 1 << 16;
pub const PERMISSION_MANAGE_CHANNELS: u64 = 1 << 2;
pub const PERMISSION_VIEW_CHANNEL: u64 = 1 << 17;
pub const PERMISSION_MANAGE_ROLES: u64 = 1 << 3;
pub const PERMISSION_VIEW_AUDIT_LOG: u64 = 1 << 7;
pub const PERMISSION_VIEW_SPACE_INSIGHTS: u64 = 1 << 8;
pub const PERMISSION_KICK_MEMBERS: u64 = 1 << 9;
pub const PERMISSION_BAN_MEMBERS: u64 = 1 << 10;
pub const PERMISSION_MODERATE_MEMBERS: u64 = 1 << 11;
pub const PERMISSION_MUTE_MEMBERS: u64 = 1 << 12;
pub const PERMISSION_DEAFEN_MEMBERS: u64 = 1 << 13;
pub const PERMISSION_MOVE_MEMBERS: u64 = 1 << 14;
pub const PERMISSION_SEND_MESSAGES: u64 = 1 << 18;
pub const PERMISSION_READ_MESSAGE_HISTORY: u64 = 1 << 19;
pub const PERMISSION_MANAGE_MESSAGES: u64 = 1 << 20;
pub const PERMISSION_BYPASS_SLOWMODE: u64 = 1 << 27;
pub const PERMISSION_MANAGE_THREADS: u64 = 1 << 30;
pub const PERMISSION_CREATE_PUBLIC_THREADS: u64 = 1 << 31;
pub const PERMISSION_CREATE_PRIVATE_THREADS: u64 = 1 << 32;
pub const PERMISSION_SEND_MESSAGES_IN_THREADS: u64 = 1 << 33;
pub const PERMISSION_PIN_MESSAGES: u64 = 1 << 21;
pub const PERMISSION_ADD_REACTIONS: u64 = 1 << 29;
pub const PERMISSION_ATTACH_FILES: u64 = 1 << 23;
pub const PERMISSION_MENTION_EVERYONE: u64 = 1 << 28;
pub const PERMISSION_USE_EXTERNAL_EMOJIS: u64 = 1 << 34;
pub const PERMISSION_USE_EXTERNAL_STICKERS: u64 = 1 << 35;
pub const PERMISSION_USE_EXTERNAL_SOUNDS: u64 = 1 << 36;
pub const PERMISSION_USE_SOUNDBOARD: u64 = 1 << 44;
pub const PERMISSION_CHANGE_NICKNAME: u64 = 1 << 46;
pub const PERMISSION_CONNECT: u64 = 1 << 38;
pub const PERMISSION_USE_VAD: u64 = 1 << 41;
pub const PERMISSION_MANAGE_MINECRAFT_BRIDGE: u64 = 1 << 50;
pub const PERMISSION_KICK_MINECRAFT_PLAYERS: u64 = 1 << 51;
pub const PERMISSION_BAN_MINECRAFT_PLAYERS: u64 = 1 << 52;
pub const PERMISSION_MANAGE_MINECRAFT_INVENTORIES: u64 = 1 << 53;

pub fn resolve_base_bits(space_id: &str, roles: &[Role], member_role_ids: &[String]) -> u64 {
    let role = |id: &str| roles.iter().find(|role| role.id == id);
    let everyone = role(space_id);
    let mut bits = everyone.map_or(0, |everyone| everyone.allow);
    for role_id in member_role_ids {
        if let Some(role) = role(role_id) {
            bits |= role.allow;
        }
    }
    if let Some(everyone) = everyone {
        bits &= !everyone.deny;
    }
    for role_id in member_role_ids {
        if let Some(role) = role(role_id) {
            bits &= !role.deny;
        }
    }
    bits
}

pub fn member_base_permissions(space: &Space, user_id: &str, member_role_ids: &[String]) -> u64 {
    if space.owner_id.as_deref() == Some(user_id) {
        return ALL_BITS;
    }
    let roles = space.roles.as_deref().unwrap_or_default();
    if roles.is_empty() {
        return 0;
    }
    let bits = resolve_base_bits(&space.id, roles, member_role_ids);
    if bits & PERMISSION_ADMINISTRATOR == PERMISSION_ADMINISTRATOR {
        ALL_BITS
    } else {
        bits
    }
}

pub const TIMEOUT_KEPT_BITS: u64 = PERMISSION_VIEW_CHANNEL | PERMISSION_READ_MESSAGE_HISTORY;
pub const MAX_TIMEOUT_SECONDS: i64 = 28 * 24 * 60 * 60;

pub fn timeout_ends_at(timeout_until: Option<&str>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(timeout_until?)
        .ok()
        .map(|ends_at| ends_at.with_timezone(&Utc))
}

pub fn is_timed_out_at(timeout_until: Option<&str>, now: DateTime<Utc>) -> bool {
    timeout_ends_at(timeout_until).is_some_and(|ends_at| ends_at > now)
}

pub fn is_timed_out(timeout_until: Option<&str>) -> bool {
    is_timed_out_at(timeout_until, Utc::now())
}

pub fn apply_timeout_bits_at(bits: u64, timeout_until: Option<&str>, now: DateTime<Utc>) -> u64 {
    if !is_timed_out_at(timeout_until, now) || has_permission(bits, PERMISSION_ADMINISTRATOR) {
        return bits;
    }
    bits & TIMEOUT_KEPT_BITS
}

pub fn apply_timeout_bits(bits: u64, timeout_until: Option<&str>) -> u64 {
    apply_timeout_bits_at(bits, timeout_until, Utc::now())
}

pub const VERIFICATION_LEVEL_NONE: u8 = 0;
pub const VERIFICATION_LEVEL_VERIFIED_EMAIL: u8 = 1;
pub const VERIFICATION_LEVEL_ACCOUNT_AGE: u8 = 2;
pub const VERIFICATION_LEVEL_MEMBER_AGE: u8 = 3;
pub const VERIFICATION_ACCOUNT_AGE_MINUTES: i64 = 5;
pub const VERIFICATION_MEMBER_AGE_MINUTES: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationBlockReason {
    Rules,
    Email,
    AccountAge,
    MemberAge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerificationBlock {
    pub reason: VerificationBlockReason,
    pub ends_at: Option<DateTime<Utc>>,
}

pub fn is_rules_screening_exempt(bits: u64) -> bool {
    has_permission(bits, PERMISSION_ADMINISTRATOR) || has_permission(bits, PERMISSION_MANAGE_SPACE)
}

pub fn has_pending_rules(member_flags: u64) -> bool {
    member_flags & mutualzz_protocol::MEMBER_FLAG_PENDING_RULES
        == mutualzz_protocol::MEMBER_FLAG_PENDING_RULES
}

pub fn rules_screening_block(
    screening_enabled: bool,
    member_flags: u64,
    bits: u64,
) -> Option<VerificationBlock> {
    if !screening_enabled || !has_pending_rules(member_flags) || is_rules_screening_exempt(bits) {
        return None;
    }
    Some(VerificationBlock {
        reason: VerificationBlockReason::Rules,
        ends_at: None,
    })
}

pub fn member_has_pending_rules(
    space: &Space,
    user_id: &str,
    member_role_ids: &[String],
    member_flags: u64,
) -> bool {
    if space.owner_id.as_deref() == Some(user_id) {
        return false;
    }
    rules_screening_block(
        space.rules_screening_enabled.unwrap_or(false),
        member_flags,
        member_base_permissions(space, user_id, member_role_ids),
    )
    .is_some()
}

pub fn can_see_pending_rules(viewer_bits: u64) -> bool {
    has_any_permission(
        viewer_bits,
        &[PERMISSION_MANAGE_SPACE, PERMISSION_KICK_MEMBERS],
    )
}

pub fn is_verification_exempt(bits: u64, extra_role_count: usize) -> bool {
    extra_role_count > 0
        || has_permission(bits, PERMISSION_ADMINISTRATOR)
        || has_permission(bits, PERMISSION_MANAGE_SPACE)
}

pub fn verification_block_at(
    level: u8,
    email_verified: bool,
    account_created_at: Option<&str>,
    joined_at: Option<&str>,
    now: DateTime<Utc>,
) -> Option<VerificationBlock> {
    if level >= VERIFICATION_LEVEL_VERIFIED_EMAIL && !email_verified {
        return Some(VerificationBlock {
            reason: VerificationBlockReason::Email,
            ends_at: None,
        });
    }
    let wait_block = |reason, since: Option<&str>, minutes| {
        let ends_at = timeout_ends_at(since)? + chrono::Duration::minutes(minutes);
        (ends_at > now).then_some(VerificationBlock {
            reason,
            ends_at: Some(ends_at),
        })
    };
    if level >= VERIFICATION_LEVEL_ACCOUNT_AGE
        && let Some(block) = wait_block(
            VerificationBlockReason::AccountAge,
            account_created_at,
            VERIFICATION_ACCOUNT_AGE_MINUTES,
        )
    {
        return Some(block);
    }
    if level >= VERIFICATION_LEVEL_MEMBER_AGE {
        return wait_block(
            VerificationBlockReason::MemberAge,
            joined_at,
            VERIFICATION_MEMBER_AGE_MINUTES,
        );
    }
    None
}

pub fn apply_verification_bits(bits: u64, block: Option<&VerificationBlock>) -> u64 {
    if block.is_none() || has_permission(bits, PERMISSION_ADMINISTRATOR) {
        return bits;
    }
    bits & TIMEOUT_KEPT_BITS
}

pub fn has_permission(bits: u64, flag: u64) -> bool {
    bits & flag == flag
}

pub fn has_any_permission(bits: u64, flags: &[u64]) -> bool {
    flags.iter().any(|flag| has_permission(bits, *flag))
}

pub fn has_minecraft_permission(bits: u64, permission: u64) -> bool {
    has_any_permission(bits, &[PERMISSION_MANAGE_SPACE, permission])
}

pub struct OverwriteTarget<'a> {
    pub everyone_role_id: &'a str,
    pub member_role_ids: &'a [String],
    pub user_id: &'a str,
}

pub fn apply_overwrite_layer(
    base_bits: u64,
    overwrites: &[mutualzz_protocol::PermissionOverwrite],
    target: &OverwriteTarget,
) -> u64 {
    if overwrites.is_empty() {
        return base_bits;
    }
    let mut bits = base_bits;
    let mut apply = |allow: u64, deny: u64| {
        bits &= !deny;
        bits |= allow;
    };
    if let Some(everyone) = overwrites
        .iter()
        .find(|overwrite| overwrite.role_id.as_deref() == Some(target.everyone_role_id))
    {
        apply(everyone.allow, everyone.deny);
    }
    let (role_allow, role_deny) = overwrites
        .iter()
        .filter(|overwrite| {
            overwrite
                .role_id
                .as_ref()
                .is_some_and(|role_id| target.member_role_ids.contains(role_id))
        })
        .fold((0, 0), |(allow, deny), overwrite| {
            (allow | overwrite.allow, deny | overwrite.deny)
        });
    apply(role_allow, role_deny);
    if let Some(member) = overwrites
        .iter()
        .find(|overwrite| overwrite.user_id.as_deref() == Some(target.user_id))
    {
        apply(member.allow, member.deny);
    }
    bits
}

pub fn resolve_effective_channel_bits(
    base_bits: u64,
    target: &OverwriteTarget,
    parent_overwrites: &[mutualzz_protocol::PermissionOverwrite],
    channel_overwrites: &[mutualzz_protocol::PermissionOverwrite],
) -> u64 {
    let bits = apply_overwrite_layer(base_bits, parent_overwrites, target);
    apply_overwrite_layer(bits, channel_overwrites, target)
}

pub fn thread_permission_bits(parent_bits: u64, is_private: bool, is_member: bool) -> u64 {
    let mut thread_bits = if has_permission(parent_bits, PERMISSION_SEND_MESSAGES_IN_THREADS) {
        parent_bits | PERMISSION_SEND_MESSAGES
    } else {
        parent_bits & !PERMISSION_SEND_MESSAGES
    };
    if is_private && !is_member && !has_permission(thread_bits, PERMISSION_MANAGE_THREADS) {
        thread_bits &=
            !(PERMISSION_VIEW_CHANNEL | PERMISSION_SEND_MESSAGES | PERMISSION_READ_MESSAGE_HISTORY);
    }
    thread_bits
}

#[cfg(test)]
mod tests {

    #[test]
    fn thread_permissions_follow_the_parent() {
        let parent =
            PERMISSION_VIEW_CHANNEL | PERMISSION_READ_MESSAGE_HISTORY | PERMISSION_SEND_MESSAGES;
        let without_thread_send = thread_permission_bits(parent, false, true);
        assert!(!has_permission(
            without_thread_send,
            PERMISSION_SEND_MESSAGES
        ));
        let with_thread_send = thread_permission_bits(
            parent & !PERMISSION_SEND_MESSAGES | PERMISSION_SEND_MESSAGES_IN_THREADS,
            false,
            false,
        );
        assert!(has_permission(with_thread_send, PERMISSION_SEND_MESSAGES));
        let private_outsider =
            thread_permission_bits(parent | PERMISSION_SEND_MESSAGES_IN_THREADS, true, false);
        assert!(!has_permission(private_outsider, PERMISSION_VIEW_CHANNEL));
        let private_moderator = thread_permission_bits(
            parent | PERMISSION_SEND_MESSAGES_IN_THREADS | PERMISSION_MANAGE_THREADS,
            true,
            false,
        );
        assert!(has_permission(private_moderator, PERMISSION_VIEW_CHANNEL));
    }
    use super::*;

    #[test]
    fn pending_rules_block_members_until_they_accept() {
        let pending = mutualzz_protocol::MEMBER_FLAG_PENDING_RULES;
        let block = rules_screening_block(true, pending, PERMISSION_SEND_MESSAGES)
            .expect("pending member is blocked");
        assert_eq!(block.reason, VerificationBlockReason::Rules);
        assert!(block.ends_at.is_none());
        assert!(rules_screening_block(false, pending, PERMISSION_SEND_MESSAGES).is_none());
        assert!(rules_screening_block(true, 0, PERMISSION_SEND_MESSAGES).is_none());
        assert!(rules_screening_block(true, pending, PERMISSION_MANAGE_SPACE).is_none());
        assert!(rules_screening_block(true, pending, PERMISSION_ADMINISTRATOR).is_none());
    }

    fn role(id: &str, allow: u64, deny: u64) -> Role {
        Role {
            id: id.to_owned(),
            name: String::new(),
            space_id: Some("1".to_owned()),
            color: None,
            position: 0,
            allow,
            deny,
            mentionable: false,
            hoist: false,
            ..Role::default()
        }
    }

    fn space(owner: &str, roles: Vec<Role>) -> Space {
        Space {
            id: "1".to_owned(),
            name: "Space".to_owned(),
            description: None,
            theme_id: None,
            theme: None,
            icon: None,
            owner_id: Some(owner.to_owned()),
            channels: None,
            roles: Some(roles),
            members: None,
            expressions: None,
            flags: None,
            vanity_code: None,
            vanity_channel_id: None,
            system_channel_id: None,
            system_channel_flags: None,
            nsfw: None,
            ..Default::default()
        }
    }

    #[test]
    fn pending_rules_badge_skips_owner_exempt_members_and_disabled_screening() {
        let pending = mutualzz_protocol::MEMBER_FLAG_PENDING_RULES;
        let roles = vec![role("1", 0, 0), role("2", PERMISSION_MANAGE_SPACE, 0)];
        let mut screened = space("9", roles);
        screened.rules_screening_enabled = Some(true);
        assert!(member_has_pending_rules(&screened, "5", &[], pending));
        assert!(!member_has_pending_rules(&screened, "5", &[], 0));
        assert!(!member_has_pending_rules(&screened, "9", &[], pending));
        assert!(!member_has_pending_rules(
            &screened,
            "5",
            &["2".to_owned()],
            pending
        ));
        screened.rules_screening_enabled = Some(false);
        assert!(!member_has_pending_rules(&screened, "5", &[], pending));
        assert!(can_see_pending_rules(PERMISSION_KICK_MEMBERS));
        assert!(can_see_pending_rules(PERMISSION_MANAGE_SPACE));
        assert!(!can_see_pending_rules(PERMISSION_SEND_MESSAGES));
    }

    #[test]
    fn everyone_and_member_roles_combine_then_denies_apply() {
        let roles = vec![
            role("1", PERMISSION_CHANGE_NICKNAME, 0),
            role("2", PERMISSION_MANAGE_NICKNAMES, 0),
            role("3", 0, PERMISSION_CHANGE_NICKNAME),
        ];
        let granted = member_base_permissions(&space("9", roles.clone()), "5", &["2".to_owned()]);
        assert!(has_permission(granted, PERMISSION_CHANGE_NICKNAME));
        assert!(has_permission(granted, PERMISSION_MANAGE_NICKNAMES));
        let denied = member_base_permissions(&space("9", roles), "5", &["3".to_owned()]);
        assert!(!has_permission(denied, PERMISSION_CHANGE_NICKNAME));
    }

    #[test]
    fn owner_and_administrator_get_everything() {
        assert_eq!(
            member_base_permissions(&space("5", Vec::new()), "5", &[]),
            ALL_BITS
        );
        let roles = vec![role("1", 0, 0), role("2", PERMISSION_ADMINISTRATOR, 0)];
        assert_eq!(
            member_base_permissions(&space("9", roles), "5", &["2".to_owned()]),
            ALL_BITS
        );
        assert_eq!(
            member_base_permissions(&space("9", Vec::new()), "5", &[]),
            0
        );
    }

    #[test]
    fn overwrites_layer_everyone_then_roles_then_member() {
        let overwrite = |role: Option<&str>, user: Option<&str>, allow: u64, deny: u64| {
            mutualzz_protocol::PermissionOverwrite {
                role_id: role.map(str::to_owned),
                user_id: user.map(str::to_owned),
                allow,
                deny,
            }
        };
        let roles = vec!["10".to_owned()];
        let target = OverwriteTarget {
            everyone_role_id: "1",
            member_role_ids: &roles,
            user_id: "5",
        };
        let view = PERMISSION_VIEW_CHANNEL;
        let send = PERMISSION_SEND_MESSAGES;
        let base = view | send;
        let hidden = [overwrite(Some("1"), None, 0, view)];
        assert_eq!(apply_overwrite_layer(base, &hidden, &target), send);
        let role_restores = [
            overwrite(Some("1"), None, 0, view),
            overwrite(Some("10"), None, view, 0),
        ];
        assert_eq!(apply_overwrite_layer(base, &role_restores, &target), base);
        let member_denies = [
            overwrite(Some("10"), None, view, 0),
            overwrite(None, Some("5"), 0, send),
        ];
        assert_eq!(apply_overwrite_layer(base, &member_denies, &target), view);
        let parent = [overwrite(Some("1"), None, 0, send)];
        let channel = [overwrite(Some("10"), None, send, 0)];
        assert_eq!(
            resolve_effective_channel_bits(base, &target, &parent, &channel),
            base
        );
        assert_eq!(
            resolve_effective_channel_bits(base, &target, &parent, &[]),
            view
        );
    }

    #[test]
    fn timeouts_keep_only_view_and_read_history() {
        let now = DateTime::parse_from_rfc3339("2026-12-22T12:00:00.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let later = Some("2026-12-22T12:01:00.000Z");
        let earlier = Some("2026-12-22T11:59:00.000Z");
        let bits = PERMISSION_VIEW_CHANNEL
            | PERMISSION_READ_MESSAGE_HISTORY
            | PERMISSION_SEND_MESSAGES
            | PERMISSION_CONNECT;
        assert_eq!(apply_timeout_bits_at(bits, later, now), TIMEOUT_KEPT_BITS);
        assert_eq!(
            apply_timeout_bits_at(PERMISSION_SEND_MESSAGES, later, now),
            0
        );
        assert_eq!(apply_timeout_bits_at(bits, earlier, now), bits);
        assert_eq!(apply_timeout_bits_at(bits, None, now), bits);
        assert_eq!(apply_timeout_bits_at(ALL_BITS, later, now), ALL_BITS);
        assert!(!is_timed_out_at(Some("not a date"), now));
    }

    #[test]
    fn verification_levels_include_the_ones_below_them() {
        let now = DateTime::parse_from_rfc3339("2026-12-22T12:00:00.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let an_hour_ago = Some("2026-12-22T11:00:00.000Z");
        let two_minutes_ago = Some("2026-12-22T11:58:00.000Z");
        assert_eq!(
            verification_block_at(
                VERIFICATION_LEVEL_NONE,
                false,
                two_minutes_ago,
                two_minutes_ago,
                now
            ),
            None
        );
        assert_eq!(
            verification_block_at(
                VERIFICATION_LEVEL_MEMBER_AGE,
                false,
                an_hour_ago,
                an_hour_ago,
                now
            )
            .map(|block| block.reason),
            Some(VerificationBlockReason::Email)
        );
        let account_age = verification_block_at(
            VERIFICATION_LEVEL_MEMBER_AGE,
            true,
            two_minutes_ago,
            an_hour_ago,
            now,
        )
        .unwrap();
        assert_eq!(account_age.reason, VerificationBlockReason::AccountAge);
        assert_eq!(
            account_age.ends_at,
            Some(now + chrono::Duration::minutes(3))
        );
        let member_age = verification_block_at(
            VERIFICATION_LEVEL_MEMBER_AGE,
            true,
            an_hour_ago,
            two_minutes_ago,
            now,
        )
        .unwrap();
        assert_eq!(member_age.reason, VerificationBlockReason::MemberAge);
        assert_eq!(member_age.ends_at, Some(now + chrono::Duration::minutes(8)));
        assert_eq!(
            verification_block_at(
                VERIFICATION_LEVEL_ACCOUNT_AGE,
                true,
                an_hour_ago,
                two_minutes_ago,
                now
            ),
            None
        );
    }

    #[test]
    fn verification_exemptions_and_mask() {
        assert!(is_verification_exempt(0, 1));
        assert!(is_verification_exempt(PERMISSION_MANAGE_SPACE, 0));
        assert!(is_verification_exempt(PERMISSION_ADMINISTRATOR, 0));
        assert!(!is_verification_exempt(PERMISSION_SEND_MESSAGES, 0));
        let block = VerificationBlock {
            reason: VerificationBlockReason::Email,
            ends_at: None,
        };
        let bits =
            PERMISSION_VIEW_CHANNEL | PERMISSION_READ_MESSAGE_HISTORY | PERMISSION_SEND_MESSAGES;
        assert_eq!(
            apply_verification_bits(bits, Some(&block)),
            TIMEOUT_KEPT_BITS
        );
        assert_eq!(apply_verification_bits(bits, None), bits);
    }
}
