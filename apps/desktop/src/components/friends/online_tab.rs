use gpui::{AnyElement, App, Window};
use mutualzz_i18n::{t, t_count};

use crate::components::friends::{
    FriendActionHandler, FriendsData, empty_tab, friend_section, tab_column,
};

pub fn online_tab(
    data: &FriendsData,
    on_action: &FriendActionHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if data.online.is_empty() {
        return tab_column(vec![empty_tab(&t("chat:friends.emptyOnline"), cx)]);
    }
    tab_column(
        friend_section(
            t_count("chat:friends.onlineCount", (data.online.len()) as i64, &[]),
            &data.online,
            data,
            on_action,
            true,
            window,
            cx,
        )
        .into(),
    )
}
