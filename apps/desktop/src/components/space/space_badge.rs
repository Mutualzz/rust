use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_flags::{self, SpaceBadge};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Tooltip, TooltipPlacement, TooltipProps};

pub const SPACE_BADGE_SIZE: f32 = 16.0;

pub fn space_badge(
    id: impl Into<SharedString>,
    flags: u64,
    size: f32,
    cx: &App,
) -> Option<AnyElement> {
    let (icon, label_key) = match space_flags::space_badge(flags)? {
        SpaceBadge::Official => (IconName::SealCheck, "space:badges.Official"),
        SpaceBadge::Partnered => (IconName::Handshake, "space:badges.Partnered"),
        SpaceBadge::Verified => (IconName::CheckCircle, "space:badges.Verified"),
    };
    Some(
        div()
            .flex()
            .flex_none()
            .text_color(cx.theme().typography.colors.primary)
            .child(
                Tooltip::new(
                    id.into(),
                    TooltipProps {
                        placement: TooltipPlacement::Bottom,
                        ..crate::components::tooltip::props(t(label_key))
                    },
                )
                .child(Icon::new(icon).weight(Weight::Fill).size(px(size))),
            )
            .into_any_element(),
    )
}
