use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_protocol::Role;
use mutualzz_ui::{
    ActiveTheme, KeyTarget, StyledTypography, Tooltip, TooltipPlacement, TooltipProps, icon_slot,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::roles::role_color;
use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::settings::settings_card::CARD_INNER_RADIUS;
use crate::components::tooltip;

const LEADING_WIDTH: f32 = 24.0;
const DIVIDER_ALPHA: f32 = 0.10;
const HOVER_ALPHA: f32 = 0.06;
const BODY_GAP: f32 = 12.0;
const BODY_PADDING_Y: f32 = 14.0;
const BODY_PADDING_LEFT: f32 = 8.0;
const BODY_PADDING_RIGHT: f32 = 16.0;
const ROLE_ICON_SIZE: f32 = 18.0;
const SMALL_ICON_SIZE: f32 = 14.0;
const SMALL_ICON_OPACITY: f32 = 0.6;
const LOCK_OPACITY: f32 = 0.55;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RoleRowKind {
    Plain,
    Locked,
    Sortable,
}

#[derive(Clone, Copy)]
pub(super) struct RoleRowPlace {
    pub first: bool,
    pub last: bool,
}

fn leading_tooltip(id: String, text: String) -> Tooltip {
    Tooltip::new(
        SharedString::from(id),
        TooltipProps {
            placement: TooltipPlacement::Top,
            ..tooltip::props(text)
        },
    )
}

impl SpaceSettingsModal {
    fn role_row_leading(
        &self,
        role: &Role,
        kind: RoleRowKind,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match kind {
            RoleRowKind::Plain => None,
            RoleRowKind::Locked => Some(
                leading_tooltip(
                    format!("role-lock-{}", role.id),
                    t("space:roles.hierarchy.cantEditRole"),
                )
                .child(div().flex().opacity(LOCK_OPACITY).child(icon_slot(
                    SMALL_ICON_SIZE,
                    Icon::new(IconName::Lock).weight(Weight::Fill),
                )))
                .into_any_element(),
            ),
            RoleRowKind::Sortable => {
                let drag_role = role.id.clone();
                Some(
                    leading_tooltip(
                        format!("role-drag-tooltip-{}", role.id),
                        t("space:roles.hierarchy.dragToReorder"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("role-drag-{}", role.id)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_grab()
                            .opacity(SMALL_ICON_OPACITY)
                            .hover(|style| style.opacity(1.0))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(
                                    move |modal, event: &gpui::MouseDownEvent, _window, cx| {
                                        cx.stop_propagation();
                                        modal.begin_role_drag(&drag_role, event.position, cx);
                                    },
                                ),
                            )
                            .child(icon_slot(
                                ROLE_ICON_SIZE,
                                Icon::new(IconName::DotsSixVertical).weight(Weight::Bold),
                            )),
                    )
                    .into_any_element(),
                )
            }
        }
    }

    pub(super) fn role_row(
        &self,
        role: &Role,
        place: RoleRowPlace,
        kind: RoleRowKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let is_everyone = role.id == self.space_id;
        let leading = self.role_row_leading(role, kind, cx);
        let member_count = self
            .member_count(&role.id, cx)
            .filter(|_count| !is_everyone);
        let menu_role = role.id.clone();
        let open_role = role.id.clone();
        let key_role = role.id.clone();
        let key_modal = cx.weak_entity();
        let icon = if is_everyone {
            icon_slot(
                ROLE_ICON_SIZE,
                Icon::new(IconName::UsersFour).weight(Weight::Fill),
            )
        } else {
            icon_slot(
                ROLE_ICON_SIZE,
                Icon::new(IconName::Shield).weight(Weight::Fill),
            )
            .when_some(role_color(role), |slot, color| slot.text_color(color))
        };
        div()
            .id(SharedString::from(format!("role-row-{}", role.id)))
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .pl(theme_spacing(3.0))
            .map(|row| {
                if place.first {
                    row.rounded_t(px(CARD_INNER_RADIUS))
                } else {
                    row.border_t_1()
                        .border_color(text_colors.primary.opacity(DIVIDER_ALPHA))
                }
            })
            .when(place.last, |row| row.rounded_b(px(CARD_INNER_RADIUS)))
            .hover(move |style| style.bg(text_colors.primary.opacity(HOVER_ALPHA)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_modal, event: &gpui::MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                    cx.emit(SpaceSettingsEvent::RoleMenu {
                        role_id: menu_role.clone(),
                        position: event.position,
                    })
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(LEADING_WIDTH))
                    .children(leading),
            )
            .child(
                div()
                    .id(SharedString::from(format!("role-open-{}", role.id)))
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(BODY_GAP))
                    .py(px(BODY_PADDING_Y))
                    .pl(px(BODY_PADDING_LEFT))
                    .pr(px(BODY_PADDING_RIGHT))
                    .cursor_pointer()
                    .user_select_none()
                    .on_click(cx.listener(move |modal, _event, window, cx| {
                        modal.select_role(Some(open_role.clone()), window, cx)
                    }))
                    .child(icon)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(if is_everyone {
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(t("space:roles.defaultPermissions"))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .min_w_0()
                                    .gap(theme_spacing(1.0))
                                    .children(crate::components::role::role_icon::role_icon(
                                        Some(role),
                                        crate::components::role::role_icon::RoleIconProps {
                                            respect_setting: false,
                                            with_tooltip: false,
                                            ..crate::components::role::role_icon::RoleIconProps::new(
                                                format!("role-list-icon-{}", role.id),
                                                px(TypographyLevel::BodyMd.style().font_size * 1.25),
                                            )
                                        },
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .font_weight(FontWeight::BOLD)
                                            .min_w_0()
                                            .truncate()
                                            .child(
                                                crate::components::role::role_name::RoleName::new(
                                                    format!("role-list-name-{}", role.id),
                                                    role.name.clone(),
                                                    text_colors.primary,
                                                )
                                                .level(TypographyLevel::BodyMd)
                                                .font_weight(FontWeight::BOLD)
                                                .name_style(Some(mutualzz_client::role_name_style(role))),
                                            ),
                                    )
                                    .into_any_element()
                            })
                            .when(is_everyone, |column| {
                                column.child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(text_colors.muted)
                                        .child(t("space:roles.everyoneSubtitle")),
                                )
                            }),
                    )
                    .children(member_count.map(|count| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(text_colors.muted)
                                    .child(count.to_string()),
                            )
                            .child(
                                icon_slot(SMALL_ICON_SIZE, Icon::new(IconName::User))
                                    .opacity(SMALL_ICON_OPACITY),
                            )
                    }))
                    .child(
                        icon_slot(SMALL_ICON_SIZE, Icon::new(IconName::CaretRight))
                            .opacity(SMALL_ICON_OPACITY),
                    )
                    .child(
                        KeyTarget::new(SharedString::from(format!("role-key-{}", role.id)))
                            .on_click(move |_event, window, cx| {
                                let role_id = key_role.clone();
                                let _ = key_modal.update(cx, |modal, cx| {
                                    modal.select_role(Some(role_id), window, cx)
                                });
                            }),
                    ),
            )
            .into_any_element()
    }
}
