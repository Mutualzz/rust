use mutualzz_i18n::{t, t_args, t_count};
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_protocol::{
    CodedLink, INVITE_TYPE_FRIEND, RELATIONSHIP_FRIEND, RELATIONSHIP_OUTGOING_REQUEST,
};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::paper::{self, paper};
use crate::components::space::space_icon::space_icon;
use crate::components::user::user_avatar::user_avatar;

const BANNER_HEIGHT: f32 = 72.0;
const BANNER_CDN_SIZE: u32 = 512;
const PREVIEW_WIDTH: f32 = 320.0;
const PREVIEW_RADIUS: f32 = 8.0;
const PREVIEW_ELEVATION_EMBOSSED: i8 = 3;
const FRIEND_AVATAR_SIZE: f32 = 40.0;
const SPACE_ICON_SIZE: f32 = 48.0;

pub type LinkAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct CodedLinkProps {
    pub current_user_id: Option<String>,
    pub relationship_type: Option<u8>,
    pub adding_friend: bool,
    pub on_add_friend: LinkAction,
    pub on_open: LinkAction,
}

pub fn member_count_label(count: u64) -> String {
    t_count("space:roles.memberCount", count as i64, &[])
}

pub fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn ellipsized_bold(text: String) -> impl IntoElement {
    div()
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(text)
}

pub fn coded_link_preview(
    link: &CodedLink,
    rest: &RestClient,
    props: CodedLinkProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if link.invite_type == INVITE_TYPE_FRIEND {
        return friend_preview(link, rest, props, cx);
    }
    space_preview(link, rest, props, window, cx)
}

fn friend_preview(
    link: &CodedLink,
    rest: &RestClient,
    props: CodedLinkProps,
    cx: &App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    let user = link.user.as_ref().or(link.inviter.as_ref());
    let display_name = user
        .map(|user| {
            user.global_name
                .clone()
                .unwrap_or_else(|| user.username.clone())
        })
        .unwrap_or_else(|| t("chat:someone").to_owned());
    let is_self =
        user.is_some_and(|user| props.current_user_id.as_deref() == Some(user.id.as_str()));
    let is_friend = props.relationship_type == Some(RELATIONSHIP_FRIEND);
    let is_pending = props.relationship_type == Some(RELATIONSHIP_OUTGOING_REQUEST);
    let action_label = if is_self {
        t("chat:you")
    } else if is_friend {
        t("auth:invite.friends")
    } else if is_pending {
        t("auth:invite.pending")
    } else {
        t("auth:invite.addFriend")
    };
    let disabled = props.adding_friend || is_self || is_friend || is_pending;
    let on_open = props.on_open.clone();
    let on_add_friend = props.on_add_friend.clone();
    let mut button = Button::new(
        SharedString::from(format!("coded-link-add-{}", link.code)),
        action_label,
        ButtonProps {
            variant: Variant::Solid,
            color: Color::Success.into(),
            size: SizeValue::Size(Size::Sm),
            disabled,
            ..ButtonProps::default()
        },
    );
    if is_friend {
        button = button.start_decorator(Icon::new(IconName::Check));
    }

    paper(
        PaperProps {
            elevation: paper::embossed(PREVIEW_ELEVATION_EMBOSSED, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_center()
    .justify_between()
    .w(px(PREVIEW_WIDTH))
    .rounded(px(PREVIEW_RADIUS))
    .p(theme_spacing(2.0))
    .gap(theme_spacing(2.0))
    .child(
        div()
            .id(SharedString::from(format!("coded-link-open-{}", link.code)))
            .flex()
            .flex_row()
            .flex_1()
            .items_center()
            .gap(theme_spacing(2.0))
            .min_w_0()
            .cursor_pointer()
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                on_open(window, cx);
            })
            .child(user_avatar(user, rest, FRIEND_AVATAR_SIZE, false, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .min_w_0()
                    .child(ellipsized_bold(display_name))
                    .children(user.map(|user| {
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(secondary)
                            .child(format!("@{}", user.username))
                    })),
            ),
    )
    .child(button.on_click(move |_event, window, cx| {
        if !disabled {
            on_add_friend(window, cx);
        }
    }))
    .into_any_element()
}

fn space_preview(
    link: &CodedLink,
    rest: &RestClient,
    props: CodedLinkProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    let inviter_name = link.inviter.as_ref().map(|inviter| {
        inviter
            .global_name
            .clone()
            .unwrap_or_else(|| inviter.username.clone())
    });
    let invite_text = match &inviter_name {
        Some(inviter_name) => t_args("auth:invite.invitedYouToJoin", &[("name", inviter_name)]),
        None => t("auth:invite.spaceInvite"),
    };
    let online = link.approximate_presence_count.filter(|count| *count > 0);
    let members = link.approximate_member_count.filter(|count| *count > 0);
    let online_label = |online: u64| format!("{} {}", group_thousands(online), t("chat:online"));
    let counts = match (online, members) {
        (Some(online), Some(members)) => Some(format!(
            "{} • {}",
            online_label(online),
            member_count_label(members)
        )),
        (Some(online), None) => Some(online_label(online)),
        (None, Some(members)) => Some(member_count_label(members)),
        (None, None) => None,
    };
    let space_name = link
        .space
        .as_ref()
        .map(|space| space.name.clone())
        .unwrap_or_else(|| t("chat:unknownSpace").to_owned());
    let icon_url = link
        .space
        .as_ref()
        .and_then(|space| rest.space_icon_url_for(&space.id, space.icon.as_deref()));
    let banner = link.space.as_ref().and_then(|space| {
        let url =
            rest.space_banner_url_sized(&space.id, space.banner.as_deref(), BANNER_CDN_SIZE)?;
        let color = space
            .banner_color
            .as_deref()
            .and_then(mutualzz_ui_core::parse_color);
        Some(
            div()
                .flex_none()
                .w_full()
                .h(px(BANNER_HEIGHT))
                .when_some(color, |strip, color| strip.bg(color))
                .child(img(url).size_full().object_fit(gpui::ObjectFit::Cover)),
        )
    });
    let channel_suffix = link
        .channel
        .as_ref()
        .and_then(|channel| channel.name.clone())
        .map(|name| {
            channel_name(
                &format!("coded-link-channel-{}", link.code),
                &name,
                ChannelNameLook {
                    level: Some(TypographyLevel::BodyXs),
                    text_color: secondary,
                    hash: true,
                },
                window,
                cx,
            )
        });
    let on_open = props.on_open.clone();

    paper(
        PaperProps {
            elevation: paper::embossed(PREVIEW_ELEVATION_EMBOSSED, 0),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(format!(
        "coded-link-space-{}",
        link.code
    )))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .flex_col()
    .w(px(PREVIEW_WIDTH))
    .rounded(px(PREVIEW_RADIUS))
    .overflow_hidden()
    .cursor_pointer()
    .on_click(move |_event, window, cx| on_open(window, cx))
    .children(banner)
    .child(
        div()
            .flex()
            .flex_col()
            .p(theme_spacing(2.5))
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .child(space_icon(
                        SharedString::from(format!("coded-link-icon-{}", link.code)),
                        &space_name,
                        icon_url,
                        false,
                        SPACE_ICON_SIZE,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(theme_spacing(0.25))
                            .min_w_0()
                            .child(ellipsized_bold(space_name))
                            .children(counts.map(|counts| {
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .child(counts)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .min_w_0()
                    .overflow_hidden()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(secondary)
                    .child(div().flex_none().child(invite_text))
                    .when_some(channel_suffix, |row, channel_suffix| {
                        row.child(div().flex_none().child("\u{a0}"))
                            .child(div().min_w_0().child(channel_suffix))
                    }),
            ),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_format_like_to_locale_string() {
        assert_eq!(group_thousands(1234567), "1,234,567");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(member_count_label(1), "1 Member");
        assert_eq!(member_count_label(1500), "1500 Members");
    }
}
