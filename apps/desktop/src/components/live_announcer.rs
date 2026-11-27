use gpui::{AnyElement, App, ElementId, div, prelude::*, px};

use crate::stores::announcer_store;

pub fn live_announcer(cx: &App) -> Option<AnyElement> {
    let announcement = announcer_store::current(cx)?;
    Some(
        div()
            .id(ElementId::NamedInteger(
                "live-announcer".into(),
                announcement.id,
            ))
            .role(gpui::accesskit::Role::Status)
            .aria_live(gpui::accesskit::Live::Polite)
            .aria_label(announcement.text.clone())
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .overflow_hidden()
            .into_any_element(),
    )
}
