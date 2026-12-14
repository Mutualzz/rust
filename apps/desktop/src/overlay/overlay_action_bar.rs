use gpui::{AnyElement, App, Hsla, SharedString, div, prelude::*, px, svg};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ButtonColor, DividerOrientation, DividerProps, IconButton, IconButtonProps, PaperProps,
    PaperVariant, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::voice::headphones_off_icon;
use crate::main_process::overlay::run_action;
use crate::overlay::types::{OverlayAction, OverlayVoiceControls};

const ACTION_ICON_SIZE: f32 = 20.0;
const ACTION_BAR_ELEVATION: i8 = 3;
const DIVIDER_OPACITY: f32 = 0.5;

fn action_button(
    id: &'static str,
    content: AnyElement,
    label: String,
    props: IconButtonProps,
    action: OverlayAction,
) -> AnyElement {
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            placement: TooltipPlacement::Bottom,
            ..crate::components::tooltip::props(label.clone())
        },
    )
    .child(
        IconButton::with_content(id, content, props)
            .aria_label(SharedString::from(label))
            .on_click(move |_event, _window, cx| run_action(action.clone(), cx)),
    )
    .into_any_element()
}

fn toggle_props(active: bool, cx: &App) -> IconButtonProps {
    let defaults = icon_button::default_props(cx);
    if active {
        IconButtonProps {
            variant: Variant::Soft,
            color: ButtonColor::from(Color::Danger),
            ..defaults
        }
    } else {
        defaults
    }
}

fn phosphor_icon(icon: IconName, weight: Weight, color: Hsla) -> AnyElement {
    Icon::new(icon)
        .weight(weight)
        .size(px(ACTION_ICON_SIZE))
        .color(color)
        .into_any_element()
}

pub fn overlay_action_bar(controls: OverlayVoiceControls, in_call: bool, cx: &App) -> AnyElement {
    let theme = mutualzz_ui::ActiveTheme::theme(cx);
    let primary = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let toggle_color = |active: bool| if active { danger } else { primary };

    let call_buttons = in_call.then(|| {
        let mute_label = if controls.muted {
            t("chat:voice.controls.unmute")
        } else {
            t("chat:voice.controls.mute")
        };
        let deafen_label = if controls.deafened {
            t("chat:voice.controls.undeafen")
        } else {
            t("chat:voice.controls.deafen")
        };
        let mute_icon = phosphor_icon(
            if controls.muted {
                IconName::MicrophoneSlash
            } else {
                IconName::Microphone
            },
            Weight::Fill,
            toggle_color(controls.muted),
        );
        let deafen_icon = if controls.deafened {
            headphones_off_icon(ACTION_ICON_SIZE, danger)
        } else {
            phosphor_icon(IconName::Headphones, Weight::Fill, primary)
        };
        vec![
            action_button(
                "overlay-action-mute",
                mute_icon,
                mute_label,
                toggle_props(controls.muted, cx),
                OverlayAction::ToggleMute,
            ),
            action_button(
                "overlay-action-deafen",
                deafen_icon,
                deafen_label,
                toggle_props(controls.deafened, cx),
                OverlayAction::ToggleDeafen,
            ),
            action_button(
                "overlay-action-disconnect",
                svg()
                    .path(crate::assets::VOICE_PHONE_HANGUP_ICON)
                    .size(px(ACTION_ICON_SIZE))
                    .text_color(gpui::white())
                    .into_any_element(),
                t("chat:voice.connection.disconnect"),
                IconButtonProps {
                    variant: Variant::Solid,
                    color: ButtonColor::from(Color::Danger),
                    ..icon_button::default_props(cx)
                },
                OverlayAction::Disconnect,
            ),
            div()
                .flex()
                .self_stretch()
                .opacity(DIVIDER_OPACITY)
                .child(mutualzz_ui::divider(
                    DividerProps {
                        orientation: DividerOrientation::Vertical,
                        ..DividerProps::default()
                    },
                    cx,
                ))
                .into_any_element(),
        ]
    });

    div()
        .absolute()
        .top(theme_spacing(4.0))
        .left_0()
        .right_0()
        .flex()
        .flex_row()
        .justify_center()
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    elevation: ACTION_BAR_ELEVATION,
                    ..paper::default_props()
                },
                cx,
            )
            .rounded_full()
            .px(theme_spacing(2.0))
            .py(theme_spacing(1.0))
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .children(call_buttons.into_iter().flatten())
            .child(action_button(
                "overlay-action-open-app",
                phosphor_icon(IconName::AppWindow, Weight::Fill, primary),
                t("chat:overlay.openApp"),
                icon_button::default_props(cx),
                OverlayAction::OpenApp,
            ))
            .child(action_button(
                "overlay-action-close",
                phosphor_icon(IconName::X, Weight::Bold, primary),
                t("chat:overlay.close"),
                icon_button::default_props(cx),
                OverlayAction::Close,
            )),
        )
        .into_any_element()
}
