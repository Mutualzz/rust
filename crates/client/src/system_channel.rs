use mutualzz_protocol::{MESSAGE_TYPE_AUTOMOD_ALERT, MESSAGE_TYPE_MEMBER_JOIN, Message};

pub const SUPPRESS_JOIN_NOTIFICATIONS: u32 = 1 << 0;
pub const SUPPRESS_JOIN_NOTIFICATION_REPLIES: u32 = 1 << 3;
pub const MEMBER_JOIN_LINE_COUNT: u64 = 12;

pub fn has_system_channel_flag(flags: Option<u32>, flag: u32) -> bool {
    flags.unwrap_or(0) & flag != 0
}

pub fn is_member_join_message(message: &Message) -> bool {
    message.message_type == MESSAGE_TYPE_MEMBER_JOIN
}

pub fn author_can_delete(message: &Message) -> bool {
    !is_member_join_message(message) && message.message_type != MESSAGE_TYPE_AUTOMOD_ALERT
}

pub fn member_join_line_index(message_id: &str) -> u64 {
    message_id
        .parse::<u64>()
        .map(|id| id % MEMBER_JOIN_LINE_COUNT)
        .unwrap_or(0)
}

pub fn member_join_line_key(message_id: &str) -> String {
    format!(
        "chat:system.memberJoin.lines.{}",
        member_join_line_index(message_id)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_matches_the_other_apps() {
        assert_eq!(member_join_line_index("1336000000000000012"), 4);
        assert_eq!(member_join_line_index("not-a-number"), 0);
        assert!(has_system_channel_flag(
            Some(SUPPRESS_JOIN_NOTIFICATIONS | SUPPRESS_JOIN_NOTIFICATION_REPLIES),
            SUPPRESS_JOIN_NOTIFICATION_REPLIES
        ));
        assert!(!has_system_channel_flag(None, SUPPRESS_JOIN_NOTIFICATIONS));
    }
}
