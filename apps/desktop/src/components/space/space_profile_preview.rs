use gpui::{
    AnyElement, App, Hsla, ImageSource, ObjectFit, Pixels, Resource, SharedString, Window, div,
    img, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::space_profile::COLOR_BANNER_ASPECT_RATIO;
use mutualzz_i18n::t;
use mutualzz_protocol::{SpaceLink, SpaceTrait};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::paper;
use crate::components::space::space_banner::banner_aspect_ratio_for;
use crate::components::space::space_game_icon::{space_game_icon, space_game_name};
use crate::components::space::space_icon::space_icon;
use crate::components::space::space_link_buttons::space_link_buttons;
use crate::components::space::space_trait_pill::space_trait_pill;

const VISIBLE_GAME_LIMIT: usize = 6;
const ICON_SIZE: f32 = 64.0;
const ICON_RING: f32 = 8.0;
const ICON_RING_RADIUS: f32 = 16.0;
const CARD_RADIUS: f32 = 12.0;
const GAME_ICON_SIZE: f32 = 32.0;
pub const DEFAULT_PREVIEW_WIDTH: f32 = 340.0;

pub struct SpaceProfilePreviewProps {
    pub id: SharedString,
    pub name: String,
    pub icon_url: Option<String>,
    pub banner: Option<Resource>,
    pub banner_color: Option<Hsla>,
    pub traits: Vec<SpaceTrait>,
    pub game_ids: Vec<String>,
    pub links: Vec<SpaceLink>,
    pub width: Option<Pixels>,
}

pub fn space_profile_preview(
    props: SpaceProfilePreviewProps,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
    let primary = theme.colors.primary;
    let muted = theme.typography.colors.muted;
    let aspect_ratio = match &props.banner {
        Some(banner) => banner_aspect_ratio_for(Some(banner.clone()), window, cx),
        None => COLOR_BANNER_ASPECT_RATIO,
    };
    let hidden_game_count = props.game_ids.len().saturating_sub(VISIBLE_GAME_LIMIT);
    let games = (!props.game_ids.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(muted)
                    .child(t("space:profile.games").to_uppercase()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.75))
                    .children(
                        props
                            .game_ids
                            .iter()
                            .take(VISIBLE_GAME_LIMIT)
                            .map(|game_id| {
                                Tooltip::new(
                                    SharedString::from(format!("{}-game-{game_id}", props.id)),
                                    crate::components::tooltip::props(space_game_name(game_id, cx)),
                                )
                                .child(space_game_icon(
                                    game_id,
                                    GAME_ICON_SIZE,
                                    rest,
                                    cx,
                                ))
                            }),
                    )
                    .when(hidden_game_count > 0, |row| {
                        row.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(format!("+{hidden_game_count}")),
                        )
                    }),
            )
    });
    let traits = (!props.traits.is_empty()).then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(0.75))
            .children(
                props
                    .traits
                    .iter()
                    .map(|space_trait| space_trait_pill(space_trait, rest, cx)),
            )
    });
    let links = space_link_buttons(&props.id, &props.links, cx);
    let icon = space_icon(
        SharedString::from(format!("{}-icon", props.id)),
        &props.name,
        props.icon_url.clone(),
        false,
        ICON_SIZE,
        cx,
    );
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..PaperProps::default()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .rounded(px(CARD_RADIUS))
    .overflow_hidden()
    .bg(surface)
    .map(|card| match props.width {
        Some(width) => card.w(width),
        None => card.w_full(),
    })
    .child(
        div()
            .flex_none()
            .w_full()
            .aspect_ratio(aspect_ratio)
            .bg(props.banner_color.unwrap_or(primary))
            .children(props.banner.map(|banner| {
                img(ImageSource::Resource(banner))
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            })),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .px(theme_spacing(3.0))
            .pb(theme_spacing(3.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .mt(-theme_spacing(4.0))
                    .size(px(ICON_SIZE + ICON_RING))
                    .rounded(px(ICON_RING_RADIUS))
                    .bg(surface)
                    .child(icon),
            )
            .child(
                div()
                    .typography(TypographyLevel::TitleMd)
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(props.name),
            )
            .children(traits)
            .children(games)
            .children(links),
    )
    .into_any_element()
}
