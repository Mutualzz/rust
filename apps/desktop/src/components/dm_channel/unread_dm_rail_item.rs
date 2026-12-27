use gpui::{AnyElement, App, ObjectFit, SharedString, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_ui::ActiveTheme;

use crate::components::dm_channel::dm_channel_item::{DmAvatar, DmClickHandler};
use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::navigation::sidebar_rail::{
    SIDEBAR_RAIL_ITEM_SIZE, sidebar_rail_slot, sidebar_rail_tooltip,
};
use crate::components::sidebar_pill::{PillType, sidebar_pill};
use crate::components::unread_indicator::unread_indicator;
use crate::components::user::user_avatar::user_avatar_without_menu;

const BADGE_OFFSET: f32 = -2.0;
const BADGE_BORDER: f32 = 2.0;
const RING_RADIUS: f32 = 9999.0;

pub struct UnreadDmRailEntry {
    pub id: String,
    pub title: String,
    pub avatar: DmAvatar,
    pub mention_count: u32,
}

pub fn unread_dm_rail_item(
    entry: UnreadDmRailEntry,
    rest: &RestClient,
    on_open: DmClickHandler,
    cx: &App,
) -> AnyElement {
    let group = SharedString::from(format!("unread-dm-slot-{}", entry.id));
    let direct_recipient = match &entry.avatar {
        DmAvatar::Direct { recipient, .. } => recipient.as_deref().cloned(),
        _ => None,
    };
    let is_group = !matches!(entry.avatar, DmAvatar::Direct { .. });
    let avatar = match entry.avatar {
        DmAvatar::Direct { recipient, .. } => user_avatar_without_menu(
            recipient.as_deref(),
            rest,
            SIDEBAR_RAIL_ITEM_SIZE,
            false,
            cx,
        )
        .into_any_element(),
        DmAvatar::GroupIcon { url, rounded } => {
            let radius = px(if rounded { RING_RADIUS } else { 0.0 });
            img(url)
                .size(px(SIDEBAR_RAIL_ITEM_SIZE))
                .rounded(radius)
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        }
        DmAvatar::Group { recipients } => {
            dm_group_avatar(&recipients, SIDEBAR_RAIL_ITEM_SIZE, rest, cx)
        }
    };
    let badge = unread_indicator(entry.mention_count, true, cx).map(|indicator| {
        div()
            .absolute()
            .top(px(BADGE_OFFSET))
            .right(px(BADGE_OFFSET))
            .rounded_full()
            .border(px(BADGE_BORDER))
            .border_color(cx.theme().colors.background.solid())
            .child(indicator)
    });
    let click_channel_id = entry.id.clone();
    let key_channel_id = entry.id.clone();
    let menu_channel_id = entry.id.clone();
    let key_open = on_open.clone();

    let button = div()
        .id(SharedString::from(format!("unread-dm-{}-button", entry.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(SharedString::from(entry.title.clone()))
        .absolute()
        .inset_0()
        .cursor_pointer()
        .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            if is_group {
                crate::routes::authenticated::open_group_dm_menu(
                    menu_channel_id.clone(),
                    event.position,
                    window,
                    cx,
                );
            } else if let Some(user) = direct_recipient.clone() {
                crate::routes::authenticated::open_user_menu(
                    crate::routes::authenticated::UserMenuTarget {
                        user,
                        inside_dms: true,
                        space_member: None,
                    },
                    event.position,
                    window,
                    cx,
                );
            }
        })
        .on_click(move |_event, window, cx| on_open(&click_channel_id, window, cx))
        .child(
            mutualzz_ui::KeyTarget::new("unread-dm-open-key")
                .radius(px(RING_RADIUS))
                .on_click(move |_event, window, cx| key_open(&key_channel_id, window, cx)),
        );

    sidebar_rail_tooltip(format!("unread-dm-{}", entry.id), entry.title)
        .child(
            sidebar_rail_slot(group.clone())
                .child(sidebar_pill(
                    SharedString::from(format!("unread-dm-{}-pill", entry.id)),
                    PillType::Unread,
                    SIDEBAR_RAIL_ITEM_SIZE,
                    Some(group),
                    cx,
                ))
                .child(avatar)
                .children(badge)
                .child(button),
        )
        .into_any_element()
}
