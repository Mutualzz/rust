pub mod activity;
pub mod connections;
pub mod countdown;
pub mod divider;
pub mod draw;
pub mod embed;
pub mod gallery;
pub mod header;
pub mod image;
pub mod links;
pub mod media;
pub mod music;
pub mod mutual;
pub mod now_playing;
pub mod quote;
pub mod roles;
pub mod rotated_layer;
pub mod sticker;
pub mod text;

use std::collections::HashMap;

use gpui::{AnyElement, App, Div, Hsla, Pixels, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{TypographyLevel, parse_css_color, theme_spacing, with_alpha};

use crate::components::markdown::markdown_renderer::{
    MarkdownContext, PROFILE_MARKDOWN_LINE_HEIGHT, markdown_renderer,
};
use crate::components::markdown::text_effect::EffectPaint;

const SCRIM_ALPHA: u8 = 62;
pub const SCRIM_BACKDROP_BLUR: f32 = 12.0;
pub const SCRIM_BACKDROP_SATURATION: f32 = 1.2;
pub const GLASS_BACKDROP_SATURATION: f32 = 1.2;
const PROFILE_FONT_XS: f32 = 12.0;
const PROFILE_FONT_SM: f32 = 14.0;
const PROFILE_FONT_MD: f32 = 16.0;
const PROFILE_FONT_TITLE: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockScale(pub f32);

impl BlockScale {
    pub fn px(self, value: f32) -> Pixels {
        px(value * self.0)
    }

    pub fn spacing(self, factor: f32) -> Pixels {
        theme_spacing(factor) * self.0
    }

    pub fn font_xs(self) -> Pixels {
        self.px(PROFILE_FONT_XS)
    }

    pub fn font_sm(self) -> Pixels {
        self.px(PROFILE_FONT_SM)
    }

    pub fn font_md(self) -> Pixels {
        self.px(PROFILE_FONT_MD)
    }

    pub fn font_title(self) -> Pixels {
        self.px(PROFILE_FONT_TITLE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockTextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockFrame {
    pub scale: BlockScale,
    pub corner_radius: f32,
    pub padding: Option<f32>,
    pub glass: bool,
    pub glass_blur: Option<f32>,
    pub hide_outline: bool,
    pub text_align: Option<BlockTextAlign>,
    pub text_effect: Option<BlockTextEffect>,
    pub rotation: Option<f32>,
    pub border: Option<(f32, Hsla, bool)>,
    pub shadow: Option<BlockShadow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockShadow {
    pub offset_y: Pixels,
    pub blur: Pixels,
    pub spread: Pixels,
    pub color: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockTextEffect {
    pub kind: crate::components::markdown::text_effect::TextEffectKind,
    pub color: Option<Hsla>,
}

impl BlockFrame {
    pub fn padding_or(&self, default_factor: f32) -> Pixels {
        match self.padding {
            Some(padding) => self.scale.px(padding),
            None => self.scale.spacing(default_factor),
        }
    }

    pub fn radius(&self) -> Pixels {
        self.scale.px(self.corner_radius)
    }

    pub fn align(&self, element: Div) -> Div {
        match self.text_align {
            Some(BlockTextAlign::Center) => element.text_center(),
            Some(BlockTextAlign::Right) => element.text_right(),
            _ => element,
        }
    }
}

pub struct BlockContext<'a> {
    pub key: &'a str,
    pub rest: &'a RestClient,
    pub owner_id: &'a str,
    pub owner: &'a mutualzz_protocol::User,
    pub profile: &'a mutualzz_protocol::UserProfile,
    pub status: &'a str,
    pub opened_at: std::time::Instant,
    pub client_state: &'a gpui::Entity<mutualzz_client::ClientState>,
    pub editing: bool,
    pub display_name_override: Option<&'a str>,
    pub avatar_hash_override: Option<&'a str>,
    pub pronouns_override: Option<Option<&'a str>>,
}

pub struct BackgroundFill {
    pub color: Hsla,
    pub scrim: bool,
}

pub fn background_fill(background_color: Option<&str>, cx: &App) -> Option<BackgroundFill> {
    match background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(color) => parse_css_color(color).map(|color| BackgroundFill {
            color,
            scrim: false,
        }),
        None => Some(BackgroundFill {
            color: with_alpha(cx.theme().colors.surface.solid(), SCRIM_ALPHA),
            scrim: true,
        }),
    }
}

pub fn background_fill_layer(fill: BackgroundFill, frame: &BlockFrame) -> Div {
    div()
        .absolute()
        .inset_0()
        .bg(fill.color)
        .when(fill.scrim && !frame.glass, |layer| {
            layer
                .backdrop_blur(frame.scale.px(SCRIM_BACKDROP_BLUR))
                .backdrop_saturate(SCRIM_BACKDROP_SATURATION)
        })
}

pub fn without_outline<Element: gpui::Styled>(element: Element, frame: &BlockFrame) -> Element {
    if frame.hide_outline {
        element.border_0().shadow(Vec::new())
    } else {
        element
    }
}

pub fn with_glass_blur<Element: gpui::Styled>(element: Element, frame: &BlockFrame) -> Element {
    match frame.glass_blur.filter(|_| frame.glass) {
        Some(blur) => element
            .backdrop_blur(frame.scale.px(blur))
            .backdrop_saturate(GLASS_BACKDROP_SATURATION),
        None => element,
    }
}

pub fn profile_markdown(
    source: &str,
    key: &str,
    font_size: Pixels,
    text_effect: Option<BlockTextEffect>,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let blocks = parse_markdown_with_role(source, MarkdownRole::Profile);
    let users = HashMap::new();
    let theme = cx.theme();
    let text_color = theme.typography.colors.primary;
    let block_effect = text_effect.map(|effect| EffectPaint {
        kind: effect.kind,
        effect_color: effect.color.unwrap_or(theme.colors.primary),
        base_text_color: text_color,
        reduced_motion: mutualzz_ui::reduced_motion(),
        hovered_since: Some(context.opened_at),
    });
    markdown_renderer(
        &blocks,
        MarkdownContext {
            key,
            rest: context.rest,
            users: &users,
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color,
            font_weight: None,
            level: None,
            emoji_only: false,
            font_scale: f32::from(font_size) / TypographyLevel::BodyMd.style().font_size,
            on_open_profile: None,
            block_effect,
            block_fill: None,
            line_clamp: None,
            line_height: Some(PROFILE_MARKDOWN_LINE_HEIGHT),
        },
        window,
        cx,
    )
}

pub fn image_pixel_size(url: &str, window: &mut Window, cx: &mut App) -> Option<(f32, f32)> {
    let resource = gpui::Resource::Uri(gpui::SharedUri::from(url.to_owned()));
    let image = window
        .use_asset::<gpui::ImgResourceLoader>(&resource, cx)?
        .ok()?;
    let size = image.size(0);
    let width = size.width.0 as f32;
    let height = size.height.0 as f32;
    (width > 0.0 && height > 0.0).then_some((width, height))
}

pub fn element_key(context: &BlockContext, suffix: &str) -> SharedString {
    format!("{}-{suffix}", context.key).into()
}

pub fn full_block() -> Div {
    div().relative().flex().size_full().min_w_0().min_h_0()
}

const HEADER_ICON_SIZE: f32 = 18.0;

pub fn block_surface(
    frame: &BlockFrame,
    background_color: Option<&str>,
    normal_elevation: i8,
    cx: &App,
) -> mutualzz_ui::Surface {
    let fill = background_fill(background_color, cx);
    let surface = crate::components::paper::paper(
        mutualzz_ui::PaperProps {
            elevation: crate::components::paper::embossed(5, normal_elevation),
            ..crate::components::paper::default_props()
        },
        cx,
    );
    let surface = if frame.glass {
        surface.bg(gpui::transparent_black()).shadow(Vec::new())
    } else {
        surface
    };
    with_glass_blur(without_outline(surface, frame), frame)
        .relative()
        .size_full()
        .rounded(frame.radius())
        .overflow_hidden()
        .children(fill.map(|fill| background_fill_layer(fill, frame)))
}

pub fn block_title(icon: gpui_phosphor::IconName, title: &str, scale: BlockScale) -> Div {
    div()
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(scale.spacing(1.0))
        .child(
            gpui_phosphor::Icon::new(icon)
                .weight(gpui_phosphor::Weight::Fill)
                .size(scale.px(HEADER_ICON_SIZE)),
        )
        .child(
            div()
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(scale.font_sm())
                .child(title.to_owned()),
        )
}

pub fn muted_note(text: impl Into<SharedString>, opacity: f32, scale: BlockScale) -> Div {
    div()
        .relative()
        .text_size(scale.font_sm())
        .opacity(opacity)
        .child(text.into())
}
