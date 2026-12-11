use mutualzz_protocol::{TypingEmoji, TypingEmojis, User};

use crate::ClientState;
use crate::permissions::{PERMISSION_USE_EXTERNAL_EMOJIS, has_permission, member_base_permissions};

pub const DEFAULT_TYPING_EMOJI_ANIMATION: &str = "bounce";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTypingEmojis {
    pub emojis: TypingEmojis,
    pub animation: String,
}

fn is_trio_loadable(trio: &TypingEmojis, is_failed: &impl Fn(&str) -> bool) -> bool {
    trio.iter().all(|slot| match slot {
        TypingEmoji::Expression { id, .. } => !is_failed(id),
        TypingEmoji::Unicode { .. } => true,
    })
}

fn resolved(trio: &TypingEmojis, animation: Option<&String>) -> ResolvedTypingEmojis {
    ResolvedTypingEmojis {
        emojis: trio.clone(),
        animation: animation
            .cloned()
            .unwrap_or_else(|| DEFAULT_TYPING_EMOJI_ANIMATION.to_owned()),
    }
}

pub fn resolve_typing_emojis(
    state: &ClientState,
    user: Option<&User>,
    space_id: Option<&str>,
    is_failed: impl Fn(&str) -> bool,
) -> Option<ResolvedTypingEmojis> {
    let user_id = user.map(|user| user.id.as_str());
    if let (Some(space_id), Some(user_id)) = (space_id, user_id)
        && let Some(member) = state.known_space_member(space_id, user_id)
        && let Some(space_trio) = member.typing_emojis.as_ref()
        && is_trio_loadable(space_trio, &is_failed)
    {
        let can_use_external = || {
            state
                .spaces
                .iter()
                .find(|space| space.id == space_id)
                .is_some_and(|space| {
                    has_permission(
                        member_base_permissions(space, user_id, &member.role_ids()),
                        PERMISSION_USE_EXTERNAL_EMOJIS,
                    )
                })
        };
        let usable = space_trio.iter().all(|slot| match slot {
            TypingEmoji::Expression {
                space_id: Some(emoji_space_id),
                ..
            } => emoji_space_id == space_id || can_use_external(),
            _ => true,
        });
        if usable {
            return Some(resolved(space_trio, member.typing_emoji_animation.as_ref()));
        }
    }

    let user = user?;
    let main_trio = user.typing_emojis.as_ref()?;
    is_trio_loadable(main_trio, &is_failed)
        .then(|| resolved(main_trio, user.typing_emoji_animation.as_ref()))
}

pub fn resolve_typing_text(
    state: &ClientState,
    user: Option<&User>,
    space_id: Option<&str>,
) -> Option<String> {
    let user = user?;
    if let Some(space_id) = space_id
        && let Some(text) = state
            .known_space_member(space_id, &user.id)
            .and_then(|member| member.typing_text)
            .filter(|text| !text.is_empty())
    {
        return Some(text);
    }
    user.typing_text.clone().filter(|text| !text.is_empty())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickableEmoji<'a> {
    pub is_emoji: bool,
    pub space_id: Option<&'a str>,
    pub author_id: Option<&'a str>,
}

pub fn can_pick_typing_emoji(
    state: &ClientState,
    me_id: &str,
    emoji: PickableEmoji<'_>,
    context_space_id: Option<&str>,
) -> bool {
    if !emoji.is_emoji {
        return false;
    }
    let Some(emoji_space_id) = emoji.space_id else {
        return emoji.author_id == Some(me_id);
    };
    if !state.spaces.iter().any(|space| space.id == emoji_space_id) {
        return false;
    }
    match context_space_id {
        None => true,
        Some(context_space_id) if context_space_id == emoji_space_id => true,
        Some(context_space_id) => has_permission(
            state.own_space_permissions(context_space_id),
            PERMISSION_USE_EXTERNAL_EMOJIS,
        ),
    }
}
