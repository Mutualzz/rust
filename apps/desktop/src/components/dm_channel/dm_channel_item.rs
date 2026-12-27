use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, paper};
use mutualzz_ui_core::{ColorValue, TypographyLevel, theme_spacing, with_alpha};

use crate::components::cosmetics::cosmetic_nameplate::CosmeticNameplate;
use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::small_activity_status::small_activity_status;
use crate::components::unread_indicator::unread_indicator;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge_without_menu};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::user_typing_trio::{
    DEFAULT_DOT_SIZE, DEFAULT_EMOJI_SIZE, resolved_typing_trio,
};
use mutualzz_client::typing_emojis::ResolvedTypingEmojis;

pub const DM_AVATAR_SIZE: f32 = 40.0;
const GROUP_AVATAR_SIZE: f32 = 36.0;
const ITEM_RADIUS: f32 = 6.0;
const SOFT_TINT_ALPHA: u8 = 10;
const MUTED_OPACITY: f32 = 0.6;
const MUTED_ICON_SIZE: f32 = 14.0;
const BLOCKED_ICON_SIZE: f32 = 16.0;
const EMPHASIZED_WEIGHT: f32 = 700.0;
const REGULAR_WEIGHT: f32 = 600.0;

pub enum DmAvatar {
    Direct {
        recipient: Option<Box<User>>,
        status: String,
    },
    GroupIcon {
        url: String,
        rounded: bool,
    },
    Group {
        recipients: Vec<User>,
    },
}

pub enum DmPreview {
    Text(String),
    Status(crate::components::presence::ActivitySummary),
}

pub struct DmChannelEntry {
    pub id: String,
    pub title: String,
    pub avatar: DmAvatar,
    pub preview: Option<DmPreview>,
    pub is_unread: bool,
    pub mention_count: u32,
    pub notification_muted: bool,
    pub blocked: bool,
    pub active: bool,
    pub typing: Option<Option<ResolvedTypingEmojis>>,
}

pub type DmClickHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

fn avatar_element(
    avatar: DmAvatar,
    cut_color: gpui::Hsla,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    match avatar {
        DmAvatar::Direct { recipient, status } => user_avatar_with_badge_without_menu(
            recipient.as_deref(),
            rest,
            DM_AVATAR_SIZE,
            false,
            AvatarBadge {
                member_cosmetics: None,
                member_avatar: None,
                status: &status,
                cut_color,
                show_offline: true,
            },
            cx,
        )
        .into_any_element(),
        DmAvatar::GroupIcon { url, rounded } => div()
            .flex()
            .flex_none()
            .size(px(DM_AVATAR_SIZE))
            .rounded(px(if rounded { 9999.0 } else { 0.0 }))
            .overflow_hidden()
            .child(
                img(url)
                    .rounded(px(if rounded { 9999.0 } else { 0.0 }))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        DmAvatar::Group { recipients } => dm_group_avatar(&recipients, GROUP_AVATAR_SIZE, rest, cx),
    }
}

pub fn dm_channel_item(
    entry: DmChannelEntry,
    rest: &RestClient,
    on_open: DmClickHandler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let text_colors = theme.typography.colors;
    let surface = theme.colors.surface.solid();
    let cut_color = if entry.active {
        surface.blend(with_alpha(text_colors.primary, SOFT_TINT_ALPHA))
    } else {
        surface
    };
    let channel_id = entry.id.clone();
    let active = entry.active;
    let group_menu = !matches!(entry.avatar, DmAvatar::Direct { .. });
    let hover_state = window.use_keyed_state(
        SharedString::from(format!("dm-hover-{}", entry.id)),
        cx,
        |_window, _cx| false,
    );
    let hovered = *hover_state.read(cx);
    let nameplate = match &entry.avatar {
        DmAvatar::Direct {
            recipient: Some(recipient),
            ..
        } => Some(CosmeticNameplate {
            user_cosmetics: recipient.equipped_cosmetics.clone(),
            member_cosmetics: None,
            spec_override: None,
            hovered,
            active,
            radius: ITEM_RADIUS,
            rest: rest.clone(),
        }),
        _ => None,
    };
    let direct_recipient = match &entry.avatar {
        DmAvatar::Direct {
            recipient: Some(recipient),
            ..
        } => Some(recipient.as_ref().clone()),
        _ => None,
    };
    let title_element = match &entry.avatar {
        DmAvatar::Direct {
            recipient: Some(recipient),
            ..
        } => user_display_name(
            UserDisplayNameProps {
                id: SharedString::from(format!("dm-title-{}", entry.id)),
                text: &entry.title,
                user_id: Some(&recipient.id),
                style: recipient.display_name_style.as_ref(),
                fallback_color: None,
            },
            div,
            window,
            cx,
        ),
        _ => entry.title.clone().into_any_element(),
    };

    let typing_trio = entry.typing.map(|resolved| {
        resolved_typing_trio(
            SharedString::from(format!("dm-typing-{}", entry.id)),
            resolved.as_ref(),
            DEFAULT_EMOJI_SIZE,
            DEFAULT_DOT_SIZE,
            rest,
            cx,
        )
    });
    let preview = entry.preview.and_then(|preview| match preview {
        DmPreview::Text(text) => Some(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.muted)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
                .into_any_element(),
        ),
        DmPreview::Status(summary) => small_activity_status(
            Some(&summary),
            crate::components::small_activity_status::SmallActivityOptions {
                show_status: true,
                ..Default::default()
            },
            rest,
            cx,
        ),
    });

    paper(
        PaperProps {
            variant: if active {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            color: if active {
                ColorValue::Custom(text_colors.primary)
            } else {
                PaperProps::default().color
            },
            surface_role: (active && mutualzz_ui::has_wallpaper()).then_some(
                mutualzz_ui_core::SurfaceRole::Wallpaper(
                    mutualzz_ui_core::WallpaperSurfaceRole::Card,
                ),
            ),
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("dm-{}", entry.id)))
    .transition_properties(
        &[
            gpui::TransitionProperty::Background,
            gpui::TransitionProperty::Opacity,
        ],
        std::time::Duration::from_millis(120),
        gpui::css_ease,
    )
    .when(
        entry.blocked || (entry.notification_muted && !active),
        |item| item.opacity(MUTED_OPACITY),
    )
    .when(group_menu, |item| {
        let channel_id = entry.id.clone();
        item.on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            crate::routes::authenticated::open_group_dm_menu(
                channel_id.clone(),
                event.position,
                window,
                cx,
            );
        })
    })
    .when_some(direct_recipient, |item, menu_user| {
        item.on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            crate::routes::authenticated::open_user_menu(
                crate::routes::authenticated::UserMenuTarget {
                    user: menu_user.clone(),
                    inside_dms: true,
                    space_member: None,
                },
                event.position,
                window,
                cx,
            );
        })
    })
    .on_hover(move |is_hovered, _window, cx| {
        let is_hovered = *is_hovered;
        hover_state.update(cx, |hovered, cx| {
            *hovered = is_hovered;
            cx.notify();
        });
    })
    .relative()
    .children(nameplate)
    .w_full()
    .flex_row()
    .rounded(px(ITEM_RADIUS))
    .px(theme_spacing(1.5))
    .py(theme_spacing(0.75))
    .items_center()
    .gap(theme_spacing(1.25))
    .cursor_pointer()
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.25))
            .flex_1()
            .min_w_0()
            .child(avatar_element(entry.avatar, cut_color, rest, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.5))
                            .min_w_0()
                            .child(
                                div()
                                    .flex_initial()
                                    .min_w_0()
                                    .typography(TypographyLevel::LabelSm)
                                    .name_clip_room(TypographyLevel::LabelSm)
                                    .text_color(text_colors.secondary)
                                    .font_weight(FontWeight(if entry.is_unread || active {
                                        EMPHASIZED_WEIGHT
                                    } else {
                                        REGULAR_WEIGHT
                                    }))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(title_element),
                            )
                            .children(typing_trio),
                    )
                    .children(preview),
            ),
    )
    .when(!active && entry.notification_muted, |item| {
        item.child(
            div().flex().flex_none().child(
                Icon::new(IconName::BellSlash)
                    .weight(Weight::Fill)
                    .size(px(MUTED_ICON_SIZE)),
            ),
        )
    })
    .when(!active && !entry.notification_muted, |item| {
        item.children(unread_indicator(entry.mention_count, entry.is_unread, cx))
    })
    .when(entry.blocked, |item| {
        item.child(
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("dm-blocked-{}", entry.id)),
                crate::components::tooltip::props(t("chat:blocked")),
            )
            .child(mutualzz_ui::icon_slot(
                BLOCKED_ICON_SIZE,
                Icon::new(IconName::ChatCircleSlash),
            )),
        )
    })
    .on_click(move |_event, window, cx| {
        if active {
            return;
        }
        on_open(&channel_id, window, cx);
    })
}
