use std::time::Duration;

use gpui::{App, Div, ElementId, SharedString, Stateful, div, prelude::*, px};
use mutualzz_ui::ActiveTheme;

const PILL_WIDTH: f32 = 4.0;
const PILL_RADIUS: f32 = 4.0;
const PILL_LEFT: f32 = -12.0;
const UNREAD_HEIGHT: f32 = 16.0;
const HOVER_HEIGHT: f32 = 20.0;
const ACTIVE_HEIGHT: f32 = 40.0;
const PILL_TRANSITION: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillType {
    None,
    Unread,
    Active,
}

impl PillType {
    fn height(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Unread => UNREAD_HEIGHT,
            Self::Active => ACTIVE_HEIGHT,
        }
    }
}

pub fn sidebar_pill(
    id: impl Into<ElementId>,
    pill_type: PillType,
    slot_size: f32,
    hover_group: Option<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let accent = theme.typography.colors.accent;
    let background = if pill_type == PillType::Unread {
        theme.colors.warning
    } else {
        accent
    };
    let height = pill_type.height();

    div()
        .id(id.into())
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            PILL_TRANSITION,
            gpui::css_ease,
        )
        .absolute()
        .left(px(PILL_LEFT))
        .top(px((slot_size - height) / 2.0))
        .w(px(PILL_WIDTH))
        .h(px(height))
        .rounded_r(px(PILL_RADIUS))
        .bg(background)
        .when_some(hover_group, |pill, group| {
            pill.group_hover(group, move |style| {
                style
                    .h(px(HOVER_HEIGHT))
                    .top(px((slot_size - HOVER_HEIGHT) / 2.0))
                    .bg(accent)
            })
        })
}
