use chrono::NaiveDateTime;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, SharedString, Window, div, prelude::*, px, rgba,
    white,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::message_search::{
    MESSAGE_SEARCH_HAS_FILTERS, SearchModifier, has_message_search_has_filter,
    parse_message_search_query, set_message_search_modifier, toggle_message_search_has_filter,
};
use mutualzz_i18n::t;
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, DateTimeInputEvent, DateTimeType, Input, InputProps, PaperProps, PaperVariant,
    StyledTypography, Switch, SwitchProps, format_date_time_value, icon_slot,
    parse_date_time_value,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, SurfaceRole, TypographyLevel, WallpaperSurfaceRole,
    theme_spacing, with_alpha,
};

use super::channel_search_panel::{ChannelSearch, FilterTab, FiltersAnchor};
use crate::components::channel::channel_icon::{
    channel_icon, channel_icon_or_glyph, stored_channel_custom_icon,
};
use crate::components::user::user_avatar::user_avatar;

pub const PANEL_WIDTH: f32 = 360.0;
const PANEL_MAX_HEIGHT: f32 = 440.0;
const PANEL_MAX_HEIGHT_FRACTION: f32 = 0.72;
const PANEL_RADIUS: f32 = 8.0;
const PANEL_ELEVATION: i8 = 8;
const DIVIDER_COLOR: u32 = 0xFFFF_FF0F;
const TAB_HEIGHT: f32 = 30.0;
const TAB_PADDING_X: f32 = 3.0;
const TAB_RADIUS: f32 = 15.0;
const TAB_TEXT_SIZE: f32 = 12.0;
const TAB_GAP: f32 = 1.5;
const TAB_BAR_PADDING: f32 = 2.5;
const TAB_BAR_PADDING_BOTTOM: f32 = 2.0;
const TAB_IDLE: u32 = 0xFFFF_FF0D;
const TAB_IDLE_HOVER: u32 = 0xFFFF_FF17;
const TAB_ACTIVE_HOVER: u32 = 0xFFFF_FF2E;
const TAB_ACTIVE_ALPHA: u8 = 85;
const BODY_PADDING_TOP: f32 = 2.5;
const BODY_PADDING_X: f32 = 2.0;
const BODY_PADDING_BOTTOM: f32 = 3.0;
const BODY_GAP: f32 = 0.5;
const ROW_GAP: f32 = 2.5;
const ROW_MIN_HEIGHT: f32 = 38.0;
const ROW_PADDING_Y: f32 = 1.5;
const ROW_PADDING_X: f32 = 2.5;
const ROW_RADIUS: f32 = 8.0;
const ROW_ACTIVE: u32 = 0xFFFF_FF14;
const ROW_ACTIVE_HOVER: u32 = 0xFFFF_FF1A;
const ROW_IDLE_HOVER: u32 = 0xFFFF_FF0D;
const AVATAR_SIZE: f32 = 28.0;
const ROW_ICON_SIZE: f32 = 16.0;
const CHECK_SIZE: f32 = 14.0;
const OPTIONS_CARD_RADIUS: f32 = 8.0;
const OPTIONS_CARD_PADDING_Y: f32 = 2.5;
const OPTIONS_CARD_PADDING_X: f32 = 3.0;
const OPTIONS_CARD_GAP: f32 = 2.5;
const OPTIONS_CARD_BACKGROUND: u32 = 0x0000_002E;
const FROM_LIMIT: usize = 24;
const IN_LIMIT: usize = 24;
const MENTIONS_LIMIT: usize = 20;

struct SearchPerson {
    user: User,
    display_name: String,
}

fn has_filter_label(filter: &str) -> String {
    match filter {
        "link" => t("chat:search.has.link"),
        "embed" => t("chat:search.has.embed"),
        "file" => t("chat:search.has.file"),
        "image" => t("chat:search.has.image"),
        "video" => t("chat:search.has.video"),
        _ => t("chat:search.has.sticker"),
    }
}

pub(super) fn has_filter_text(filter: &str) -> String {
    has_filter_label(filter)
}

fn has_filter_icon(filter: &str) -> IconName {
    match filter {
        "link" => IconName::Link,
        "embed" => IconName::Article,
        "file" => IconName::Paperclip,
        "image" => IconName::Image,
        "video" => IconName::FilmStrip,
        _ => IconName::SmileySticker,
    }
}

fn select_row(id: SharedString, active: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    let primary = cx.theme().typography.colors.primary;
    div()
        .id(id)
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(120),
            gpui::css_ease,
        )
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .gap(theme_spacing(ROW_GAP))
        .min_h(px(ROW_MIN_HEIGHT))
        .py(theme_spacing(ROW_PADDING_Y))
        .px(theme_spacing(ROW_PADDING_X))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .text_color(primary)
        .when(active, |row| row.bg(rgba(ROW_ACTIVE)))
        .hover(move |style| {
            style.bg(rgba(if active {
                ROW_ACTIVE_HOVER
            } else {
                ROW_IDLE_HOVER
            }))
        })
}

fn check_icon(accent: Hsla) -> AnyElement {
    icon_slot(CHECK_SIZE, Icon::new(IconName::Check).weight(Weight::Bold))
        .text_color(accent)
        .flex_none()
        .into_any_element()
}

fn empty_hint(cx: &App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .px(theme_spacing(1.5))
        .py(theme_spacing(3.0))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .text_center()
                .child(t("chat:search.empty")),
        )
        .into_any_element()
}

impl ChannelSearch {
    fn search_people(&self, cx: &App) -> Vec<SearchPerson> {
        let state = self.client_state.read(cx);
        let mut people: Vec<SearchPerson> = match &self.space_id {
            Some(space_id) => state
                .known_space_member_users(space_id)
                .into_iter()
                .map(|(user, nickname)| SearchPerson {
                    display_name: nickname
                        .map(str::to_owned)
                        .unwrap_or_else(|| user.display_name().to_owned()),
                    user: user.clone(),
                })
                .collect(),
            None => {
                let mut recipients: Vec<User> = state
                    .channels
                    .get(&self.channel_id)
                    .and_then(|channel| channel.recipients.clone())
                    .unwrap_or_default();
                if let Some(me) = state.current_user.as_ref()
                    && !recipients.iter().any(|user| user.id == me.id)
                {
                    let me = state
                        .users
                        .get(&me.id)
                        .cloned()
                        .unwrap_or_else(|| me.clone());
                    recipients.insert(0, me);
                }
                recipients
                    .into_iter()
                    .map(|user| SearchPerson {
                        display_name: user.display_name().to_owned(),
                        user,
                    })
                    .collect()
            }
        };
        people.sort_by_key(|person| person.display_name.to_lowercase());
        people
    }

    fn set_date_filter(
        &mut self,
        modifier: SearchModifier,
        value: Option<NaiveDateTime>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = format_date_time_value(value, DateTimeType::Date);
        let next = set_message_search_modifier(
            &self.filter_query(cx),
            modifier,
            (!value.is_empty()).then_some(value),
        );
        self.change_filter_query(next, window, cx);
    }

    pub(super) fn sync_date_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.date_subscriptions.is_empty() {
            self.date_subscriptions = [
                (self.before.clone(), SearchModifier::Before),
                (self.after.clone(), SearchModifier::After),
            ]
            .into_iter()
            .map(|(input, modifier)| {
                cx.subscribe_in(
                    &input,
                    window,
                    move |search, input, _event: &DateTimeInputEvent, window, cx| {
                        let value = input.read(cx).value();
                        search.set_date_filter(modifier, value, window, cx);
                    },
                )
            })
            .collect();
        }
        let parsed = parse_message_search_query(&self.filter_query(cx));
        let today = chrono::Local::now().date_naive();
        let to_date_filter_value = |value: Option<String>| {
            value.and_then(|value| parse_date_time_value(&value, DateTimeType::Date, today))
        };
        let before = to_date_filter_value(parsed.before);
        let after = to_date_filter_value(parsed.after);
        self.before
            .update(cx, |input, cx| input.set_value(before, cx));
        self.after
            .update(cx, |input, cx| input.set_value(after, cx));
    }

    fn user_row(
        &self,
        id: SharedString,
        person: &SearchPerson,
        prefix: &str,
        active: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let show_username =
            person.display_name.to_lowercase() != person.user.username.to_lowercase();
        select_row(id, active, cx)
            .on_click(cx.listener(move |search, _event, window, cx| on_click(search, window, cx)))
            .child(user_avatar(
                Some(&person.user),
                &self.rest,
                AVATAR_SIZE,
                false,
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
                            .typography(TypographyLevel::BodySm)
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .truncate()
                            .child(format!("{prefix}{}", person.display_name)),
                    )
                    .when(show_username, |column| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(theme.typography.colors.muted)
                                .child(format!("@{}", person.user.username)),
                        )
                    }),
            )
            .when(active, |row| row.child(check_icon(theme.colors.primary)))
            .into_any_element()
    }

    fn matches_person(
        value: Option<&str>,
        person: &SearchPerson,
        account_id: Option<&str>,
    ) -> bool {
        value.is_some_and(|value| {
            value.to_lowercase() == person.user.username.to_lowercase()
                || (value == "me" && Some(person.user.id.as_str()) == account_id)
        })
    }

    fn people_rows(&self, mentions: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.filter_query(cx);
        let parsed = parse_message_search_query(&query);
        let state = self.client_state.read(cx);
        let account_id = state.current_user.as_ref().map(|user| user.id.clone());
        let account_username = state
            .current_user
            .as_ref()
            .map(|user| user.username.to_lowercase());
        let people = self.search_people(cx);
        if people.is_empty() {
            return vec![empty_hint(cx)];
        }
        let limit = if mentions { MENTIONS_LIMIT } else { FROM_LIMIT };
        let current = if mentions {
            parsed.mentions.clone()
        } else {
            parsed.from.clone()
        };
        people
            .iter()
            .take(limit)
            .map(|person| {
                let active =
                    Self::matches_person(current.as_deref(), person, account_id.as_deref());
                let username = person.user.username.clone();
                let toggle_current = current.clone();
                let toggle_account = account_username.clone();
                let id = SharedString::from(format!(
                    "search-filter-{}-{}",
                    if mentions { "mention" } else { "from" },
                    person.user.id
                ));
                self.user_row(
                    id,
                    person,
                    if mentions { "@" } else { "" },
                    active,
                    move |search, window, cx| {
                        let lower = username.to_lowercase();
                        let already = toggle_current.as_deref().is_some_and(|value| {
                            value.to_lowercase() == lower
                                || (value == "me"
                                    && toggle_account.as_deref() == Some(lower.as_str()))
                        });
                        let query = search.filter_query(cx);
                        let next = set_message_search_modifier(
                            &query,
                            if mentions {
                                SearchModifier::Mentions
                            } else {
                                SearchModifier::From
                            },
                            (!already).then(|| username.clone()),
                        );
                        search.change_filter_query(next, window, cx);
                    },
                    cx,
                )
            })
            .collect()
    }

    fn channel_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let parsed = parse_message_search_query(&self.filter_query(cx));
        let channels: Vec<(String, String, Option<AnyElement>)> = self
            .space_id
            .as_deref()
            .map(|space_id| {
                self.client_state
                    .read(cx)
                    .flattened_space_channels(space_id, &Default::default())
                    .into_iter()
                    .filter(|channel| channel.channel_type == ChannelType::Text)
                    .filter_map(|channel| {
                        channel
                            .name
                            .clone()
                            .filter(|name| !name.trim().is_empty())
                            .map(|name| {
                                let icon = channel_icon_or_glyph(
                                    stored_channel_custom_icon(channel, cx).as_ref(),
                                    channel_icon(channel.channel_type)
                                        .map(|icon| icon.weight(Weight::Bold)),
                                    ROW_ICON_SIZE,
                                );
                                (channel.id.clone(), name, icon)
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if channels.is_empty() {
            return vec![empty_hint(cx)];
        }
        channels
            .into_iter()
            .take(IN_LIMIT)
            .map(|(channel_id, name, icon)| {
                let active = parsed
                    .in_channel
                    .as_deref()
                    .is_some_and(|value| value.to_lowercase() == name.to_lowercase());
                let toggle_name = name.clone();
                select_row(
                    SharedString::from(format!("search-filter-in-{channel_id}")),
                    active,
                    cx,
                )
                .on_click(cx.listener(move |search, _event, window, cx| {
                    let query = search.filter_query(cx);
                    let next = set_message_search_modifier(
                        &query,
                        SearchModifier::In,
                        (!active).then(|| toggle_name.clone()),
                    );
                    search.change_filter_query(next, window, cx);
                }))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .text_color(theme.typography.colors.muted)
                        .children(icon),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .truncate()
                        .child(name),
                )
                .when(active, |row| row.child(check_icon(theme.colors.primary)))
                .into_any_element()
            })
            .collect()
    }

    fn has_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let query = self.filter_query(cx);
        MESSAGE_SEARCH_HAS_FILTERS
            .iter()
            .map(|filter| {
                let active = has_message_search_has_filter(&query, filter);
                let filter = *filter;
                select_row(
                    SharedString::from(format!("search-filter-has-{filter}")),
                    active,
                    cx,
                )
                .on_click(cx.listener(move |search, _event, window, cx| {
                    let query = search.filter_query(cx);
                    let next = toggle_message_search_has_filter(&query, filter);
                    search.change_filter_query(next, window, cx);
                }))
                .child(
                    icon_slot(
                        ROW_ICON_SIZE,
                        Icon::new(has_filter_icon(filter)).weight(if active {
                            Weight::Fill
                        } else {
                            Weight::Bold
                        }),
                    )
                    .text_color(if active {
                        theme.colors.primary
                    } else {
                        theme.typography.colors.muted
                    })
                    .flex_none(),
                )
                .child(
                    div()
                        .flex_1()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .child(has_filter_label(filter)),
                )
                .when(active, |row| row.child(check_icon(theme.colors.primary)))
                .into_any_element()
            })
            .collect()
    }

    fn options_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let pinned = parse_message_search_query(&self.filter_query(cx)).pinned == Some(true);
        let weak = cx.weak_entity();
        let options_card = || {
            div()
                .flex()
                .flex_col()
                .rounded(px(OPTIONS_CARD_RADIUS))
                .py(theme_spacing(OPTIONS_CARD_PADDING_Y))
                .px(theme_spacing(OPTIONS_CARD_PADDING_X))
                .gap(theme_spacing(OPTIONS_CARD_GAP))
                .bg(rgba(OPTIONS_CARD_BACKGROUND))
        };
        let date_input = |id: &'static str, state| {
            Input::date_time(
                id,
                state,
                InputProps {
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    ..InputProps::default()
                },
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                options_card().child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(0.75))
                                .child(
                                    icon_slot(
                                        ROW_ICON_SIZE,
                                        Icon::new(IconName::PushPin).weight(Weight::Fill),
                                    )
                                    .text_color(muted),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t("chat:search.filterPinned")),
                                ),
                        )
                        .child(
                            Switch::new(
                                "search-filter-pinned",
                                SwitchProps {
                                    size: SizeValue::Size(Size::Sm),
                                    checked: pinned,
                                    ..SwitchProps::default()
                                },
                            )
                            .on_change(move |checked, window, cx| {
                                let _ = weak.update(cx, |search, cx| {
                                    let query = search.filter_query(cx);
                                    let next = set_message_search_modifier(
                                        &query,
                                        SearchModifier::Pinned,
                                        checked.then(String::new),
                                    );
                                    search.change_filter_query(next, window, cx);
                                });
                            }),
                        ),
                ),
            )
            .child(
                options_card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .child(
                                icon_slot(
                                    ROW_ICON_SIZE,
                                    Icon::new(IconName::CalendarBlank).weight(Weight::Bold),
                                )
                                .text_color(muted),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t("chat:search.filterDates")),
                            ),
                    )
                    .child(date_input("search-filter-before", &self.before))
                    .child(date_input("search-filter-after", &self.after)),
            )
            .into_any_element()
    }

    pub(super) fn filters_content(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.sync_date_filters(window, cx);
        let theme = cx.theme().clone();
        let viewport_height = f32::from(window.viewport_size().height);
        let max_height = PANEL_MAX_HEIGHT.min(viewport_height * PANEL_MAX_HEIGHT_FRACTION);
        let mut tabs = vec![
            (FilterTab::From, t("chat:search.filterFrom")),
            (FilterTab::Mentions, t("chat:search.filterMentions")),
            (FilterTab::Has, t("chat:search.filterHas")),
            (FilterTab::Options, t("chat:search.filterOptions")),
        ];
        if self.space_id.is_some() {
            tabs.insert(1, (FilterTab::In, t("chat:search.filterIn")));
        }
        let active_tab_background = with_alpha(theme.colors.primary, TAB_ACTIVE_ALPHA);
        let tab_buttons: Vec<AnyElement> = tabs
            .into_iter()
            .map(|(tab, label)| {
                let active = self.filter_tab == tab;
                let muted = theme.typography.colors.muted;
                let primary = theme.typography.colors.primary;
                div()
                    .id(SharedString::from(format!("search-filter-tab-{label}")))
                    .transition_properties(
                        &[
                            gpui::TransitionProperty::Background,
                            gpui::TransitionProperty::TextColor,
                        ],
                        std::time::Duration::from_millis(150),
                        gpui::css_ease,
                    )
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(TAB_HEIGHT))
                    .px(theme_spacing(TAB_PADDING_X))
                    .rounded(px(TAB_RADIUS))
                    .text_size(px(TAB_TEXT_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .when(active, |tab_button| {
                        tab_button
                            .bg(active_tab_background)
                            .text_color(white())
                            .hover(|style| style.bg(rgba(TAB_ACTIVE_HOVER)))
                    })
                    .when(!active, |tab_button| {
                        tab_button
                            .bg(rgba(TAB_IDLE))
                            .text_color(muted)
                            .hover(move |style| style.bg(rgba(TAB_IDLE_HOVER)).text_color(primary))
                    })
                    .on_click(cx.listener(move |search, _event, _window, cx| {
                        search.filter_tab = tab;
                        cx.notify();
                    }))
                    .child(label)
                    .into_any_element()
            })
            .collect();
        let body: Vec<AnyElement> = match self.filter_tab {
            FilterTab::From => self.people_rows(false, cx),
            FilterTab::Mentions => self.people_rows(true, cx),
            FilterTab::In => self.channel_rows(cx),
            FilterTab::Has => self.has_rows(cx),
            FilterTab::Options => vec![self.options_body(cx)],
        };
        let trigger = match self.filters {
            Some(FiltersAnchor::Results) => self.filters_button_bounds.clone(),
            _ => self.input_bounds.clone(),
        };
        mutualzz_ui::paper(
            PaperProps {
                color: ColorValue::Theme(Color::Primary),
                variant: PaperVariant::Elevation,
                elevation: PANEL_ELEVATION,
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)),
                ..PaperProps::default()
            },
            cx,
        )
        .id("message-search-filters")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .occlude()
        .flex_col()
        .w(px(PANEL_WIDTH))
        .max_h(px(max_height))
        .rounded(px(PANEL_RADIUS))
        .overflow_hidden()
        .on_mouse_down_out(
            cx.listener(move |search, event: &gpui::MouseDownEvent, window, cx| {
                if trigger
                    .get()
                    .is_some_and(|bounds| bounds.contains(&event.position))
                {
                    return;
                }
                let date_picker_open = search.before.read(cx).is_picker_open()
                    || search.after.read(cx).is_picker_open();
                if date_picker_open {
                    return;
                }
                search.close_filters(window, cx);
            }),
        )
        .child(mutualzz_ui::occluder())
        .child(
            div()
                .id("message-search-filter-tabs")
                .flex()
                .flex_row()
                .flex_none()
                .gap(theme_spacing(TAB_GAP))
                .pt(theme_spacing(TAB_BAR_PADDING))
                .px(theme_spacing(TAB_BAR_PADDING))
                .pb(theme_spacing(TAB_BAR_PADDING_BOTTOM))
                .border_b_1()
                .border_color(rgba(DIVIDER_COLOR))
                .overflow_x_scroll()
                .children(tab_buttons),
        )
        .child(
            div()
                .id("message-search-filter-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .pt(theme_spacing(BODY_PADDING_TOP))
                .px(theme_spacing(BODY_PADDING_X))
                .pb(theme_spacing(BODY_PADDING_BOTTOM))
                .gap(theme_spacing(BODY_GAP))
                .children(body),
        )
        .into_any_element()
    }
}
