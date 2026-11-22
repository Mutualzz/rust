use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;

use crate::components::user::user_avatar::user_avatar;

struct AvatarSlot {
    left: f32,
    top: f32,
    size: f32,
}

const fn slot(left: f32, top: f32, size: f32) -> AvatarSlot {
    AvatarSlot { left, top, size }
}

const TWO_AVATARS: [AvatarSlot; 2] = [slot(0.0, 0.0, 0.72), slot(0.28, 0.28, 0.72)];
const THREE_AVATARS: [AvatarSlot; 3] = [
    slot(0.2, 0.0, 0.58),
    slot(0.0, 0.42, 0.58),
    slot(0.42, 0.42, 0.58),
];
const FOUR_AVATARS: [AvatarSlot; 4] = [
    slot(0.03, 0.03, 0.46),
    slot(0.51, 0.03, 0.46),
    slot(0.03, 0.51, 0.46),
    slot(0.51, 0.51, 0.46),
];

pub fn dm_group_avatar(users: &[User], size: f32, rest: &RestClient, cx: &App) -> AnyElement {
    let visible = &users[..users.len().min(4)];
    let layout: &[AvatarSlot] = match visible.len() {
        2 => &TWO_AVATARS,
        3 => &THREE_AVATARS,
        4 => &FOUR_AVATARS,
        _ => return user_avatar(visible.first(), rest, size, false, cx).into_any_element(),
    };

    div()
        .relative()
        .flex_none()
        .size(px(size))
        .min_w(px(size))
        .overflow_hidden()
        .children(visible.iter().zip(layout).map(|(user, slot)| {
            div()
                .absolute()
                .left(px((slot.left * size).round()))
                .top(px((slot.top * size).round()))
                .child(user_avatar(
                    Some(user),
                    rest,
                    (slot.size * size).round(),
                    false,
                    cx,
                ))
        }))
        .into_any_element()
}
