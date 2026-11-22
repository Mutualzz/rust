use gpui::{AnyElement, App, SharedString, div, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;

use super::{BlockContext, BlockFrame, block_surface, block_title, element_key, muted_note};
use crate::components::space::space_icon::space_icon;

const PAPER_ELEVATION: u8 = 1;
const DEFAULT_MAX_ITEMS: u32 = 6;
const NOTE_OPACITY: f32 = 0.6;
const SPACE_ICON_SIZE: f32 = 24.0;

pub fn mutual_block(
    mode: &str,
    max_items: Option<u32>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let friends_mode = mode == "friends";
    let client = context.client_state.read(cx);
    let spaces: Vec<(String, String, Option<String>)> = if friends_mode {
        Vec::new()
    } else {
        client
            .mutual_spaces(
                context.owner_id,
                max_items.unwrap_or(DEFAULT_MAX_ITEMS) as usize,
            )
            .into_iter()
            .map(|space| {
                (
                    space.id.clone(),
                    space.name.clone(),
                    context.rest.space_icon_url(space),
                )
            })
            .collect()
    };
    let is_friend = friends_mode && client.is_friend(context.owner_id);
    let content = if friends_mode {
        muted_note(
            if is_friend {
                t("settings:profile.blocks.youAreFriends")
            } else {
                t("settings:profile.blocks.notFriendsYet")
            },
            if is_friend { 1.0 } else { NOTE_OPACITY },
            scale,
        )
        .into_any_element()
    } else if spaces.is_empty() {
        muted_note(
            t("settings:profile.blocks.noMutualSpaces"),
            NOTE_OPACITY,
            scale,
        )
        .into_any_element()
    } else {
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(scale.spacing(0.75))
            .children(spaces.into_iter().map(|(id, name, icon_url)| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(scale.spacing(1.0))
                    .child(space_icon(
                        SharedString::from(format!("{}-{id}", element_key(context, "mutual"))),
                        &name,
                        icon_url,
                        false,
                        SPACE_ICON_SIZE * scale.0,
                        cx,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(scale.font_sm())
                            .child(SharedString::from(name)),
                    )
            }))
            .into_any_element()
    };
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .id(element_key(context, "mutual-scroll"))
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .gap(scale.spacing(1.25))
                .p(frame.padding_or(1.75))
                .overflow_y_scroll()
                .child(block_title(
                    IconName::UsersThree,
                    &if friends_mode {
                        t("settings:profile.blocks.friendsStatus")
                    } else {
                        t("settings:profile.blocks.mutualSpaces")
                    },
                    scale,
                ))
                .child(content),
        )
        .into_any_element()
}
