use std::collections::HashMap;

use gpui::{
    AnyElement, App, Div, FontWeight, ObjectFit, SharedString, Window, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::changelogs::ChangelogPlatform;
use mutualzz_client::markdown::parse_markdown;
use mutualzz_client::{Changelog, RestClient};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use super::changelog_version_pills::changelog_version_pills;
use super::{changelog_image_source, changelog_published_date};
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::stores::account_settings_store;

const HERO_HEIGHT: f32 = 280.0;
const FADE_HEIGHT: f32 = 140.0;
const FADE_MID_FRACTION: f32 = 0.42;
const FADE_MID_ALPHA: u8 = 55;
const GRADIENT_TOP_TO_BOTTOM: f32 = 180.0;
const PRIMARY_SOFT_ALPHA: u8 = 12;
const PRIMARY_SOFT_BORDER_ALPHA: u8 = 26;
const PILL_BACKDROP_BLUR: f32 = 8.0;
const GLOW_LEFT_CENTER: (f32, f32) = (0.12, -0.1);
const GLOW_LEFT_RADII: (f32, f32) = (0.9, 1.2);
const GLOW_LEFT_END: f32 = 0.58;
const GLOW_RIGHT_CENTER: (f32, f32) = (1.0, 0.0);
const GLOW_RIGHT_RADII: (f32, f32) = (0.7, 0.9);
const GLOW_RIGHT_ALPHA: u8 = 8;
const GLOW_RIGHT_END: f32 = 0.55;
const DIVIDER_ALPHA: u8 = 14;
const BODY_WELL_ALPHA: u8 = 6;
const SPARKLE_SIZE: f32 = 13.0;
const PILL_RADIUS: f32 = 999.0;
const BADGE_LETTER_SPACING: f32 = 0.03;
const TITLE_LETTER_SPACING: f32 = -0.02;
const TITLE_LINE_HEIGHT: f32 = 1.2;
const BODY_RADIUS: f32 = 14.0;

pub struct ChangelogDetailProps<'detail> {
    pub changelog: &'detail Changelog,
    pub rest: &'detail RestClient,
    pub badge_label: Option<String>,
    pub platforms: &'detail [ChangelogPlatform],
    pub body_max_height: Option<f32>,
    pub footer: Option<AnyElement>,
}

fn header_glow(
    center: gpui::Point<f32>,
    radii: gpui::Size<f32>,
    color: gpui::Hsla,
    end: f32,
) -> Div {
    div().absolute().inset_0().bg(gpui::radial_gradient(
        center,
        Some(radii),
        linear_color_stop(color, 0.0),
        linear_color_stop(gpui::Hsla { a: 0.0, ..color }, end),
    ))
}

fn heading(
    changelog: &Changelog,
    badge_label: Option<String>,
    platforms: &[ChangelogPlatform],
    has_image: bool,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let badge = badge_label.map(|badge_label| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.5))
            .px(theme_spacing(1.1))
            .py(theme_spacing(0.4))
            .rounded(px(PILL_RADIUS))
            .bg(with_alpha(primary, PRIMARY_SOFT_ALPHA))
            .when(has_image, |badge| {
                badge.backdrop_blur(px(PILL_BACKDROP_BLUR))
            })
            .border_1()
            .border_color(with_alpha(primary, PRIMARY_SOFT_BORDER_ALPHA))
            .text_color(primary)
            .child(
                Icon::new(IconName::Sparkle)
                    .weight(Weight::Fill)
                    .size(px(SPARKLE_SIZE)),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(primary)
                    .letter_spacing(gpui::LetterSpacing::Em(BADGE_LETTER_SPACING))
                    .child(badge_label),
            )
    });
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(theme_spacing(0.75))
                .children(badge)
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.typography.colors.muted)
                        .font_weight(FontWeight::MEDIUM)
                        .child(changelog_published_date(changelog)),
                )
                .children(changelog_version_pills(changelog, platforms, has_image, cx)),
        )
        .child(
            div()
                .typography(TypographyLevel::H4)
                .font_weight(FontWeight::BOLD)
                .line_height(relative(TITLE_LINE_HEIGHT))
                .letter_spacing(gpui::LetterSpacing::Em(TITLE_LETTER_SPACING))
                .child(changelog.title.clone()),
        )
}

pub fn changelog_detail(props: ChangelogDetailProps, window: &mut Window, cx: &mut App) -> Div {
    let ChangelogDetailProps {
        changelog,
        rest,
        badge_label,
        platforms,
        body_max_height,
        footer,
    } = props;
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let divider = with_alpha(theme.typography.colors.muted, DIVIDER_ALPHA);
    let has_image = changelog.image_url.is_some();
    let heading = heading(changelog, badge_label, platforms, has_image, cx);
    let hero = match changelog.image_url.as_deref() {
        Some(image_url) => div()
            .relative()
            .flex()
            .flex_none()
            .w_full()
            .overflow_hidden()
            .child(
                img(changelog_image_source(image_url))
                    .w_full()
                    .h(px(HERO_HEIGHT))
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(FADE_HEIGHT))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(FADE_HEIGHT * (1.0 - FADE_MID_FRACTION)))
                            .bg(linear_gradient(
                                GRADIENT_TOP_TO_BOTTOM,
                                linear_color_stop(with_alpha(surface, 0), 0.0),
                                linear_color_stop(with_alpha(surface, FADE_MID_ALPHA), 1.0),
                            )),
                    )
                    .child(div().w_full().h(px(FADE_HEIGHT * FADE_MID_FRACTION)).bg(
                        linear_gradient(
                            GRADIENT_TOP_TO_BOTTOM,
                            linear_color_stop(with_alpha(surface, FADE_MID_ALPHA), 0.0),
                            linear_color_stop(surface, 1.0),
                        ),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .px(theme_spacing(3.25))
                    .pb(theme_spacing(2.25))
                    .child(heading),
            ),
        None => div()
            .relative()
            .flex()
            .flex_none()
            .w_full()
            .px(theme_spacing(3.25))
            .pt(theme_spacing(3.25))
            .pb(theme_spacing(1.0))
            .child(header_glow(
                gpui::point(GLOW_RIGHT_CENTER.0, GLOW_RIGHT_CENTER.1),
                gpui::size(GLOW_RIGHT_RADII.0, GLOW_RIGHT_RADII.1),
                with_alpha(theme.colors.primary, GLOW_RIGHT_ALPHA),
                GLOW_RIGHT_END,
            ))
            .child(header_glow(
                gpui::point(GLOW_LEFT_CENTER.0, GLOW_LEFT_CENTER.1),
                gpui::size(GLOW_LEFT_RADII.0, GLOW_LEFT_RADII.1),
                with_alpha(theme.colors.primary, PRIMARY_SOFT_ALPHA),
                GLOW_LEFT_END,
            ))
            .child(heading),
    };
    let users = HashMap::new();
    let blocks = parse_markdown(&changelog.body);
    let body = markdown_renderer(
        &blocks,
        MarkdownContext {
            line_clamp: None,
            line_height: None,
            key: &format!("changelog-{}", changelog.id),
            rest,
            users: &users,
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color: theme.typography.colors.primary,
            font_weight: None,
            level: None,
            emoji_only: false,
            font_scale: account_settings_store::messages(cx).chat_font_scale,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
        },
        window,
        cx,
    );
    div().flex().flex_col().w_full().child(hero).child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.25))
            .px(theme_spacing(3.25))
            .pt(theme_spacing(if has_image { 0.5 } else { 1.75 }))
            .pb(theme_spacing(3.0))
            .child(
                div()
                    .id(SharedString::from(format!(
                        "changelog-body-{}",
                        changelog.id
                    )))
                    .flex()
                    .flex_col()
                    .w_full()
                    .map(|well| match body_max_height {
                        Some(max_height) => well.max_h(px(max_height)).overflow_y_scroll(),
                        None => well,
                    })
                    .p(theme_spacing(1.75))
                    .rounded(px(BODY_RADIUS))
                    .bg(with_alpha(theme.colors.neutral, BODY_WELL_ALPHA))
                    .border_1()
                    .border_color(divider)
                    .child(body),
            )
            .children(footer.map(|footer| {
                div()
                    .flex()
                    .flex_col()
                    .pt(theme_spacing(0.25))
                    .border_t_1()
                    .border_color(divider)
                    .child(footer)
            })),
    )
}
