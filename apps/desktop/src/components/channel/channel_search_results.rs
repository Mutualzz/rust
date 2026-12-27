use mutualzz_i18n::{t, t_args, t_count};
use std::rc::Rc;

use gpui::{AnyElement, App, Context, FontWeight, SharedString, Window, div, prelude::*, px, rgba};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::message_search::{
    SearchModifier, is_message_search_query_ready, parse_message_search_query,
    set_message_search_modifier, toggle_message_search_has_filter,
};
use mutualzz_protocol::{ChannelType, Message};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing, with_alpha,
};

use super::channel_search_panel::{ChannelSearch, FiltersAnchor};
use super::message_search_filters::has_filter_text;
use crate::components::channel::channel_icon::{
    channel_icon, channel_icon_or_glyph, stored_channel_custom_icon,
};
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::paper::{self, paper};
use crate::components::trigger_bounds::track_trigger_bounds;

pub const SEARCH_PANEL_WIDTH: f32 = 480.0;
const HEADER_PADDING_TOP: f32 = 3.5;
const HEADER_PADDING_X: f32 = 3.0;
const HEADER_PADDING_BOTTOM: f32 = 2.5;
const DIVIDER_COLOR: u32 = 0xFFFF_FF0F;
const HEADER_ICON_SIZE: f32 = 16.0;
const HEADER_ICON_SEARCHING_OPACITY: f32 = 0.7;
const HEADER_ICON_IDLE_OPACITY: f32 = 0.45;
const BUTTON_ICON_SIZE: f32 = 14.0;
const PILL_GAP: f32 = 1.5;
const PILL_HEIGHT: f32 = 26.0;
const PILL_PADDING_LEFT: f32 = 2.5;
const PILL_PADDING_RIGHT: f32 = 1.0;
const PILL_RADIUS: f32 = 13.0;
const PILL_BACKGROUND_ALPHA: u8 = 14;
const PILL_BORDER_ALPHA: u8 = 32;
const PILL_REMOVE_SIZE: f32 = 18.0;
const PILL_REMOVE_ICON_SIZE: f32 = 11.0;
const PILL_REMOVE_HOVER: u32 = 0xFFFF_FF14;
const LIST_PADDING_TOP: f32 = 2.0;
const LIST_PADDING_X: f32 = 3.5;
const LIST_PADDING_BOTTOM: f32 = 4.0;
const LIST_GAP: f32 = 2.5;
const EMPTY_ICON_SIZE: f32 = 28.0;
const EMPTY_ICON_OPACITY: f32 = 0.35;
const GROUP_HEADER_GAP: f32 = 2.0;
const GROUP_HEADER_PADDING_Y: f32 = 1.5;
const GROUP_HEADER_PADDING_X: f32 = 2.5;
const GROUP_HEADER_RADIUS: f32 = 6.0;
const GROUP_HEADER_BACKGROUND: u32 = 0xFFFF_FF0A;
const GROUP_HEADER_BORDER_ALPHA: u8 = 8;
const GROUP_HASH_SIZE: f32 = 14.0;
const GROUP_HASH_OPACITY: f32 = 0.7;
const GROUP_FOLDER_SIZE: f32 = 13.0;
const GROUP_FOLDER_OPACITY: f32 = 0.55;

struct FilterPill {
    key: String,
    label: String,
    next_query: String,
}

struct ChannelGroup {
    channel_id: String,
    channel_name: String,
    category_name: Option<String>,
    messages: Vec<Message>,
}

fn group_messages_by_channel(messages: Vec<Message>) -> Vec<ChannelGroup> {
    let mut groups: Vec<ChannelGroup> = Vec::new();
    for message in messages {
        if let Some(group) = groups
            .iter_mut()
            .find(|group| group.channel_id == message.channel_id)
        {
            group.messages.push(message);
            continue;
        }
        let channel = message.channel.as_ref();
        groups.push(ChannelGroup {
            channel_id: message.channel_id.clone(),
            channel_name: channel
                .and_then(|channel| channel.name.clone())
                .unwrap_or_else(|| message.channel_id.clone()),
            category_name: channel
                .and_then(|channel| channel.parent.as_ref())
                .and_then(|parent| parent.name.clone()),
            messages: vec![message],
        });
    }
    groups
}

impl ChannelSearch {
    fn display_name_for_username(&self, username: &str, cx: &App) -> String {
        let state = self.client_state.read(cx);
        let lower = username.to_lowercase();
        if let Some(space_id) = &self.space_id
            && let Some((user, nickname)) = state
                .known_space_member_users(space_id)
                .into_iter()
                .find(|(user, _nickname)| user.username.to_lowercase() == lower)
        {
            return nickname
                .map(str::to_owned)
                .unwrap_or_else(|| user.display_name().to_owned());
        }
        if let Some(user) = state
            .channels
            .get(&self.channel_id)
            .and_then(|channel| channel.recipients.as_ref())
            .and_then(|recipients| {
                recipients
                    .iter()
                    .find(|user| user.username.to_lowercase() == lower)
            })
        {
            return user.display_name().to_owned();
        }
        state
            .users
            .values()
            .find(|user| user.username.to_lowercase() == lower)
            .map(|user| user.display_name().to_owned())
            .unwrap_or_else(|| username.to_owned())
    }

    fn filter_pills(&self, query: &str, cx: &App) -> Vec<FilterPill> {
        let parsed = parse_message_search_query(query);
        let mut pills = Vec::new();
        let remove = |modifier| set_message_search_modifier(query, modifier, None);
        if let Some(from) = &parsed.from {
            pills.push(FilterPill {
                key: "from".to_owned(),
                label: if from.to_lowercase() == "me" {
                    t("chat:search.activeFromMe").to_owned()
                } else {
                    t_args(
                        "chat:search.activeFromUser",
                        &[("user", &(self.display_name_for_username(from, cx)))],
                    )
                },
                next_query: remove(SearchModifier::From),
            });
        }
        if let Some(in_channel) = &parsed.in_channel {
            pills.push(FilterPill {
                key: "in".to_owned(),
                label: t_args("chat:search.activeInChannel", &[("channel", &in_channel)]),
                next_query: remove(SearchModifier::In),
            });
        }
        if let Some(mentions) = &parsed.mentions {
            pills.push(FilterPill {
                key: "mentions".to_owned(),
                label: if mentions.to_lowercase() == "me" {
                    t("chat:search.filterMentionsMe").to_owned()
                } else {
                    t_args(
                        "chat:search.activeMentionsUser",
                        &[("user", &(self.display_name_for_username(mentions, cx)))],
                    )
                },
                next_query: remove(SearchModifier::Mentions),
            });
        }
        for filter in &parsed.has {
            pills.push(FilterPill {
                key: format!("has-{filter}"),
                label: has_filter_text(filter).to_owned(),
                next_query: toggle_message_search_has_filter(query, filter),
            });
        }
        if parsed.pinned == Some(true) {
            pills.push(FilterPill {
                key: "pinned".to_owned(),
                label: t("chat:search.filterPinned").to_owned(),
                next_query: remove(SearchModifier::Pinned),
            });
        }
        if let Some(before) = &parsed.before {
            pills.push(FilterPill {
                key: "before".to_owned(),
                label: t_args("chat:search.activeBefore", &[("date", &before)]),
                next_query: remove(SearchModifier::Before),
            });
        }
        if let Some(after) = &parsed.after {
            pills.push(FilterPill {
                key: "after".to_owned(),
                label: t_args("chat:search.activeAfter", &[("date", &after)]),
                next_query: remove(SearchModifier::After),
            });
        }
        pills
    }

    fn active_filters(&self, query: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pills = self.filter_pills(query, cx);
        if pills.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let accent = theme.colors.primary;
        let muted = theme.typography.colors.muted;
        let primary = theme.typography.colors.primary;
        let elements: Vec<AnyElement> = pills
            .into_iter()
            .map(|pill| {
                let next_query = pill.next_query;
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(theme_spacing(0.5))
                    .h(px(PILL_HEIGHT))
                    .pl(theme_spacing(PILL_PADDING_LEFT))
                    .pr(theme_spacing(PILL_PADDING_RIGHT))
                    .rounded(px(PILL_RADIUS))
                    .bg(with_alpha(accent, PILL_BACKGROUND_ALPHA))
                    .border_1()
                    .border_color(with_alpha(accent, PILL_BORDER_ALPHA))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(accent)
                            .line_height(gpui::relative(1.0))
                            .child(pill.label),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "search-pill-remove-{}",
                                pill.key
                            )))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label(t("chat:search.removeFilter"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(PILL_REMOVE_SIZE))
                            .rounded_full()
                            .cursor_pointer()
                            .text_color(muted)
                            .hover(move |style| {
                                style.text_color(primary).bg(rgba(PILL_REMOVE_HOVER))
                            })
                            .on_click(cx.listener(move |search, _event, window, cx| {
                                search.commit_filter_change(next_query.clone(), window, cx);
                            }))
                            .child(icon_slot(
                                PILL_REMOVE_ICON_SIZE,
                                Icon::new(IconName::X).weight(Weight::Bold),
                            )),
                    )
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .flex_none()
                .gap(theme_spacing(PILL_GAP))
                .px(theme_spacing(2.0))
                .pb(theme_spacing(1.25))
                .children(elements)
                .into_any_element(),
        )
    }

    fn results_header(
        &mut self,
        title: String,
        query: &str,
        show_sort: bool,
        is_searching: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filters_button = Button::new(
            "search-results-filters",
            t("chat:search.filters"),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Solid,
                color: Color::Neutral.into(),
                ..ButtonProps::default()
            },
        )
        .start_decorator(
            Icon::new(IconName::FunnelSimple)
                .weight(Weight::Bold)
                .size(px(BUTTON_ICON_SIZE)),
        )
        .on_click(cx.listener(|search, _event, window, cx| {
            if search.filters == Some(FiltersAnchor::Results) {
                search.close_filters(window, cx);
            } else {
                search.open_filters(FiltersAnchor::Results, cx);
            }
        }));
        let sort_label = if self.sort_oldest {
            t("chat:search.sortOldest")
        } else {
            t("chat:search.sortNewest")
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .pt(theme_spacing(HEADER_PADDING_TOP))
            .px(theme_spacing(HEADER_PADDING_X))
            .pb(theme_spacing(HEADER_PADDING_BOTTOM))
            .border_b_1()
            .border_color(rgba(DIVIDER_COLOR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .min_w_0()
                            .child(
                                icon_slot(
                                    HEADER_ICON_SIZE,
                                    Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold),
                                )
                                .flex_none()
                                .opacity(if is_searching {
                                    HEADER_ICON_SEARCHING_OPACITY
                                } else {
                                    HEADER_ICON_IDLE_OPACITY
                                }),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(track_trigger_bounds(
                                &self.filters_button_bounds,
                                filters_button,
                            ))
                            .when(show_sort, |row| {
                                row.child(
                                    Button::new(
                                        "search-results-sort",
                                        sort_label,
                                        ButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Solid,
                                            color: Color::Neutral.into(),
                                            ..ButtonProps::default()
                                        },
                                    )
                                    .start_decorator(
                                        Icon::new(IconName::SortAscending)
                                            .weight(Weight::Bold)
                                            .size(px(BUTTON_ICON_SIZE)),
                                    )
                                    .on_click(cx.listener(
                                        |search, _event, _window, cx| {
                                            search.sort_oldest = !search.sort_oldest;
                                            search
                                                .results_scroll
                                                .set_offset(gpui::point(px(0.0), px(0.0)));
                                            cx.notify();
                                        },
                                    )),
                                )
                            }),
                    ),
            )
            .children(self.active_filters(query, cx))
            .into_any_element()
    }

    fn select_result(
        &mut self,
        channel_id: String,
        message_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset(window, cx);
        let _ = self.chat_view.update(cx, |chat, cx| {
            chat.open_search_result(&channel_id, message_id, window, cx)
        });
    }

    pub fn results_element(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let query = self.query.trim().to_owned();
        let ready = is_message_search_query_ready(&query);
        let (mut data, is_searching) = self.results(cx);
        if self.sort_oldest {
            data.reverse();
        }
        let count = data.len();
        let title = if !ready {
            t(if self.space_id.is_some() {
                "chat:search.hintFilters"
            } else {
                "chat:search.hintConversationFilters"
            })
        } else if is_searching {
            t("chat:search.searching").to_owned()
        } else if count == 1 {
            "1 Result".to_owned()
        } else {
            t_count("chat:search.resultsTitle", (count) as i64, &[])
        };
        let header = self.results_header(
            title,
            &query,
            ready && count > 0 && !is_searching,
            is_searching,
            cx,
        );
        let weak = cx.weak_entity();
        let on_select: crate::routes::authenticated::SearchSelect =
            Rc::new(move |channel_id, message_id, window, cx| {
                let _ = weak.update(cx, |search, cx| {
                    search.select_result(channel_id, message_id, window, cx)
                });
            });
        let space_id = self.space_id.clone();
        let muted = theme.typography.colors.muted;
        let mut list_children: Vec<AnyElement> = Vec::new();
        if ready && !is_searching && count == 0 {
            list_children.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .py(theme_spacing(5.0))
                    .gap(theme_spacing(1.0))
                    .child(
                        icon_slot(
                            EMPTY_ICON_SIZE,
                            Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold),
                        )
                        .opacity(EMPTY_ICON_OPACITY),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .text_center()
                            .child(t("chat:search.empty")),
                    )
                    .into_any_element(),
            );
        }
        let chat_view = self.chat_view.clone();
        if space_id.is_some() {
            for group in group_messages_by_channel(data) {
                let rows = chat_view
                    .update(cx, |chat, cx| {
                        chat.search_result_rows(
                            space_id.as_deref(),
                            &group.messages,
                            on_select.clone(),
                            window,
                            cx,
                        )
                    })
                    .unwrap_or_default();
                let primary_text = cx.theme().typography.colors.primary;
                let (group_icon, category_icon) = {
                    let channels = &self.client_state.read(cx).channels;
                    let channel = channels.get(&group.channel_id);
                    let category = channel
                        .and_then(|channel| channel.parent_id.as_ref())
                        .and_then(|parent_id| channels.get(parent_id))
                        .filter(|parent| parent.channel_type == ChannelType::Category);
                    let channel = channel.filter(|channel| !channel.is_thread());
                    let glyph = channel.map_or(ChannelType::Text, |channel| channel.channel_type);
                    (
                        channel_icon_or_glyph(
                            channel
                                .and_then(|channel| stored_channel_custom_icon(channel, cx))
                                .as_ref(),
                            channel_icon(glyph).map(|icon| icon.weight(Weight::Bold)),
                            GROUP_HASH_SIZE,
                        ),
                        channel_icon_or_glyph(
                            category
                                .and_then(|category| stored_channel_custom_icon(category, cx))
                                .as_ref(),
                            channel_icon(ChannelType::Category),
                            GROUP_FOLDER_SIZE,
                        ),
                    )
                };
                let channel_name_element = channel_name(
                    &format!("search-group-channel-{}", group.channel_id),
                    &group.channel_name,
                    ChannelNameLook {
                        level: Some(TypographyLevel::LabelSm),
                        text_color: primary_text,
                        hash: false,
                    },
                    window,
                    cx,
                );
                let category_element = match group.category_name.as_deref() {
                    Some(category_name) => channel_name(
                        &format!("search-group-category-{}", group.channel_id),
                        category_name,
                        ChannelNameLook {
                            level: Some(TypographyLevel::BodyXs),
                            text_color: muted,
                            hash: false,
                        },
                        window,
                        cx,
                    ),
                    None => div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t("chat:search.textChannels"))
                        .into_any_element(),
                };
                list_children.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(theme_spacing(GROUP_HEADER_GAP))
                                .py(theme_spacing(GROUP_HEADER_PADDING_Y))
                                .px(theme_spacing(GROUP_HEADER_PADDING_X))
                                .rounded(px(GROUP_HEADER_RADIUS))
                                .bg(rgba(GROUP_HEADER_BACKGROUND))
                                .border_1()
                                .border_color(with_alpha(
                                    theme.colors.neutral,
                                    GROUP_HEADER_BORDER_ALPHA,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(theme_spacing(0.5))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_none()
                                                .opacity(GROUP_HASH_OPACITY)
                                                .children(group_icon),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .font_weight(FontWeight::BOLD)
                                                .child(channel_name_element),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_none()
                                        .items_center()
                                        .gap(theme_spacing(0.5))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_none()
                                                .opacity(GROUP_FOLDER_OPACITY)
                                                .children(category_icon),
                                        )
                                        .child(category_element),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.75))
                                .children(rows),
                        )
                        .into_any_element(),
                );
            }
        } else {
            let rows = chat_view
                .update(cx, |chat, cx| {
                    chat.search_result_rows(None, &data, on_select.clone(), window, cx)
                })
                .unwrap_or_default();
            list_children.extend(rows);
        }
        let filters_popover = (self.filters == Some(FiltersAnchor::Results))
            .then(|| self.filters_popover(self.filters_button_bounds.clone(), window, cx))
            .flatten();
        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .w(px(SEARCH_PANEL_WIDTH))
        .min_h_0()
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .id("search-results-list")
                .track_scroll(&self.results_scroll)
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .pt(theme_spacing(LIST_PADDING_TOP))
                .px(theme_spacing(LIST_PADDING_X))
                .pb(theme_spacing(LIST_PADDING_BOTTOM))
                .gap(theme_spacing(LIST_GAP))
                .children(list_children),
        )
        .children(filters_popover)
        .into_any_element()
    }
}
