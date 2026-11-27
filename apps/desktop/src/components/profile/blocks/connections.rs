use gpui::{AnyElement, App, Window, div, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;

use super::{BlockContext, BlockFrame, block_surface, block_title, element_key, muted_note};
use crate::components::profile::popout::connection_chips;
use crate::stores::profile_store;

const PAPER_ELEVATION: i8 = 1;
const NOTE_OPACITY: f32 = 0.6;

pub fn connections_block(
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let owner_id = context.owner_id.to_owned();
    let rest = context.rest.clone();
    window.use_keyed_state(
        element_key(context, "connections-mounted"),
        cx,
        |_window, cx| {
            profile_store::resolve_connections(&owner_id, &rest, cx);
        },
    );
    let connections = profile_store::read(cx).connections(context.owner_id);
    let chips = connection_chips(&connections, context.owner_id, scale.0, cx);
    let content = match (connections.is_empty(), chips) {
        (false, Some(chips)) => chips,
        (false, None) => div().into_any_element(),
        (true, _) => muted_note(
            t("settings:profile.blocks.noConnectionsToShow"),
            NOTE_OPACITY,
            scale,
        )
        .into_any_element(),
    };
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .id(element_key(context, "connections-scroll"))
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .gap(scale.spacing(1.25))
                .p(frame.padding_or(1.75))
                .overflow_y_scroll()
                .child(block_title(
                    IconName::LinkSimple,
                    &t("settings:profile.blocks.connections"),
                    scale,
                ))
                .child(content),
        )
        .into_any_element()
}
