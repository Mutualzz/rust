use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, Hsla, ObjectFit, Pixels, SharedString, Window, div, img,
    prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::presence::{
    PresenceActivity, activity_link_host, activity_progress, activity_type_label,
    format_activity_elapsed_clock, format_track_clock,
};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::presence::activity_icon::activity_icon_rounded;
use mutualzz_ui::StyledNumerals;

const CARD_PADDING: f32 = 10.0;
const CARD_RADIUS: f32 = 10.0;
const CARD_TINT_ALPHA: u8 = 6;
const LABEL_SIZE: f32 = 10.4;
const LABEL_OPACITY: f32 = 0.65;
const TIME_SIZE: f32 = 10.4;
const TIME_OPACITY: f32 = 0.55;
const ICON_RADIUS: f32 = 8.0;
const BAR_HEIGHT: f32 = 4.0;
const BAR_RADIUS: f32 = 2.0;
const BAR_TRACK_ALPHA: u8 = 15;
const SMALL_IMAGE_RATIO: f32 = 0.42;
const SMALL_IMAGE_OFFSET: f32 = -4.0;
const LINK_SIZE: f32 = 12.0;
const LINK_OPACITY: f32 = 0.85;
const COLLAPSE_OPACITY: f32 = 0.65;
const CARET_SIZE: f32 = 12.0;
const LYRIC_ICON_SIZE: f32 = 12.0;
const LYRIC_OPACITY: f32 = 0.9;

pub type ToggleExpanded = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ActivitiesListProps<'activities> {
    pub id: SharedString,
    pub activities: &'activities [PresenceActivity],
    pub icon_size: f32,
    pub expanded: bool,
    pub now_ms: i64,
    pub on_toggle: ToggleExpanded,
    pub scale: f32,
    pub scroll_when_expanded: bool,
}

fn scaled(value: f32, scale: f32) -> Pixels {
    px(value * scale)
}

fn spacing(factor: f32, scale: f32) -> Pixels {
    theme_spacing(factor) * scale
}

fn body_xs(scale: f32) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_size(scaled(TypographyLevel::BodyXs.style().font_size, scale))
}

fn card(scale: f32) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(spacing(1.0, scale))
        .min_w_0()
        .p(scaled(CARD_PADDING, scale))
        .rounded(scaled(CARD_RADIUS, scale))
}

fn type_label(text: String, scale: f32) -> gpui::Div {
    body_xs(scale)
        .text_size(scaled(LABEL_SIZE, scale))
        .font_weight(FontWeight::BOLD)
        .opacity(LABEL_OPACITY)
        .letter_spacing(gpui::LetterSpacing::Em(0.04))
        .child(text.to_uppercase())
}

fn single_line(text: String, opacity: f32, scale: f32) -> gpui::Div {
    body_xs(scale)
        .opacity(opacity)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(text)
}

fn title_line(text: String, accent: Hsla, scale: f32) -> gpui::Div {
    body_xs(scale)
        .font_weight(FontWeight::BOLD)
        .text_color(accent)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(text)
}

fn time_text(text: String, scale: f32) -> gpui::Div {
    body_xs(scale)
        .text_size(scaled(TIME_SIZE, scale))
        .opacity(TIME_OPACITY)
        .tabular_numbers()
        .child(text)
}

fn listening_row(
    activity: &PresenceActivity,
    icon_size: f32,
    now_ms: i64,
    scale: f32,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let accent = theme.colors.success;
    let text_accent = theme.typography.colors.accent;
    let tint = with_alpha(theme.typography.colors.primary, CARD_TINT_ALPHA);
    let name = activity.name.clone().unwrap_or_default();
    let label = match activity_type_label(&activity.activity_type) {
        Some(label) => format!("{label} · {name}"),
        None => name.clone(),
    };
    let title = activity
        .details
        .as_deref()
        .map(str::trim)
        .filter(|details| !details.is_empty())
        .map(str::to_owned)
        .unwrap_or(name);
    let artist = activity
        .state
        .as_deref()
        .map(str::trim)
        .filter(|state| !state.is_empty())
        .map(str::to_owned);
    let progress = activity_progress(activity, now_ms);
    let lyric_line = crate::stores::lyrics_store::current_line(activity, cx);
    let track_tint = with_alpha(theme.typography.colors.primary, BAR_TRACK_ALPHA);
    card(scale)
        .bg(tint)
        .child(type_label(label, scale))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(spacing(1.0, scale))
                .min_w_0()
                .child(activity_icon_rounded(
                    activity,
                    icon_size * scale,
                    accent,
                    ICON_RADIUS * scale,
                    rest,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(spacing(0.15, scale))
                        .min_w_0()
                        .flex_1()
                        .child(title_line(title, text_accent, scale))
                        .children(artist.map(|artist| single_line(artist, 0.7, scale)))
                        .children(lyric_line.map(|line| {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(spacing(0.5, scale))
                                .min_w_0()
                                .child(
                                    Icon::new(IconName::MusicNotes)
                                        .weight(Weight::Fill)
                                        .size(scaled(LYRIC_ICON_SIZE, scale))
                                        .color(accent),
                                )
                                .child(single_line(line, LYRIC_OPACITY, scale).italic())
                        })),
                ),
        )
        .children(progress.map(|progress| {
            div()
                .flex()
                .flex_col()
                .gap(spacing(0.35, scale))
                .child(
                    div()
                        .h(scaled(BAR_HEIGHT, scale))
                        .rounded(scaled(BAR_RADIUS, scale))
                        .overflow_hidden()
                        .bg(track_tint)
                        .child(
                            div()
                                .h_full()
                                .w(relative(progress.fraction))
                                .rounded(scaled(BAR_RADIUS, scale))
                                .bg(accent),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(time_text(format_track_clock(progress.elapsed_ms), scale))
                        .child(time_text(format_track_clock(progress.duration_ms), scale)),
                )
        }))
        .into_any_element()
}

fn asset_text<'activity>(
    activity: &'activity PresenceActivity,
    key: &str,
) -> Option<&'activity str> {
    activity
        .assets
        .as_ref()?
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn activity_row(
    id: SharedString,
    activity: &PresenceActivity,
    icon_size: f32,
    now_ms: i64,
    scale: f32,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let accent = theme.colors.success;
    let text_accent = theme.typography.colors.accent;
    let tint = with_alpha(theme.typography.colors.primary, CARD_TINT_ALPHA);
    let details = activity
        .details
        .as_deref()
        .map(str::trim)
        .filter(|details| !details.is_empty())
        .map(str::to_owned);
    let state = activity
        .state
        .as_deref()
        .map(str::trim)
        .filter(|state| !state.is_empty() && Some(*state) != details.as_deref())
        .map(str::to_owned);
    let elapsed = format_activity_elapsed_clock(
        activity
            .timestamps
            .as_ref()
            .and_then(|timestamps| timestamps.start),
        now_ms,
    );
    let link_host = activity_link_host(activity.url.as_deref());
    let small_image = asset_text(activity, "smallImageUrl").map(str::to_owned);
    let badge_size = (icon_size * SMALL_IMAGE_RATIO).round() * scale;
    let icon_tooltip = asset_text(activity, "largeText").map(str::to_owned);
    let small_tooltip = asset_text(activity, "smallText").map(str::to_owned);
    let icon = div()
        .relative()
        .flex_none()
        .child(activity_icon_rounded(
            activity,
            icon_size * scale,
            accent,
            ICON_RADIUS * scale,
            rest,
            cx,
        ))
        .children(small_image.map(|url| {
            let badge = img(url)
                .size(px(badge_size))
                .rounded_full()
                .object_fit(ObjectFit::Cover);
            let badge = div()
                .absolute()
                .right(scaled(SMALL_IMAGE_OFFSET, scale))
                .bottom(scaled(SMALL_IMAGE_OFFSET, scale))
                .child(badge);
            match small_tooltip.clone() {
                Some(text) => mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("{id}-small")),
                    crate::components::tooltip::props(text),
                )
                .child(badge)
                .into_any_element(),
                None => badge.into_any_element(),
            }
        }));
    let icon = match icon_tooltip {
        Some(text) => mutualzz_ui::Tooltip::new(
            SharedString::from(format!("{id}-large")),
            crate::components::tooltip::props(text),
        )
        .child(icon)
        .into_any_element(),
        None => icon.into_any_element(),
    };
    let url = activity.url.clone();
    card(scale)
        .bg(tint)
        .children(
            activity_type_label(&activity.activity_type)
                .map(|label| type_label(label.to_owned(), scale)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(spacing(1.0, scale))
                .min_w_0()
                .child(icon)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(spacing(0.15, scale))
                        .min_w_0()
                        .flex_1()
                        .child(title_line(
                            activity.name.clone().unwrap_or_default(),
                            text_accent,
                            scale,
                        ))
                        .children(details.map(|details| single_line(details, 0.8, scale)))
                        .children(state.map(|state| single_line(state, 0.7, scale)))
                        .children(elapsed.map(|elapsed| {
                            time_text(
                                t_args("common:activity.elapsed", &[("time", &elapsed)]),
                                scale,
                            )
                        })),
                ),
        )
        .children(url.zip(link_host).map(|(url, host)| {
            div()
                .id(SharedString::from(format!("{id}-link")))
                .flex()
                .flex_row()
                .items_center()
                .gap(scaled(4.0, scale))
                .opacity(LINK_OPACITY)
                .text_size(scaled(LINK_SIZE, scale))
                .underline()
                .cursor_pointer()
                .child(host)
                .child(
                    Icon::new(IconName::ArrowSquareOut)
                        .weight(Weight::Bold)
                        .size(scaled(LINK_SIZE, scale)),
                )
                .on_click(move |_event, _window, cx| cx.open_url(&url))
        }))
        .into_any_element()
}

pub fn presence_activities_list(
    props: ActivitiesListProps,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let activities = props.activities;
    let scale = props.scale;
    activities.first()?;
    let first_listening = activities
        .iter()
        .position(|activity| activity.activity_type == "listening");
    let collapsed: Vec<usize> = match first_listening {
        Some(index) if index != 0 => vec![0, index],
        _ => vec![0],
    };
    let can_collapse = activities.len() > collapsed.len();
    let visible: Vec<usize> = if can_collapse && !props.expanded {
        collapsed.clone()
    } else {
        (0..activities.len()).collect()
    };
    let hidden_count = activities.len() - collapsed.len();
    let rows: Vec<AnyElement> = visible
        .into_iter()
        .map(|index| {
            let activity = &activities[index];
            if activity.activity_type == "listening" {
                listening_row(activity, props.icon_size, props.now_ms, scale, rest, cx)
            } else {
                activity_row(
                    SharedString::from(format!("{}-activity-{index}", props.id)),
                    activity,
                    props.icon_size,
                    props.now_ms,
                    scale,
                    rest,
                    cx,
                )
            }
        })
        .collect();
    let toggle = props.on_toggle.clone();
    let collapse_control = can_collapse.then(|| {
        let (label, caret) = if props.expanded {
            (t("common:activity.showLess").to_owned(), IconName::CaretUp)
        } else {
            (format!("+{hidden_count}"), IconName::CaretDown)
        };
        let control = div()
            .id(SharedString::from(format!("{}-collapse", props.id)))
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(spacing(0.35, scale))
            .flex_none()
            .opacity(COLLAPSE_OPACITY)
            .child(body_xs(scale).child(label))
            .child(
                Icon::new(caret)
                    .weight(Weight::Bold)
                    .size(scaled(CARET_SIZE, scale)),
            );
        if props.expanded {
            control
                .cursor_pointer()
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    toggle(window, cx);
                })
                .into_any_element()
        } else {
            control.into_any_element()
        }
    });
    let expand = props.on_toggle;
    let collapsed_clickable = can_collapse && !props.expanded;
    let use_scroll = props.scroll_when_expanded && props.expanded && can_collapse;
    Some(
        div()
            .id(SharedString::from(format!("{}-list", props.id)))
            .flex()
            .flex_col()
            .gap(spacing(1.0, scale))
            .min_w_0()
            .when(props.scroll_when_expanded, |list| {
                list.flex_1().min_h_0().overflow_hidden()
            })
            .when(collapsed_clickable, |list| {
                list.cursor_pointer()
                    .on_click(move |_event, window, cx| expand(window, cx))
            })
            .child(
                div()
                    .id(SharedString::from(format!("{}-rows", props.id)))
                    .flex()
                    .flex_col()
                    .gap(spacing(1.0, scale))
                    .when(use_scroll, |rows| {
                        rows.flex_1().min_h_0().overflow_y_scroll()
                    })
                    .children(rows),
            )
            .children(collapse_control)
            .into_any_element(),
    )
}
