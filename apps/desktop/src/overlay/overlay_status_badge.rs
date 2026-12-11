use gpui::{AnyElement, App, prelude::*, px};
use gpui_phosphor::{IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, icon_slot};
use mutualzz_ui_core::theme_spacing;

use crate::components::paper::{self, paper};
use crate::components::voice::headphones_off_icon;
use crate::overlay::types::OverlayVoiceControls;

const BADGE_ICON_SIZE: f32 = 20.0;
const BADGE_RADIUS: f32 = 8.0;
const BADGE_ELEVATION: i8 = 2;

fn badge_icon(icon: IconName, color: gpui::Hsla) -> AnyElement {
    icon_slot(
        BADGE_ICON_SIZE,
        gpui_phosphor::Icon::new(icon)
            .weight(Weight::Fill)
            .size(px(BADGE_ICON_SIZE))
            .color(color),
    )
    .into_any_element()
}

pub fn overlay_status_badge(controls: OverlayVoiceControls, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let success = theme.colors.success;
    let mut icons: Vec<AnyElement> = Vec::new();
    if controls.push_to_talk_active && !controls.muted {
        icons.push(badge_icon(IconName::Microphone, success));
    }
    if controls.muted {
        icons.push(badge_icon(
            IconName::MicrophoneSlash,
            if controls.space_muted {
                danger
            } else {
                primary
            },
        ));
    }
    if controls.deafened {
        icons.push(headphones_off_icon(
            BADGE_ICON_SIZE,
            if controls.space_deafened {
                danger
            } else {
                primary
            },
        ));
    }
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: BADGE_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(BADGE_RADIUS))
    .p(theme_spacing(1.0))
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.0))
    .children(icons)
    .into_any_element()
}
