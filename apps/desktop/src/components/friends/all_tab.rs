use gpui::{AnyElement, App, Window};
use mutualzz_i18n::{t, t_count};

use crate::components::friends::{
    FriendActionHandler, FriendsData, empty_tab, friend_section, tab_column,
};

pub fn all_tab(
    data: &FriendsData,
    on_action: &FriendActionHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if data.all.is_empty() {
        return tab_column(vec![empty_tab(&t("chat:friends.emptyAll"), cx)]);
    }
    tab_column(
        friend_section(
            t_count("chat:friends.allCount", (data.all.len()) as i64, &[]),
            &data.all,
            data,
            on_action,
            true,
            window,
            cx,
        )
        .into(),
    )
}
