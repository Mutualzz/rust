use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ImageSource, ObjectFit, SharedString, Window, div, img,
    prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::discovery::{
    DiscoverableSpace, EXPLORE_VISIBLE_GAME_LIMIT, EXPLORE_VISIBLE_TRAIT_LIMIT,
};
use mutualzz_client::space_profile::COLOR_BANNER_ASPECT_RATIO;
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::SpaceTrait;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::space::space_badge::{SPACE_BADGE_SIZE, space_badge};
use crate::components::space::space_banner::url_resource;
use crate::components::space::space_game_icon::{space_game_icon, space_game_name};
use crate::components::space::space_icon::space_icon;
use crate::components::space::space_trait_pill::space_trait_pill;

const ICON_SIZE: f32 = 56.0;
const ICON_RING: f32 = 8.0;
const ICON_RING_RADIUS: f32 = 16.0;
const CARD_RADIUS: f32 = 12.0;
const GAME_ICON_SIZE: f32 = 28.0;
const GAME_BUTTON_RADIUS: f32 = 8.0;
const COUNT_DOT_SIZE: f32 = 8.0;
const DESCRIPTION_LINES: usize = 3;
const BANNER_SIZE: u32 = 512;

pub type SelectTrait = Rc<dyn Fn(SpaceTrait, &mut Window, &mut App)>;
pub type SelectGame = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type CardAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ExploreSpaceCardProps<'space> {
    pub space: &'space DiscoverableSpace,
    pub is_member: bool,
    pub joining: bool,
    pub on_select_trait: SelectTrait,
    pub on_select_game: SelectGame,
    pub on_action: CardAction,
}

fn count_label(color: gpui::Hsla, label: String, muted: gpui::Hsla) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex_none()
                .size(px(COUNT_DOT_SIZE))
                .rounded_full()
                .bg(color),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(label),
        )
        .into_any_element()
}

pub fn explore_space_card(
    props: ExploreSpaceCardProps<'_>,
    rest: &RestClient,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
    let primary = theme.colors.primary;
    let success = theme.colors.success;
    let neutral = theme.colors.neutral;
    let danger = theme.colors.danger;
    let muted = theme.typography.colors.muted;
    let discoverable = props.space;
    let space = &discoverable.space;
    let id = space.id.clone();
    let banner_url = rest.space_banner_url_sized(&space.id, space.banner.as_deref(), BANNER_SIZE);
    let banner_color = space
        .banner_color
        .as_deref()
        .and_then(mutualzz_ui_core::parse_color)
        .unwrap_or(primary);
    let hidden_game_count = space
        .game_ids
        .len()
        .saturating_sub(EXPLORE_VISIBLE_GAME_LIMIT);

    let traits = (!space.traits.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(0.75))
            .children(
                space
                    .traits
                    .iter()
                    .take(EXPLORE_VISIBLE_TRAIT_LIMIT)
                    .enumerate()
                    .map(|(index, space_trait)| {
                        let on_select_trait = props.on_select_trait.clone();
                        let selected_trait = space_trait.clone();
                        div()
                            .id(SharedString::from(format!("explore-{id}-trait-{index}")))
                            .rounded_full()
                            .cursor_pointer()
                            .on_click(move |_event, window, cx| {
                                on_select_trait(selected_trait.clone(), window, cx)
                            })
                            .child(space_trait_pill(space_trait, rest, cx))
                    }),
            )
    });

    let games = (!space.game_ids.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .children(
                space
                    .game_ids
                    .iter()
                    .take(EXPLORE_VISIBLE_GAME_LIMIT)
                    .map(|game_id| {
                        let on_select_game = props.on_select_game.clone();
                        let selected_game = game_id.clone();
                        Tooltip::new(
                            SharedString::from(format!("explore-{id}-game-tip-{game_id}")),
                            crate::components::tooltip::props(space_game_name(game_id, cx)),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("explore-{id}-game-{game_id}")))
                                .flex()
                                .rounded(px(GAME_BUTTON_RADIUS))
                                .cursor_pointer()
                                .on_click(move |_event, window, cx| {
                                    on_select_game(selected_game.clone(), window, cx)
                                })
                                .child(space_game_icon(game_id, GAME_ICON_SIZE, rest, cx)),
                        )
                    }),
            )
            .when(hidden_game_count > 0, |row| {
                row.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(format!("+{hidden_game_count}")),
                )
            })
    });

    let on_action = props.on_action.clone();
    let action = Button::new(
        SharedString::from(format!("explore-{id}-action")),
        if props.is_member {
            t("space:explore.goToSpace")
        } else {
            t("space:explore.join")
        },
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: if props.is_member {
                Variant::Soft
            } else {
                Variant::Solid
            },
            color: if props.is_member {
                Color::Neutral.into()
            } else {
                Color::Success.into()
            },
            disabled: props.joining,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, window, cx| on_action(window, cx));

    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_1()
    .min_w_0()
    .rounded(px(CARD_RADIUS))
    .overflow_hidden()
    .bg(surface)
    .child(
        div()
            .flex()
            .flex_none()
            .w_full()
            .aspect_ratio(COLOR_BANNER_ASPECT_RATIO)
            .rounded_t(px(CARD_RADIUS))
            .bg(banner_color)
            .children(banner_url.map(|url| {
                img(ImageSource::Resource(url_resource(&url)))
                    .size_full()
                    .rounded_t(px(CARD_RADIUS))
                    .object_fit(ObjectFit::Cover)
            })),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(theme_spacing(1.5))
            .px(theme_spacing(2.5))
            .pb(theme_spacing(2.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .mt(-theme_spacing(3.5))
                    .size(px(ICON_SIZE + ICON_RING))
                    .rounded(px(ICON_RING_RADIUS))
                    .bg(surface)
                    .child(space_icon(
                        SharedString::from(format!("explore-{id}-icon")),
                        &space.name,
                        rest.space_icon_url(space),
                        false,
                        ICON_SIZE,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::TitleSm)
                                    .font_weight(FontWeight::BOLD)
                                    .min_w_0()
                                    .truncate()
                                    .child(space.name.clone()),
                            )
                            .children(space_badge(
                                SharedString::from(format!("explore-{id}-badge")),
                                space.flag_bits(),
                                SPACE_BADGE_SIZE,
                                cx,
                            ))
                            .when(space.is_nsfw(), |row| {
                                row.child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(danger)
                                        .child(t("space:explore.nsfw")),
                                )
                            }),
                    )
                    .when_some(
                        space
                            .description
                            .clone()
                            .filter(|description| !description.is_empty()),
                        |column, description| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(muted)
                                    .line_clamp(DESCRIPTION_LINES)
                                    .child(description),
                            )
                        },
                    ),
            )
            .children(traits)
            .children(games)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(1.5))
                    .mt_auto()
                    .pt(theme_spacing(0.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.5))
                            .child(count_label(
                                success,
                                t_count(
                                    "space:explore.onlineCount",
                                    discoverable.online_count as i64,
                                    &[],
                                ),
                                muted,
                            ))
                            .child(count_label(
                                neutral,
                                t_count(
                                    "space:roles.memberCount",
                                    discoverable.member_count as i64,
                                    &[],
                                ),
                                muted,
                            )),
                    )
                    .child(action),
            ),
    )
    .into_any_element()
}
