use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use gpui_phosphor::Icon;
use mutualzz_client::space_profile::space_link_displays;
use mutualzz_protocol::SpaceLink;
use mutualzz_ui::{IconButton, IconButtonProps, Tooltip};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing};

use crate::components::open_link::open_link;
use crate::components::profile::blocks::links::kind_icon;

const LINK_ICON_SIZE: f32 = 16.0;

pub fn space_link_buttons(id: &str, links: &[SpaceLink], cx: &App) -> Option<AnyElement> {
    let displays = space_link_displays(links);
    if displays.is_empty() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(0.5))
            .children(displays.into_iter().enumerate().map(|(index, display)| {
                let url = display.url.clone();
                Tooltip::new(
                    SharedString::from(format!("{id}-link-tooltip-{index}")),
                    crate::components::tooltip::props(display.label.clone()),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("{id}-link-{index}")),
                        Icon::new(kind_icon(display.kind)).size(px(LINK_ICON_SIZE)),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            color: Color::Neutral.into(),
                            ..crate::components::icon_button::default_props(cx)
                        },
                    )
                    .aria_label(display.label)
                    .on_click(move |_event, window, cx| open_link(&url, window, cx)),
                )
            }))
            .into_any_element(),
    )
}
