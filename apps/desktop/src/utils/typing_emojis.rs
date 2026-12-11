use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

use gpui::App;
use mutualzz_client::typing_emojis::{
    ResolvedTypingEmojis, resolve_typing_emojis, resolve_typing_text,
};
use mutualzz_protocol::User;

use crate::stores::account_settings_store;

static FAILED_EXPRESSION_IDS: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

pub fn mark_typing_emoji_failed(expression_id: &str) {
    if let Ok(mut failed) = FAILED_EXPRESSION_IDS.lock() {
        failed.insert(expression_id.to_owned());
    }
}

fn is_typing_emoji_failed(expression_id: &str) -> bool {
    FAILED_EXPRESSION_IDS
        .lock()
        .is_ok_and(|failed| failed.contains(expression_id))
}

pub fn resolve_user_typing_emojis(
    state: &mutualzz_client::ClientState,
    user: Option<&User>,
    space_id: Option<&str>,
    cx: &App,
) -> Option<ResolvedTypingEmojis> {
    if !account_settings_store::messages(cx).show_custom_typing_emojis {
        return None;
    }
    resolve_typing_emojis(state, user, space_id, is_typing_emoji_failed)
}

pub fn resolve_user_typing_text(
    state: &mutualzz_client::ClientState,
    user: Option<&User>,
    space_id: Option<&str>,
    cx: &App,
) -> Option<String> {
    if !account_settings_store::messages(cx).show_custom_typing_emojis {
        return None;
    }
    resolve_typing_text(state, user, space_id)
}
