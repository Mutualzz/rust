use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::typing_emojis::ResolvedTypingEmojis;
use mutualzz_protocol::SpaceMemberPayload;
use mutualzz_ui::{
    ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip, icon_slot, paper,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::cosmetics::cosmetic_nameplate::CosmeticNameplate;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge_without_menu};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::user_typing_trio::{
    DEFAULT_DOT_SIZE, DEFAULT_EMOJI_SIZE, resolved_typing_trio,
};

const ITEM_MAX_WIDTH: f32 = 224.0;
const ITEM_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 36.0;
const OFFLINE_OPACITY: f32 = 0.5;
const CROWN_SIZE: f32 = 14.0;
const TIMEOUT_DATE_FORMAT: &str = "MMM D, YYYY h:mm A";
const SOFT_TINT_ALPHA: u8 = 10;
const UNSTYLED_NAME_COLOR: u32 = 0x99aab5;

pub struct MemberListItemData {
    pub member: SpaceMemberPayload,
    pub roles: super::MemberRoles,
    pub status: Option<String>,
    pub summary: Option<crate::components::presence::ActivitySummary>,
    pub is_owner: bool,
    pub timeout_ends_at: Option<chrono::DateTime<chrono::Utc>>,
    pub pending_rules: bool,
    pub typing: Option<Option<ResolvedTypingEmojis>>,
}

pub fn member_list_item(
    data: MemberListItemData,
    hovered: bool,
    hover_state: Entity<Option<String>>,
    on_open_profile: Option<crate::routes::authenticated::ProfilePopoutOpener>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyElement {
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let cut_color = if hovered {
        surface.blend(with_alpha(theme.colors.neutral, SOFT_TINT_ALPHA))
    } else {
        surface
    };
    let warning = theme.colors.warning;
    let danger = theme.colors.danger;
    let member = data.member;
    let display_name = member
        .nickname
        .clone()
        .or_else(|| {
            member
                .user
                .as_ref()
                .map(|user| user.display_name().to_owned())
        })
        .unwrap_or_else(|| t("chat:deletedUser").to_owned());
    let name_color = data
        .roles
        .highest
        .as_ref()
        .and_then(|role| role.color.as_deref())
        .and_then(mutualzz_ui_core::parse_color)
        .unwrap_or(if hovered {
            theme.typography.colors.primary
        } else {
            gpui::rgb(UNSTYLED_NAME_COLOR).into()
        });
    let name_style = mutualzz_client::with_role_name_style(
        data.roles
            .highest
            .as_ref()
            .map(mutualzz_client::role_name_style),
        member.display_name_style.clone().or_else(|| {
            member
                .user
                .as_ref()
                .and_then(|user| user.display_name_style.clone())
        }),
        data.roles
            .highest
            .as_ref()
            .is_some_and(mutualzz_client::role_overrides_member_style),
    );
    let role_icon = crate::components::role::role_icon::role_icon(
        data.roles.icon.as_ref(),
        crate::components::role::role_icon::RoleIconProps::new(
            format!("member-role-icon-{}", member.user_id),
            px(TypographyLevel::LabelSm.style().font_size * 1.1),
        ),
        cx,
    );
    let name_element = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("member-name-{}", member.user_id)),
            text: &display_name,
            user_id: Some(&member.user_id),
            style: name_style.as_ref(),
            fallback_color: Some(name_color),
        },
        div,
        window,
        cx,
    );
    let typing_trio = data.typing.map(|resolved| {
        resolved_typing_trio(
            SharedString::from(format!("member-typing-{}", member.user_id)),
            resolved.as_ref(),
            DEFAULT_EMOJI_SIZE,
            DEFAULT_DOT_SIZE,
            rest,
            cx,
        )
    });
    let is_offline = data.status.as_deref() == Some("offline");
    let status = data.status.unwrap_or_else(|| "offline".to_owned());
    let hover_id = member.user_id.clone();
    let popout_user = member.user.clone();
    let popout_name = display_name.clone();
    let trigger_id = SharedString::from(format!("member-trigger-{}", member.user_id));

    let row = paper(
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
    .id(SharedString::from(format!("member-{}", member.user_id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .when_some(member.user.clone(), |row, menu_user| {
        let menu_member = crate::routes::authenticated::MenuSpaceMember {
            space_id: member.space_id.clone(),
            nickname: member.nickname.clone(),
            role_ids: member
                .roles
                .iter()
                .flatten()
                .map(|role| role.role_id.clone())
                .collect(),
        };
        row.on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            crate::routes::authenticated::open_user_menu(
                crate::routes::authenticated::UserMenuTarget {
                    user: menu_user.clone(),
                    inside_dms: false,
                    space_member: Some(menu_member.clone()),
                },
                event.position,
                window,
                cx,
            );
        })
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
    .relative()
    .child(CosmeticNameplate {
        user_cosmetics: member
            .user
            .as_ref()
            .and_then(|user| user.equipped_cosmetics.clone()),
        member_cosmetics: member.equipped_cosmetics.clone(),
        spec_override: None,
        hovered,
        active: false,
        radius: ITEM_RADIUS,
        rest: rest.clone(),
    })
    .child(user_avatar_with_badge_without_menu(
        member.user.as_ref(),
        rest,
        AVATAR_SIZE,
        false,
        AvatarBadge {
            member_cosmetics: member.equipped_cosmetics.as_ref(),
            member_avatar: member.avatar.as_deref().filter(|avatar| !avatar.is_empty()),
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
            .gap(theme_spacing(0.35))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.75))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(theme_spacing(0.5))
                            .child(
                                div()
                                    .flex_initial()
                                    .min_w_0()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .typography(TypographyLevel::LabelSm)
                                    .name_clip_room(TypographyLevel::LabelSm)
                                    .text_color(name_color)
                                    .child(name_element),
                            )
                            .children(role_icon)
                            .children(typing_trio),
                    )
                    .when(data.is_owner, |row| {
                        row.child(
                            Tooltip::new(
                                SharedString::from(format!("owner-{}", member.user_id)),
                                crate::components::tooltip::props(t("chat:owner")),
                            )
                            .child(icon_slot(
                                CROWN_SIZE,
                                Icon::new(IconName::CrownSimple)
                                    .weight(Weight::Fill)
                                    .color(warning),
                            )),
                        )
                    })
                    .children(data.timeout_ends_at.map(|ends_at| {
                        let date = mutualzz_client::date_format::format_date(
                            TIMEOUT_DATE_FORMAT,
                            &ends_at.with_timezone(&chrono::Local),
                        );
                        Tooltip::new(
                            SharedString::from(format!("timeout-{}", member.user_id)),
                            crate::components::tooltip::props(t_args(
                                "space:moderation.timedOutUntil",
                                &[("date", &date)],
                            )),
                        )
                        .child(icon_slot(
                            CROWN_SIZE,
                            Icon::new(IconName::Timer)
                                .weight(Weight::Fill)
                                .color(danger),
                        ))
                    }))
                    .when(data.pending_rules, |row| {
                        row.child(
                            Tooltip::new(
                                SharedString::from(format!("pending-rules-{}", member.user_id)),
                                crate::components::tooltip::props(t(
                                    "space:moderation.pendingRules",
                                )),
                            )
                            .child(icon_slot(
                                CROWN_SIZE,
                                Icon::new(IconName::Scroll)
                                    .weight(Weight::Fill)
                                    .color(warning),
                            )),
                        )
                    }),
            )
            .children(
                crate::components::small_activity_status::small_activity_status(
                    data.summary.as_ref(),
                    crate::components::small_activity_status::SmallActivityOptions::default(),
                    rest,
                    cx,
                ),
            ),
    );
    match (on_open_profile, popout_user) {
        (Some(on_open), Some(user)) => crate::components::profile::trigger::profile_trigger(
            trigger_id,
            crate::components::profile::trigger::PopoverPlacement::Left,
            row,
            Rc::new(move |anchor, placement, window, cx| {
                on_open(
                    user.clone(),
                    Some(popout_name.clone()),
                    anchor,
                    placement,
                    window,
                    cx,
                )
            }),
        ),
        _ => row.into_any_element(),
    }
}
