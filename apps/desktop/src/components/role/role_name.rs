use std::collections::HashMap;
use std::time::Instant;

use gpui::{AnyElement, App, Hsla, SharedString, Window, div, prelude::*};
use mutualzz_client::markdown::{
    MarkdownBlock, MarkdownInline, MarkdownRole, parse_markdown_with_role,
};
use mutualzz_client::{role_name_plain, strip_role_name_style_tags};
use mutualzz_protocol::DisplayNameStyle;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_css_color};

use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};
use crate::components::profile::display_name::{NameFill, resolve_name_fill};
use crate::stores::rest_client_store;

pub struct RoleNameProps<'a> {
    pub id: SharedString,
    pub name: &'a str,
    pub text_color: Hsla,
    pub level: Option<TypographyLevel>,
    pub name_style: Option<&'a DisplayNameStyle>,
    pub prefix: Option<&'a str>,
    pub font_scale: f32,
    pub font_weight: Option<gpui::FontWeight>,
}

pub fn role_name(props: RoleNameProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(rest) = rest_client_store::get(cx) else {
        let block = match props.level {
            Some(level) => div().typography(level),
            None => div(),
        };
        return block
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_color(props.text_color)
            .child(format!(
                "{}{}",
                props.prefix.unwrap_or_default(),
                role_name_plain(props.name)
            ))
            .into_any_element();
    };

    let mut inlines = Vec::new();
    if let Some(prefix) = props.prefix {
        inlines.push(MarkdownInline::Text(prefix.to_owned()));
    }
    for block in
        parse_markdown_with_role(&strip_role_name_style_tags(props.name), MarkdownRole::Label)
    {
        if let MarkdownBlock::Paragraph(children) | MarkdownBlock::Inline(children) = block {
            inlines.extend(children);
        }
    }
    let blocks = [MarkdownBlock::Paragraph(inlines)];

    let hover = props.name_style.map(|_style| {
        window.use_keyed_state(
            SharedString::from(format!("{}-hover", props.id)),
            cx,
            |_window, _cx| Option::<Instant>::None,
        )
    });
    let hovered_since = hover.as_ref().and_then(|hover| *hover.read(cx));

    let fill = resolve_name_fill(props.name_style);
    let solid = match &fill {
        Some(NameFill::Solid(color)) => Some(*color),
        Some(NameFill::Gradient(gradient)) => gradient.first_color(),
        None => None,
    };
    let effect = props
        .name_style
        .and_then(|style| style.effect.as_deref())
        .and_then(TextEffectKind::from_name);
    let theme = cx.theme();
    let block_effect = effect.map(|kind| EffectPaint {
        kind,
        effect_color: props
            .name_style
            .and_then(|style| style.effect_color.as_deref())
            .and_then(parse_css_color)
            .or(match fill {
                Some(NameFill::Solid(color)) => Some(color),
                _ => None,
            })
            .unwrap_or(theme.colors.primary),
        base_text_color: solid.unwrap_or(props.text_color),
        reduced_motion: mutualzz_ui::reduced_motion(),
        hovered_since,
    });
    let block_fill = match (&fill, effect) {
        (Some(NameFill::Gradient(gradient)), None) => Some(gradient.clone()),
        _ => None,
    };
    let text_color = match effect {
        Some(kind) if kind.is_animated() => props.text_color,
        _ => solid.unwrap_or(props.text_color),
    };

    let key = props.id.to_string();
    let rendered = markdown_renderer(
        &blocks,
        MarkdownContext {
            key: &key,
            rest: &rest,
            users: &HashMap::new(),
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color,
            font_weight: props.font_weight,
            level: props.level,
            emoji_only: false,
            font_scale: props.font_scale,
            on_open_profile: None,
            block_effect,
            block_fill,
            line_clamp: Some(1),
            line_height: None,
        },
        window,
        cx,
    );

    let Some(hover) = hover else {
        return rendered;
    };
    div()
        .id(props.id)
        .flex()
        .min_w_0()
        .on_hover(move |hovered, _window, cx| {
            let hovered = *hovered;
            hover.update(cx, |since, cx| {
                *since = hovered.then(Instant::now);
                cx.notify();
            });
        })
        .child(rendered)
        .into_any_element()
}

#[derive(IntoElement)]
pub struct RoleName {
    id: SharedString,
    name: String,
    text_color: Hsla,
    level: Option<TypographyLevel>,
    name_style: Option<DisplayNameStyle>,
    prefix: Option<&'static str>,
    font_scale: f32,
    font_weight: Option<gpui::FontWeight>,
}

impl RoleName {
    pub fn new(id: impl Into<SharedString>, name: impl Into<String>, text_color: Hsla) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            text_color,
            level: None,
            name_style: None,
            prefix: None,
            font_scale: 1.0,
            font_weight: None,
        }
    }

    pub fn font_weight(mut self, font_weight: gpui::FontWeight) -> Self {
        self.font_weight = Some(font_weight);
        self
    }

    pub fn font_size(mut self, font_size: gpui::Pixels) -> Self {
        self.font_scale = f32::from(font_size) / TypographyLevel::BodyMd.style().font_size;
        self
    }

    pub fn level(mut self, level: TypographyLevel) -> Self {
        self.level = Some(level);
        self
    }

    pub fn name_style(mut self, name_style: Option<DisplayNameStyle>) -> Self {
        self.name_style = name_style;
        self
    }

    pub fn prefix(mut self, prefix: &'static str) -> Self {
        self.prefix = Some(prefix);
        self
    }
}

impl RenderOnce for RoleName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        role_name(
            RoleNameProps {
                id: self.id,
                name: &self.name,
                text_color: self.text_color,
                level: self.level,
                name_style: self.name_style.as_ref(),
                prefix: self.prefix,
                font_scale: self.font_scale,
                font_weight: self.font_weight,
            },
            window,
            cx,
        )
    }
}
