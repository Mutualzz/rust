use gpui::{App, ObjectFit, SharedString, Window, div, img, prelude::*, px};
use mutualzz_ui::{ActiveTheme, Tooltip, TooltipProps};

use crate::utils::emojis::emoji_sprite::sprite_emoji;
use crate::utils::quick_reactions::{QuickReactionItem, QuickReactionKind};

const CUSTOM_EMOJI_RADIUS: f32 = 4.0;
const TOOLTIP_OFFSET: f32 = 16.0;

#[derive(Clone, Copy)]
pub struct QuickReactionButtonSize {
    pub button: f32,
    pub emoji: f32,
    pub radius: f32,
}

pub const TOOLBAR_BUTTON_SIZE: QuickReactionButtonSize = QuickReactionButtonSize {
    button: 28.0,
    emoji: 20.0,
    radius: 6.0,
};

pub const MENU_BUTTON_SIZE: QuickReactionButtonSize = QuickReactionButtonSize {
    button: 36.0,
    emoji: 24.0,
    radius: 8.0,
};

pub fn quick_reaction_button(
    id: SharedString,
    item: &QuickReactionItem,
    size: QuickReactionButtonSize,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::AnyElement {
    let hover_background = cx.theme().colors.surface.solid();
    let content = match &item.kind {
        QuickReactionKind::Standard {
            sheet_x, sheet_y, ..
        } => sprite_emoji(*sheet_x, *sheet_y, size.emoji),
        QuickReactionKind::Custom { url, .. } => img(url.clone())
            .size(px(size.emoji))
            .rounded(px(CUSTOM_EMOJI_RADIUS))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    };
    let button = div()
        .id(id.clone())
        .role(gpui::accesskit::Role::Button)
        .aria_label(mutualzz_i18n::t_args(
            "chat:actions.reactWith",
            &[("emoji", &item.title)],
        ))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(120),
            gpui::css_ease,
        )
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size.button))
        .rounded(px(size.radius))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background))
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .child(content);
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            offset: px(TOOLTIP_OFFSET),
            ..crate::components::tooltip::props(format!(":{}:", item.title))
        },
    )
    .child(button)
    .into_any_element()
}
