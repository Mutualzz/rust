use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, ObjectFit, SharedString, Stateful, Window,
    accesskit::Role, div, img, prelude::*, px,
};
use mutualzz_client::quick_switcher::{QuickSwitcherResult, UserRelation, UserResult};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::{Channel, User};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{ChannelNameLook, channel_name, channel_name_plain};
use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::unread_indicator::unread_indicator;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge_without_menu};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};

const AVATAR_SIZE: f32 = 36.0;
const CHANNEL_ICON_SIZE: f32 = 18.0;
const ROW_RADIUS: f32 = 10.0;
const TILE_ALPHA: u8 = 8;
const SELECTED_ALPHA: u8 = 10;
const ROUND: f32 = 9999.0;

pub struct QuickSwitcherRow {
    result: QuickSwitcherResult,
    name: String,
    subtitle: Option<String>,
    status: String,
    group_members: Vec<User>,
    is_unread: bool,
    mention_count: u32,
}

fn relation_label(result: &UserResult) -> Option<String> {
    match result.relation {
        UserRelation::None => None,
        UserRelation::Mutual => Some(t_count(
            "common:quickSwitcher.mutualSpaces",
            result.mutual_spaces as i64,
            &[],
        )),
        UserRelation::Friend => Some(t("common:quickSwitcher.relations.friend")),
        UserRelation::Pending => Some(t("common:quickSwitcher.relations.pending")),
    }
}

fn group_avatar(channel: &Channel, members: &[User], rest: &RestClient, cx: &App) -> AnyElement {
    let Some(url) = rest.channel_icon_url(channel) else {
        return dm_group_avatar(members, AVATAR_SIZE, rest, cx);
    };
    let radius = px(if channel.has_rounded_icon() {
        ROUND
    } else {
        0.0
    });
    div()
        .flex()
        .flex_none()
        .size(px(AVATAR_SIZE))
        .child(
            img(url)
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover),
        )
        .into_any_element()
}

fn channel_tile(channel: &Channel, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(AVATAR_SIZE))
        .rounded(px(ROW_RADIUS))
        .bg(with_alpha(cx.theme().typography.colors.primary, TILE_ALPHA))
        .children(channel_entity_icon(channel, CHANNEL_ICON_SIZE, cx))
        .into_any_element()
}

impl QuickSwitcherRow {
    pub fn new(result: QuickSwitcherResult, state: &ClientState) -> Self {
        let channel = result
            .channel_id()
            .and_then(|channel_id| state.channels.get(channel_id));
        let unread = channel
            .map(|channel| state.channel_unread(channel))
            .unwrap_or_default();
        let is_unread = channel.is_some_and(|channel| state.channel_is_unread(channel));
        let (name, subtitle, status, group_members) = match &result {
            QuickSwitcherResult::User(result) => {
                let handle = format!("@{}", result.user.username);
                let subtitle = match &result.nickname {
                    Some(nickname) => format!("{nickname} · {handle}"),
                    None => handle,
                };
                (
                    result.user.display_name().to_owned(),
                    Some(subtitle),
                    state.presence_status_for_user(&result.user.id).to_owned(),
                    Vec::new(),
                )
            }
            QuickSwitcherResult::Channel(channel) => {
                let own_id = state.current_user.as_ref().map(|user| user.id.as_str());
                let members = channel
                    .recipients
                    .iter()
                    .flatten()
                    .filter(|user| Some(user.id.as_str()) != own_id)
                    .map(|user| state.users.get(&user.id).unwrap_or(user).clone())
                    .collect();
                let subtitle = match channel.space_id.as_deref() {
                    Some(space_id) => state
                        .spaces
                        .iter()
                        .find(|space| space.id == space_id)
                        .map(|space| space.name.clone()),
                    None => Some(t("common:quickSwitcher.groupDm")),
                };
                (
                    state
                        .channel_searchable_name(channel)
                        .map(|name| channel_name_plain(&name))
                        .unwrap_or_else(|| t("common:quickSwitcher.unknown")),
                    subtitle,
                    String::new(),
                    members,
                )
            }
        };
        Self {
            result,
            name,
            subtitle,
            status,
            group_members,
            is_unread,
            mention_count: unread.display_mention_count,
        }
    }

    pub fn render(
        self,
        selected: bool,
        card_color: Hsla,
        rest: &RestClient,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let text_colors = cx.theme().typography.colors;
        let highlight = with_alpha(text_colors.primary, SELECTED_ALPHA);
        let cut_color = if selected {
            card_color.blend(highlight)
        } else {
            card_color
        };
        let icon = match &self.result {
            QuickSwitcherResult::User(result) => user_avatar_with_badge_without_menu(
                Some(&result.user),
                rest,
                AVATAR_SIZE,
                false,
                AvatarBadge {
                    member_cosmetics: None,
                    member_avatar: None,
                    status: &self.status,
                    cut_color,
                    show_offline: true,
                },
                cx,
            )
            .into_any_element(),
            QuickSwitcherResult::Channel(channel) if channel.space_id.is_none() => {
                group_avatar(channel, &self.group_members, rest, cx)
            }
            QuickSwitcherResult::Channel(channel) => channel_tile(channel, cx),
        };
        let name = match &self.result {
            QuickSwitcherResult::User(result) => user_display_name(
                UserDisplayNameProps {
                    id: SharedString::from(format!("quick-switcher-name-{}", result.user.id)),
                    text: &self.name,
                    user_id: Some(&result.user.id),
                    style: result.user.display_name_style.as_ref(),
                    fallback_color: None,
                },
                div,
                window,
                cx,
            ),
            QuickSwitcherResult::Channel(channel) if channel.space_id.is_some() => channel_name(
                &format!("quick-switcher-channel-{}", channel.id),
                channel.name.as_deref().unwrap_or_default(),
                ChannelNameLook {
                    level: None,
                    text_color: cx.theme().typography.colors.primary,
                    hash: false,
                },
                window,
                cx,
            ),
            QuickSwitcherResult::Channel(_) => self.name.clone().into_any_element(),
        };
        let relation = match &self.result {
            QuickSwitcherResult::User(result) => relation_label(result),
            QuickSwitcherResult::Channel(_) => None,
        };

        div()
            .id(SharedString::from(format!(
                "quick-switcher-{}",
                self.result.id()
            )))
            .role(Role::ListBoxOption)
            .aria_label(self.name)
            .aria_selected(selected)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(theme_spacing(1.5))
            .px(theme_spacing(1.5))
            .py(theme_spacing(1.0))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .user_select_none()
            .when(selected, |row| row.bg(highlight))
            .child(icon)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .name_clip_room(TypographyLevel::BodySm)
                            .font_weight(if self.is_unread {
                                FontWeight::BOLD
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(name),
                    )
                    .children(self.subtitle.map(|subtitle| {
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(text_colors.muted)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(subtitle)
                    })),
            )
            .children(relation.map(|relation| {
                div()
                    .flex_none()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.muted)
                    .whitespace_nowrap()
                    .child(relation)
            }))
            .children(unread_indicator(self.mention_count, self.is_unread, cx))
    }
}
