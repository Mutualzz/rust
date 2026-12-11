use gpui::{App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::dm_channel::DmViewData;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge_without_menu};

const LIST_WIDTH: f32 = 240.0;
const ITEM_MAX_WIDTH: f32 = 224.0;
const ITEM_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 36.0;
const OFFLINE_OPACITY: f32 = 0.5;
const CROWN_SIZE: f32 = 14.0;
const SOFT_TINT_ALPHA: u8 = 10;
const ONLINE_STATUS: &str = "online";
const OFFLINE_STATUS: &str = "offline";

fn dm_group_member_list_item(
    user: &User,
    data: &DmViewData,
    hovered: bool,
    hover_state: Entity<Option<String>>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
    let cut_color = if hovered {
        surface.blend(with_alpha(theme.colors.neutral, SOFT_TINT_ALPHA))
    } else {
        surface
    };
    let status = data
        .statuses
        .get(&user.id)
        .cloned()
        .unwrap_or_else(|| OFFLINE_STATUS.to_owned());
    let is_offline = status == OFFLINE_STATUS;
    let is_owner = data.owner_id.as_deref() == Some(user.id.as_str());
    let warning = theme.colors.warning;
    let hover_id = user.id.clone();

    paper(
        PaperProps {
            variant: if hovered {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("dm-member-{}", user.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .on_mouse_down(gpui::MouseButton::Right, {
        let menu_user = user.clone();
        move |event, window, cx| {
            cx.stop_propagation();
            crate::routes::authenticated::open_user_menu(
                crate::routes::authenticated::UserMenuTarget {
                    user: menu_user.clone(),
                    inside_dms: false,
                    space_member: None,
                },
                event.position,
                window,
                cx,
            );
        }
    })
    .max_w(px(ITEM_MAX_WIDTH))
    .w_full()
    .rounded(px(ITEM_RADIUS))
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.75))
    .p(theme_spacing(1.0))
    .cursor_pointer()
    .when(is_offline && !hovered, |item| item.opacity(OFFLINE_OPACITY))
    .on_hover(move |is_hovered, _window, cx| {
        let is_hovered = *is_hovered;
        let hover_id = hover_id.clone();
        hover_state.update(cx, move |hovered, cx| {
            if is_hovered {
                *hovered = Some(hover_id);
            } else if hovered.as_deref() == Some(hover_id.as_str()) {
                *hovered = None;
            }
            cx.notify();
        });
    })
    .child(user_avatar_with_badge_without_menu(
        Some(user),
        &data.rest,
        AVATAR_SIZE,
        false,
        AvatarBadge {
            member_cosmetics: None,
            member_avatar: None,
            status: &status,
            cut_color,
            show_offline: false,
        },
        cx,
    ))
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .min_w_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .typography(TypographyLevel::LabelSm)
                            .text_color(theme.typography.colors.primary)
                            .child(user.display_name().to_owned()),
                    )
                    .when(is_owner, |row| {
                        row.child(
                            Tooltip::new(
                                SharedString::from(format!("dm-owner-{}", user.id)),
                                crate::components::tooltip::props(t("chat:owner")),
                            )
                            .child(icon_slot(
                                CROWN_SIZE,
                                Icon::new(IconName::CrownSimple)
                                    .weight(Weight::Fill)
                                    .color(warning),
                            )),
                        )
                    }),
            )
            .children(
                crate::components::small_activity_status::small_activity_status(
                    data.summaries.get(&user.id),
                    crate::components::small_activity_status::SmallActivityOptions::default(),
                    &data.rest,
                    cx,
                ),
            ),
    )
}

pub fn dm_group_member_list(
    data: &DmViewData,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let hover_state = window.use_keyed_state("dm-group-member-hovered", cx, |_window, _cx| {
        Option::<String>::None
    });
    let hovered_id = hover_state.read(cx).clone();
    let mut sorted = data.all_recipients.clone();
    sorted
        .sort_by_key(|user| data.statuses.get(&user.id).map(String::as_str) != Some(ONLINE_STATUS));
    let muted = cx.theme().typography.colors.muted;
    let items: Vec<_> = sorted
        .iter()
        .map(|user| {
            dm_group_member_list_item(
                user,
                data,
                hovered_id.as_deref() == Some(user.id.as_str()),
                hover_state.clone(),
                cx,
            )
        })
        .collect();

    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .id("dm-group-member-list")
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .border_t_0()
    .border_r_0()
    .border_b_0()
    .flex_col()
    .flex_none()
    .w(px(LIST_WIDTH))
    .overflow_x_hidden()
    .px(theme_spacing(1.75))
    .py(theme_spacing(1.25))
    .child(div().text_color(muted).child(t_args(
        "chat:groupDm.membersCount",
        &[("value", &data.all_recipients.len())],
    )))
    .child(
        div()
            .id("dm-group-member-items")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(theme_spacing(0.25))
            .children(items),
    )
}
