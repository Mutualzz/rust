use std::time::Duration;

use gpui::{Anchor, Hsla, Pixels, Point, SharedString, point, px};
use mutualzz_ui_core::{PaperVariant, TypographyLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TooltipPlacement {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
    TopStart,
    TopEnd,
    BottomStart,
    BottomEnd,
    LeftStart,
    LeftEnd,
    RightStart,
    RightEnd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FloatingPosition {
    pub target_corner: Anchor,
    pub anchor: Anchor,
    pub offset: Point<Pixels>,
}

impl TooltipPlacement {
    pub(crate) fn floating_position(self, distance: Pixels) -> FloatingPosition {
        let above = point(px(0.0), -distance);
        let below = point(px(0.0), distance);
        let before = point(-distance, px(0.0));
        let after = point(distance, px(0.0));
        let (target_corner, anchor, offset) = match self {
            Self::Top => (Anchor::TopCenter, Anchor::BottomCenter, above),
            Self::TopStart => (Anchor::TopLeft, Anchor::BottomLeft, above),
            Self::TopEnd => (Anchor::TopRight, Anchor::BottomRight, above),
            Self::Bottom => (Anchor::BottomCenter, Anchor::TopCenter, below),
            Self::BottomStart => (Anchor::BottomLeft, Anchor::TopLeft, below),
            Self::BottomEnd => (Anchor::BottomRight, Anchor::TopRight, below),
            Self::Left => (Anchor::LeftCenter, Anchor::RightCenter, before),
            Self::LeftStart => (Anchor::TopLeft, Anchor::TopRight, before),
            Self::LeftEnd => (Anchor::BottomLeft, Anchor::BottomRight, before),
            Self::Right => (Anchor::RightCenter, Anchor::LeftCenter, after),
            Self::RightStart => (Anchor::TopRight, Anchor::TopLeft, after),
            Self::RightEnd => (Anchor::BottomRight, Anchor::BottomLeft, after),
        };
        FloatingPosition {
            target_corner,
            anchor,
            offset,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TooltipProps {
    pub title: SharedString,
    pub placement: TooltipPlacement,
    pub open: Option<bool>,
    pub default_open: bool,
    pub enter_delay: Duration,
    pub leave_delay: Duration,
    pub offset: Pixels,
    pub disable_hover_listener: bool,
    pub elevation: u8,
    pub paper_variant: PaperVariant,
    pub border_radius: Pixels,
    pub border_color: Option<Hsla>,
    pub disable_shadow: bool,
    pub typography_level: TypographyLevel,
    pub follow_cursor: bool,
    pub unstyled: bool,
}

impl TooltipProps {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            placement: TooltipPlacement::Top,
            open: None,
            default_open: false,
            enter_delay: Duration::from_millis(100),
            leave_delay: Duration::from_millis(100),
            offset: px(8.0),
            disable_hover_listener: false,
            elevation: 2,
            paper_variant: PaperVariant::Plain,
            border_radius: px(8.0),
            border_color: None,
            disable_shadow: false,
            typography_level: TypographyLevel::BodyXs,
            follow_cursor: false,
            unstyled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_sits_centered_above_the_target() {
        let position = TooltipPlacement::Top.floating_position(px(8.0));
        assert_eq!(position.target_corner, Anchor::TopCenter);
        assert_eq!(position.anchor, Anchor::BottomCenter);
        assert_eq!(position.offset, point(px(0.0), px(-8.0)));
    }

    #[test]
    fn right_start_aligns_top_edges_beside_the_target() {
        let position = TooltipPlacement::RightStart.floating_position(px(8.0));
        assert_eq!(position.target_corner, Anchor::TopRight);
        assert_eq!(position.anchor, Anchor::TopLeft);
        assert_eq!(position.offset, point(px(8.0), px(0.0)));
    }

    #[test]
    fn defaults_match_ui_web() {
        let props = TooltipProps::new("Members");
        assert_eq!(props.placement, TooltipPlacement::Top);
        assert_eq!(props.enter_delay, Duration::from_millis(100));
        assert_eq!(props.leave_delay, Duration::from_millis(100));
        assert_eq!(props.offset, px(8.0));
        assert_eq!(props.elevation, 2);
    }
}
