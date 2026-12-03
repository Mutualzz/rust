use mutualzz_i18n::t;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, Window, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::parse_markdown;
use mutualzz_client::{Changelog, RestClient};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing, with_alpha,
};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::paper::{self, paper};
use crate::stores::account_settings_store;

const CARD_MAX_WIDTH: f32 = 600.0;
const CARD_RADIUS: f32 = 20.0;
const CARD_ELEVATION: i8 = 3;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const HERO_HEIGHT: f32 = 280.0;
const FADE_HEIGHT: f32 = 140.0;
const FADE_MID_FRACTION: f32 = 0.42;
const FADE_MID_ALPHA: u8 = 55;
const GRADIENT_TOP_TO_BOTTOM: f32 = 180.0;
const PRIMARY_SOFT_ALPHA: u8 = 12;
const PILL_BACKDROP_BLUR: f32 = 8.0;
const GLOW_LEFT_CENTER: (f32, f32) = (0.12, -0.1);
const GLOW_LEFT_RADII: (f32, f32) = (0.9, 1.2);
const GLOW_LEFT_END: f32 = 0.58;
const GLOW_RIGHT_CENTER: (f32, f32) = (1.0, 0.0);
const GLOW_RIGHT_RADII: (f32, f32) = (0.7, 0.9);
const GLOW_RIGHT_ALPHA: u8 = 8;
const GLOW_RIGHT_END: f32 = 0.55;

fn header_glow(
    center: gpui::Point<f32>,
    radii: gpui::Size<f32>,
    color: gpui::Hsla,
    end: f32,
) -> gpui::Div {
    div().absolute().inset_0().bg(gpui::radial_gradient(
        center,
        Some(radii),
        gpui::linear_color_stop(color, 0.0),
        gpui::linear_color_stop(gpui::Hsla { a: 0.0, ..color }, end),
    ))
}
const PRIMARY_SOFT_BORDER_ALPHA: u8 = 26;
const META_PILL_ALPHA: u8 = 12;
const FOOTER_BORDER_ALPHA: u8 = 14;
const BODY_WELL_ALPHA: u8 = 6;
const SPARKLE_SIZE: f32 = 13.0;
const PILL_RADIUS: f32 = 999.0;
const TITLE_LINE_HEIGHT: f32 = 1.2;
const BODY_MAX_HEIGHT: f32 = 360.0;
const BODY_RADIUS: f32 = 14.0;
const BUTTON_MARGIN_TOP: f32 = 14.0;
const BUTTON_MIN_HEIGHT: f32 = 46.0;

pub type WhatsNewAck = Rc<dyn Fn(&mut Window, &mut App)>;

fn meta_row(changelog: &Changelog, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let muted = theme.typography.colors.muted;
    let published = chrono::DateTime::parse_from_rfc3339(&changelog.published_at)
        .map(|time| {
            mutualzz_client::date_format::format_date(
                "MMM D, YYYY",
                &time.with_timezone(&chrono::Local),
            )
        })
        .unwrap_or_default();
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.5))
                .px(theme_spacing(1.1))
                .py(theme_spacing(0.4))
                .rounded(px(PILL_RADIUS))
                .bg(with_alpha(primary, PRIMARY_SOFT_ALPHA))
                .backdrop_blur(px(PILL_BACKDROP_BLUR))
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
                        .letter_spacing(gpui::LetterSpacing::Em(0.03))
                        .child(t("common:whatsNew.title")),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .font_weight(FontWeight::MEDIUM)
                .child(published),
        )
        .children(changelog.desktop_rust_version.clone().map(|version| {
            div()
                .px(theme_spacing(0.9))
                .py(theme_spacing(0.35))
                .rounded(px(PILL_RADIUS))
                .bg(with_alpha(theme.colors.neutral, META_PILL_ALPHA))
                .backdrop_blur(px(PILL_BACKDROP_BLUR))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("v{version}")),
                )
        }))
        .into_any_element()
}

fn title(changelog: &Changelog) -> AnyElement {
    div()
        .typography(TypographyLevel::H4)
        .font_weight(FontWeight::BOLD)
        .line_height(relative(TITLE_LINE_HEIGHT))
        .child(changelog.title.clone())
        .into_any_element()
}

pub fn whats_new_modal(
    changelog: &Changelog,
    rest: &RestClient,
    on_ack: WhatsNewAck,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let footer_border = with_alpha(theme.typography.colors.muted, FOOTER_BORDER_ALPHA);
    let has_image = changelog.image_url.is_some();
    let hero = match changelog.image_url.clone() {
        Some(image_url) => div()
            .relative()
            .flex()
            .flex_none()
            .w_full()
            .overflow_hidden()
            .child(
                img(SharedString::from(image_url))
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
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .px(theme_spacing(3.25))
                    .pb(theme_spacing(2.25))
                    .child(meta_row(changelog, cx))
                    .child(title(changelog)),
            )
            .into_any_element(),
        None => div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .items_start()
            .w_full()
            .gap(theme_spacing(1.0))
            .px(theme_spacing(3.25))
            .pt(theme_spacing(3.25))
            .pb(theme_spacing(1.0))
            .child(header_glow(
                gpui::point(GLOW_RIGHT_CENTER.0, GLOW_RIGHT_CENTER.1),
                gpui::size(GLOW_RIGHT_RADII.0, GLOW_RIGHT_RADII.1),
                with_alpha(cx.theme().colors.primary, GLOW_RIGHT_ALPHA),
                GLOW_RIGHT_END,
            ))
            .child(header_glow(
                gpui::point(GLOW_LEFT_CENTER.0, GLOW_LEFT_CENTER.1),
                gpui::size(GLOW_LEFT_RADII.0, GLOW_LEFT_RADII.1),
                with_alpha(cx.theme().colors.primary, PRIMARY_SOFT_ALPHA),
                GLOW_LEFT_END,
            ))
            .child(meta_row(changelog, cx))
            .child(title(changelog))
            .into_any_element(),
    };
    let users = HashMap::new();
    let blocks = parse_markdown(&changelog.body);
    let body = markdown_renderer(
        &blocks,
        MarkdownContext {
            line_clamp: None,
            line_height: None,
            key: &format!("whats-new-{}", changelog.id),
            rest,
            users: &users,
            member_names: None,
            roles: &[],
            text_color: theme.typography.colors.primary,
            level: None,
            emoji_only: false,
            font_scale: account_settings_store::messages(cx).chat_font_scale,
            on_open_profile: None,
            block_effect: None,
        },
        window,
        cx,
    );
    paper(
        PaperProps {
            color: ColorValue::Theme(Color::Neutral),
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .max_w(px(CARD_MAX_WIDTH))
    .rounded(px(CARD_RADIUS))
    .overflow_hidden()
    .child(hero)
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.25))
            .px(theme_spacing(3.25))
            .pt(theme_spacing(if has_image { 0.5 } else { 1.75 }))
            .pb(theme_spacing(3.0))
            .child(
                div()
                    .id("whats-new-body")
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_h(px(BODY_MAX_HEIGHT))
                    .overflow_y_scroll()
                    .p(theme_spacing(1.75))
                    .rounded(px(BODY_RADIUS))
                    .bg(with_alpha(theme.colors.neutral, BODY_WELL_ALPHA))
                    .border_1()
                    .border_color(footer_border)
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(theme_spacing(0.25))
                    .border_t_1()
                    .border_color(footer_border)
                    .child(
                        div()
                            .mt(px(BUTTON_MARGIN_TOP))
                            .min_h(px(BUTTON_MIN_HEIGHT))
                            .flex()
                            .flex_col()
                            .child(
                                Button::new(
                                    "whats-new-ack",
                                    t("common:gotIt"),
                                    ButtonProps {
                                        variant: Variant::Solid,
                                        color: Color::Primary.into(),
                                        expand: true,
                                        size: SizeValue::Size(Size::Lg),
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(move |_event, window, cx| on_ack(window, cx)),
                            ),
                    ),
            ),
    )
    .into_any_element()
}
