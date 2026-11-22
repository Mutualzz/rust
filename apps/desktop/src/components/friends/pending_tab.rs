use gpui::{AnyElement, App, Window};
use mutualzz_i18n::{t, t_count};

use crate::components::friends::{
    FriendActionHandler, FriendsData, empty_tab, friend_section, tab_column,
};

pub fn pending_tab(
    data: &FriendsData,
    on_action: &FriendActionHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if !data.has_pending() {
        return tab_column(vec![empty_tab(&t("chat:friends.emptyPending"), cx)]);
    }
    let mut children = Vec::new();
    if !data.incoming.is_empty() {
        children.extend(friend_section(
            t_count(
                "chat:friends.receivedCount",
                (data.incoming.len()) as i64,
                &[],
            ),
            &data.incoming,
            data,
            on_action,
            false,
            window,
            cx,
        ));
    }
    if !data.outgoing.is_empty() {
        children.extend(friend_section(
            t_count("chat:friends.sentCount", (data.outgoing.len()) as i64, &[]),
            &data.outgoing,
            data,
            on_action,
            false,
            window,
            cx,
        ));
    }
    tab_column(children)
}
