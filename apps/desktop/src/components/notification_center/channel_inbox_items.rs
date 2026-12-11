use gpui::{AnyElement, App, FontWeight, ObjectFit, SharedString, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{Message, User};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::notification_center::inbox_parts::{
    InboxAction, InboxCardProps, count_badge, inbox_card, mark_as_read_button,
};
use crate::components::space::space_icon::space_icon;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar, user_avatar_with_badge};
use crate::stores::client_state_store;

const ICON_SIZE: f32 = 32.0;
const GROUP_AVATAR_SIZE: f32 = 36.0;
const PREVIEW_LINES: usize = 3;

pub enum InboxChannelIcon {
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
    Space {
        space_id: String,
        name: String,
        icon_url: Option<String>,
    },
}

pub struct InboxChannelEntry {
    pub channel_id: String,
    pub icon: InboxChannelIcon,
    pub title: String,
    pub subtitle: String,
    pub mention_count: usize,
    pub mark_disabled: bool,
    pub message: Option<Message>,
    pub time: Option<String>,
}

fn channel_icon(icon: InboxChannelIcon, rest: &RestClient, cx: &App) -> AnyElement {
    match icon {
        InboxChannelIcon::Direct { recipient, status } => user_avatar_with_badge(
            recipient.as_deref(),
            rest,
            ICON_SIZE,
            false,
            AvatarBadge {
                member_cosmetics: None,
                member_avatar: None,
                status: &status,
                cut_color: cx.theme().colors.background.solid(),
                show_offline: true,
            },
            cx,
        )
        .into_any_element(),
        InboxChannelIcon::GroupIcon { url, rounded } => div()
            .flex()
            .flex_none()
            .size(px(ICON_SIZE))
            .rounded(px(if rounded { 9999.0 } else { 0.0 }))
            .overflow_hidden()
            .child(
                img(url)
                    .rounded(px(if rounded { 9999.0 } else { 0.0 }))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        InboxChannelIcon::Group { recipients } => {
            dm_group_avatar(&recipients, GROUP_AVATAR_SIZE, rest, cx)
        }
        InboxChannelIcon::Space {
            space_id,
            name,
            icon_url,
        } => space_icon(
            SharedString::from(format!("inbox-space-{space_id}")),
            &name,
            icon_url,
            false,
            ICON_SIZE,
            cx,
        )
        .into_any_element(),
    }
}

fn message_preview_body(
    message: Option<&Message>,
    time: Option<String>,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let Some(message) = message else {
        return div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("common:notifications.noMessagesYet"))
            .into_any_element();
    };
    let author_name = message
        .member
        .as_ref()
        .and_then(|member| member.nickname.clone())
        .filter(|nickname| !nickname.is_empty())
        .or_else(|| {
            message
                .author
                .as_ref()
                .map(|author| author.display_name().to_owned())
        })
        .unwrap_or_default();
    let preview = message
        .content
        .as_deref()
        .zip(client_state_store::get(cx))
        .and_then(|(content, state)| {
            mutualzz_client::inbox::inbox_preview_text(content, state.read(cx))
        });
    let has_preview = preview.is_some();
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.25))
        .child(user_avatar(
            message.author.as_ref(),
            rest,
            ICON_SIZE,
            false,
            cx,
        ))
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
                        .items_baseline()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .font_weight(FontWeight::BOLD)
                                .truncate()
                                .child(author_name),
                        )
                        .children(time.map(|time| {
                            div()
                                .flex_none()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(time)
                        })),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .when(!has_preview, |text| text.text_color(muted))
                        .overflow_hidden()
                        .text_ellipsis()
                        .line_clamp(PREVIEW_LINES)
                        .child(preview.unwrap_or_else(|| {
                            t("common:notifications.sentAttachment").to_owned()
                        })),
                ),
        )
        .into_any_element()
}

pub fn inbox_channel_item(
    entry: InboxChannelEntry,
    rest: &RestClient,
    on_open: InboxAction,
    on_mark: InboxAction,
    title_node: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let InboxChannelEntry {
        channel_id,
        icon,
        title,
        subtitle,
        mention_count,
        mark_disabled,
        message,
        time,
    } = entry;
    let mut actions: Vec<AnyElement> = count_badge(mention_count, cx).into_iter().collect();
    actions.push(mark_as_read_button(
        format!("inbox-mark-{channel_id}"),
        None,
        mark_disabled,
        on_mark,
        cx,
    ));
    inbox_card(
        InboxCardProps {
            id: SharedString::from(format!("inbox-channel-{channel_id}")),
            icon: channel_icon(icon, rest, cx),
            title,
            title_node,
            subtitle: Some(subtitle),
            actions,
            on_open: Some(on_open),
            body: Some(message_preview_body(message.as_ref(), time, rest, cx)),
            flush: false,
        },
        cx,
    )
}
