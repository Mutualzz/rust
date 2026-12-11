use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, ObjectFit, Window, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, StyledTypography, Tooltip,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::dm_channel::DmViewData;
use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::icon_button;
use crate::components::user::user_avatar::user_avatar;

pub const DM_HEADER_HEIGHT: f32 = 47.2;
const DM_AVATAR_SIZE: f32 = 36.0;
const ACTION_GAP: f32 = 10.0;
const CIRCLE_RADIUS: f32 = 9999.0;
const CALL_DIVIDER_ALPHA: u8 = 28;

pub type DmHeaderAction = Rc<dyn Fn(&mut Window, &mut App)>;
pub type DmCallAction = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub struct DmCallHeader {
    pub call_active: bool,
    pub in_this_call: bool,
    pub ringing_for_me: bool,
    pub outgoing: bool,
    pub participant_count: usize,
    pub expanded: bool,
    pub on_toggle_expanded: DmHeaderAction,
    pub on_call: DmCallAction,
}

impl DmCallHeader {
    fn status(&self) -> Option<String> {
        if !self.call_active {
            return None;
        }
        let status = if self.ringing_for_me {
            t("chat:call.incoming")
        } else if self.outgoing {
            t("chat:call.calling")
        } else if self.in_this_call {
            t("chat:call.inCall")
        } else {
            t("chat:call.active")
        };
        Some(if self.participant_count > 0 {
            format!("{status} · {}", self.participant_count)
        } else {
            status
        })
    }
}

fn call_button(call: &DmCallHeader, cx: &App) -> AnyElement {
    let defaults = icon_button::default_props(cx);
    let tooltip = if call.in_this_call {
        t("chat:call.inCall")
    } else if call.call_active {
        t("chat:call.join")
    } else {
        t("chat:call.start")
    };
    let on_call = call.on_call.clone();
    Tooltip::new(
        "dm-call-tooltip",
        TooltipProps {
            placement: TooltipPlacement::Bottom,
            ..crate::components::tooltip::props(&tooltip)
        },
    )
    .child(
        IconButton::new(
            "dm-call",
            Icon::new(IconName::Phone).weight(Weight::Fill),
            IconButtonProps {
                color: if call.call_active || call.in_this_call {
                    ButtonColor::from(Color::Success)
                } else {
                    defaults.color
                },
                disabled: call.in_this_call,
                ..defaults
            },
        )
        .on_click(move |event, window, cx| on_call(event.modifiers().shift, window, cx)),
    )
    .into_any_element()
}

pub fn dm_avatar(data: &DmViewData, size: f32, cx: &App) -> AnyElement {
    if !data.is_group {
        return user_avatar(data.recipient.as_ref(), &data.rest, size, false, cx)
            .into_any_element();
    }
    match &data.icon_url {
        Some(url) => div()
            .flex()
            .flex_none()
            .size(px(size))
            .when(data.rounded_icon, |icon| icon.rounded(px(CIRCLE_RADIUS)))
            .overflow_hidden()
            .child(
                img(url.clone())
                    .when(data.rounded_icon, |image| image.rounded(px(CIRCLE_RADIUS)))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        None => dm_group_avatar(&data.all_recipients, size, &data.rest, cx),
    }
}

pub(crate) fn header_action(
    id: &'static str,
    tooltip: &str,
    icon: IconName,
    color: Option<ButtonColor>,
    disabled: bool,
    on_click: Option<DmHeaderAction>,
    cx: &App,
) -> gpui::AnyElement {
    let defaults = icon_button::default_props(cx);
    Tooltip::new(
        format!("{id}-tooltip"),
        TooltipProps {
            placement: TooltipPlacement::Bottom,
            ..crate::components::tooltip::props(tooltip)
        },
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Fill),
            IconButtonProps {
                color: color.unwrap_or(defaults.color),
                disabled,
                ..defaults
            },
        )
        .when_some(on_click, |button, on_click| {
            button.on_click(move |_event, window, cx| on_click(window, cx))
        }),
    )
    .into_any_element()
}

pub fn dm_channel_header(
    data: &DmViewData,
    member_list_visible: bool,
    on_toggle_member_list: DmHeaderAction,
    on_add_to_group: DmHeaderAction,
    call: DmCallHeader,
    search: gpui::AnyElement,
    cx: &App,
) -> impl IntoElement {
    let call_status = call.status();
    let muted = cx.theme().typography.colors.muted;
    let call_divider = mutualzz_ui_core::with_alpha(cx.theme().colors.neutral, CALL_DIVIDER_ALPHA);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .flex_none()
        .px(theme_spacing(2.5))
        .h(px(DM_HEADER_HEIGHT))
        .when(call.call_active, |header| {
            header.border_b_1().border_color(call_divider)
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_1()
                .gap(theme_spacing(2.0))
                .min_w_0()
                .child(dm_avatar(data, DM_AVATAR_SIZE, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .font_weight(FontWeight::BOLD)
                                .child(data.title.clone()),
                        )
                        .children(call_status.map(|status| {
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(status)
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(ACTION_GAP))
                .when(call.call_active, |actions| {
                    let on_toggle = call.on_toggle_expanded.clone();
                    actions.child(
                        IconButton::new(
                            "dm-call-expand",
                            Icon::new(if call.expanded {
                                IconName::CaretUp
                            } else {
                                IconName::CaretDown
                            }),
                            icon_button::default_props(cx),
                        )
                        .on_click(move |_event, window, cx| on_toggle(window, cx)),
                    )
                })
                .child(call_button(&call, cx))
                .when(data.is_group, |actions| {
                    actions
                        .child(header_action(
                            "dm-add-to-group",
                            &if data.is_full {
                                t("chat:header.dm.groupFull")
                            } else {
                                t("chat:header.dm.addToGroup")
                            },
                            IconName::UserPlus,
                            None,
                            data.is_full,
                            Some(on_add_to_group),
                            cx,
                        ))
                        .child(header_action(
                            "dm-toggle-members",
                            &if member_list_visible {
                                t("chat:header.memberList.hide")
                            } else {
                                t("chat:header.memberList.show")
                            },
                            IconName::Users,
                            member_list_visible.then(|| ButtonColor::from(Color::Success)),
                            false,
                            Some(on_toggle_member_list),
                            cx,
                        ))
                })
                .child(search),
        )
}
