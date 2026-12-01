use gpui::{App, FontWeight, MouseButton, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    IconButton, IconButtonProps, PaperProps, PaperVariant, StyledTypography, Tooltip, TooltipProps,
    paper,
};
use mutualzz_ui_core::{SizeValue, TypographyLevel, theme_spacing};

use crate::components::icon_button;
use crate::components::space::space_badge::space_badge;
use crate::components::trigger_bounds::{TriggerBounds, trigger_bounds};

const HEADER_MAX_HEIGHT: f32 = 47.2;
const ACTION_ICON_SIZE: f32 = 12.0;
const BADGE_SIZE: f32 = 14.0;

pub struct ChannelListHeaderProps {
    pub space_id: String,
    pub space_name: SharedString,
    pub space_flags: u64,
    pub menu_open: bool,
    pub can_invite: bool,
    pub can_manage: bool,
    pub active_channel_id: Option<String>,
}

pub fn channel_list_header(
    props: ChannelListHeaderProps,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let ChannelListHeaderProps {
        space_id,
        space_name,
        space_flags,
        menu_open,
        can_invite,
        can_manage,
        active_channel_id,
    } = props;
    let header_bounds = window
        .use_keyed_state("channel-list-header-bounds", cx, |_window, _cx| {
            trigger_bounds()
        })
        .read(cx)
        .clone();
    let bounds_cell: TriggerBounds = header_bounds.clone();
    let key_space = space_id.clone();
    let key_bounds = header_bounds.clone();
    let click_space = space_id.clone();
    let menu_space = space_id.clone();
    let invite_space = space_id.clone();
    let settings_space = space_id;
    let settings = can_manage.then(|| {
        Tooltip::new(
            "space-settings-tooltip",
            TooltipProps {
                placement: mutualzz_ui::TooltipPlacement::Bottom,
                ..crate::components::tooltip::props(t("space:chrome.spaceSettings"))
            },
        )
        .child(
            IconButton::new(
                "space-settings",
                Icon::new(IconName::Gear).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Pixels(ACTION_ICON_SIZE),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("space:chrome.spaceSettings"))
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                crate::routes::authenticated::open_space_settings(
                    settings_space.clone(),
                    None,
                    window,
                    cx,
                );
            }),
        )
    });
    let invite = can_invite.then(|| {
        Tooltip::new(
            "space-invite-tooltip",
            TooltipProps {
                placement: mutualzz_ui::TooltipPlacement::Bottom,
                ..crate::components::tooltip::props(t("chat:contextMenu.inviteToSpace"))
            },
        )
        .child(
            IconButton::new(
                "space-invite",
                Icon::new(IconName::UserPlus).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Pixels(ACTION_ICON_SIZE),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("space:chrome.createInviteA11y"))
            .on_click(move |_event, _window, cx| {
                cx.stop_propagation();
                crate::routes::authenticated::open_space_invite(
                    invite_space.clone(),
                    active_channel_id.clone(),
                    cx,
                );
            }),
        )
    });
    div()
        .w_full()
        .h_full()
        .max_h(px(HEADER_MAX_HEIGHT))
        .flex()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            bounds_cell.set(children_bounds.first().copied());
        })
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Plain,
                    ..PaperProps::default()
                },
                cx,
            )
            .id("channel-list-header-surface")
            .transition_properties(
                &[gpui::TransitionProperty::Background],
                mutualzz_ui::QUICK_TRANSITION,
                gpui::css_ease,
            )
            .when(mutualzz_ui::has_wallpaper(), |header| {
                header
                    .border_b_1()
                    .border_color(mutualzz_ui_core::wallpaper_divider(
                        mutualzz_ui::ActiveTheme::theme(cx),
                    ))
            })
            .w_full()
            .h_full()
            .flex_row()
            .items_center()
            .justify_between()
            .p(theme_spacing(2.5))
            .min_w_0()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                crate::routes::authenticated::open_space_menu(
                    menu_space.clone(),
                    false,
                    crate::routes::authenticated::SpaceMenuAnchor::Mouse(event.position),
                    window,
                    cx,
                );
            })
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                let Some(bounds) = header_bounds.get() else {
                    return;
                };
                crate::routes::authenticated::toggle_space_header_menu(
                    click_space.clone(),
                    bounds,
                    window,
                    cx,
                );
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(1.5))
                    .children(space_badge(
                        "channel-list-header-badge",
                        space_flags,
                        BADGE_SIZE,
                        cx,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .min_w_0()
                            .child(space_name),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(theme_spacing(0.25))
                    .flex_none()
                    .children(settings)
                    .children(invite)
                    .child(
                        IconButton::new(
                            "space-menu",
                            Icon::new(if menu_open {
                                IconName::CaretUp
                            } else {
                                IconName::CaretDown
                            })
                            .weight(Weight::Bold),
                            IconButtonProps {
                                size: SizeValue::Pixels(ACTION_ICON_SIZE),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("space:chrome.spaceMenuA11y"))
                        .on_key_click(move |_event, window, cx| {
                            let Some(bounds) = key_bounds.get() else {
                                return;
                            };
                            crate::routes::authenticated::toggle_space_header_menu(
                                key_space.clone(),
                                bounds,
                                window,
                                cx,
                            );
                        }),
                    ),
            ),
        )
}
