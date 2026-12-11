pub mod account_menu;
pub mod modal;

use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::custom_status::{StatusEmoji, has_custom_status_content};
use mutualzz_client::markdown::{TWEMOJI_URL, emoji_for_shortcode, emoji_for_unicode};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, dynamic_elevation,
    parse_css_color, theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::components::paper::paper;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge_without_menu};
use crate::components::user::user_badges::user_badges;
use crate::stores::expression_store;

const SMALL_ICON_SIZE: f32 = 16.0;
const AVATAR_SIZE: f32 = 64.0;
const BANNER_HEIGHT: f32 = 84.0;
const OVERLAP: f32 = 32.0;
const AVATAR_INSET_SPACING: f32 = 2.0;
const BUBBLE_TOP: f32 = 17.0;
const BUBBLE_GAP: f32 = 4.0;
const BUBBLE_EMOJI: f32 = 16.0;
const BUBBLE_RADIUS: f32 = 10.0;
const BUBBLE_MIN_HEIGHT: f32 = 30.0;
const BUBBLE_MIN_WIDTH: f32 = 112.0;
const BUBBLE_BORDER_ALPHA: u8 = 18;
const ACTIONS_BORDER_ALPHA: u8 = 22;
const ACTION_BUTTON_SIZE: f32 = 20.0;
const CARD_RADIUS: f32 = 10.0;
const BADGE_SIZE: f32 = 20.0;

pub type CardAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn status_emoji_url(emoji: &StatusEmoji, rest: &RestClient, cx: &App) -> Option<String> {
    if let Some(id) = &emoji.id {
        return expression_store::peek(id, cx).map(|expression| rest.expression_url(&expression));
    }
    let shortcode = emoji.name.trim_matches(':');
    emoji_for_unicode(&emoji.name)
        .or_else(|| emoji_for_shortcode(shortcode))
        .map(|standard| format!("{TWEMOJI_URL}/{}.svg", standard.hexcode.to_lowercase()))
}

pub fn status_emoji_element(
    emoji: &StatusEmoji,
    size: f32,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    match status_emoji_url(emoji, rest, cx) {
        Some(url) => img(url)
            .flex_none()
            .size(px(size))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => div()
            .flex_none()
            .text_size(px(size))
            .line_height(gpui::relative(1.0))
            .child(emoji.name.clone())
            .into_any_element(),
    }
}

pub struct CardProps<'props> {
    pub id: SharedString,
    pub account: &'props User,
    pub status: &'props str,
    pub banner_url: Option<String>,
    pub text: String,
    pub emoji: Option<StatusEmoji>,
    pub show_name: bool,
    pub show_badges: bool,
    pub interactive: bool,
    pub on_edit: Option<CardAction>,
    pub on_clear: Option<CardAction>,
}

pub fn custom_status_card(
    props: CardProps,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let hovered = window.use_keyed_state(
        SharedString::from(format!("{}-hover", props.id)),
        cx,
        |_window, _cx| false,
    );
    let is_hovered = *hovered.read(cx) && props.interactive;
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let muted = theme.typography.colors.muted;
    let preview_text = props.text.trim().to_owned();
    let has_status = has_custom_status_content(&preview_text, props.emoji.as_ref());
    let avatar_inset = f32::from(theme_spacing(AVATAR_INSET_SPACING));
    let bubble_elevation = if is_hovered { 6 } else { 4 };
    let accent = props
        .account
        .accent_color
        .as_deref()
        .and_then(parse_css_color);

    let bubble_content = if has_status {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .min_w_0()
            .children(
                props
                    .emoji
                    .as_ref()
                    .map(|emoji| status_emoji_element(emoji, BUBBLE_EMOJI, rest, cx)),
            )
            .children((!preview_text.is_empty()).then(|| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .min_w_0()
                    .child(preview_text.clone())
            }))
            .into_any_element()
    } else {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(t("common:customStatus.setPlaceholder"))
            .into_any_element()
    };

    let edit = props.on_edit.clone();
    let bubble = div()
        .id(SharedString::from(format!("{}-bubble", props.id)))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(150),
            gpui::css_ease,
        )
        .flex()
        .items_center()
        .px(theme_spacing(0.75))
        .py(theme_spacing(0.5))
        .rounded(px(BUBBLE_RADIUS))
        .min_h(px(BUBBLE_MIN_HEIGHT))
        .when(!has_status, |bubble| bubble.min_w(px(BUBBLE_MIN_WIDTH)))
        .bg(dynamic_elevation(surface, bubble_elevation))
        .border_1()
        .border_color(with_alpha(muted, BUBBLE_BORDER_ALPHA))
        .when(props.interactive, |bubble| bubble.cursor_pointer())
        .when_some(edit, |bubble, edit| {
            bubble.on_click(move |_event, window, cx| edit(window, cx))
        })
        .child(bubble_content);

    let actions = is_hovered.then(|| {
        let edit = props.on_edit.clone();
        let clear = props.on_clear.clone();
        div()
            .absolute()
            .top(px(-ACTION_BUTTON_SIZE / 2.0))
            .right(theme_spacing(0.5))
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.25))
            .px(theme_spacing(0.375))
            .py(theme_spacing(0.25))
            .rounded_full()
            .bg(dynamic_elevation(surface, 5))
            .border_1()
            .border_color(with_alpha(muted, ACTIONS_BORDER_ALPHA))
            .shadow(vec![gpui::BoxShadow {
                color: with_alpha(theme.colors.neutral, 30),
                offset: gpui::point(px(0.0), px(1.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .children(edit.map(|edit| {
                IconButton::new(
                    SharedString::from(format!("{}-edit", props.id)),
                    Icon::new(IconName::Pencil).weight(Weight::Fill),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        padding: px((ACTION_BUTTON_SIZE - SMALL_ICON_SIZE) / 2.0),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("common:customStatus.editA11y"))
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    edit(window, cx);
                })
            }))
            .children(clear.filter(|_| has_status).map(|clear| {
                IconButton::new(
                    SharedString::from(format!("{}-clear", props.id)),
                    Icon::new(IconName::Trash).weight(Weight::Fill),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        padding: px((ACTION_BUTTON_SIZE - SMALL_ICON_SIZE) / 2.0),
                        color: mutualzz_ui::ButtonColor::from(Color::Danger),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("common:customStatus.clearA11y"))
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    clear(window, cx);
                })
            }))
    });

    let hover_state = hovered.clone();
    let header = div()
        .relative()
        .mb(px(OVERLAP))
        .child(
            div()
                .flex()
                .h(px(BANNER_HEIGHT))
                .rounded_t(px(CARD_RADIUS))
                .overflow_hidden()
                .when_some(
                    accent.filter(|_| props.banner_url.is_none()),
                    |banner, accent| banner.bg(accent),
                )
                .children(props.banner_url.clone().map(|url| {
                    img(url)
                        .rounded_t(px(CARD_RADIUS))
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                })),
        )
        .child(
            div()
                .absolute()
                .left(px(avatar_inset))
                .top(px(BANNER_HEIGHT - AVATAR_SIZE / 2.0))
                .child(user_avatar_with_badge_without_menu(
                    Some(props.account),
                    rest,
                    AVATAR_SIZE,
                    false,
                    AvatarBadge {
                        member_cosmetics: None,
                        member_avatar: None,
                        status: props.status,
                        cut_color: surface,
                        show_offline: true,
                    },
                    cx,
                )),
        )
        .child(
            div()
                .id(SharedString::from(format!("{}-bubble-area", props.id)))
                .absolute()
                .left(px(avatar_inset + AVATAR_SIZE + BUBBLE_GAP))
                .top(theme_spacing(BUBBLE_TOP))
                .right(px(avatar_inset))
                .on_hover(move |hovered, _window, cx| {
                    let hovered = *hovered;
                    hover_state.update(cx, |value, cx| {
                        *value = hovered;
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .relative()
                        .flex()
                        .max_w_full()
                        .child(bubble)
                        .children(actions),
                ),
        );

    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            color: ColorValue::Theme(Color::Neutral),
            ..PaperProps::default()
        },
        cx,
    )
    .w_full()
    .flex_col()
    .rounded(px(CARD_RADIUS))
    .child(header)
    .when(props.show_name, |card| {
        card.child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .px(theme_spacing(2.5))
                .pb(theme_spacing(2.5))
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(props.account.display_name().to_owned()),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(props.account.username.clone()),
                )
                .when(props.show_badges, |name| {
                    name.children(user_badges(
                        &props.id,
                        props.account,
                        props.account.badge_settings.as_ref(),
                        BADGE_SIZE,
                        crate::components::user::user_badges::MAX_VISIBLE_BADGES,
                        rest,
                    ))
                }),
        )
    })
    .into_any_element()
}
