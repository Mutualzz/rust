use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, FontWeight, ObjectFit, Pixels, Window, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{
    ComposerAtomKind, InputBlockKind, InputCodeLineKind, composer_atoms, input_block_markers,
    input_block_prefixes, input_blocks, input_leaves, is_input_block_prefix,
};
use mutualzz_protocol::{Role, User};
use mutualzz_ui::{
    ActiveTheme, InputAtoms, InputDecoration, InputLineStyle, InputTextMetrics, InputTextStyle,
};
use mutualzz_ui_core::{ThemeKind, TypographyLevel, darken, with_alpha};

use super::leaf::{code_theme_type, leaf_decorations};

use crate::components::markdown::mention::{default_mention, role_mention, user_mention};
use crate::stores::expression_store::{self, ExpressionLookup};

const EMOJI_SIZE_EM: f32 = 1.2;
const CODE_FONT_SCALE: f32 = 0.92;
const CODE_PADDING_X_EM: f32 = 0.6;
const CODE_PADDING_Y_EM: f32 = 0.2;
const CODE_RADIUS: f32 = 6.0;
const CODE_BORDER_ALPHA: u8 = 35;
const CODE_DARK_DARKEN_RATIO: f32 = 0.08;
const QUOTE_BORDER_WIDTH: f32 = 4.0;
const QUOTE_PADDING_EM: f32 = 0.5;
const BORDER_WIDTH: f32 = 1.0;

pub type UserLookup = Rc<dyn Fn(&str, &App) -> Option<User>>;
pub type RoleLookup = Rc<dyn Fn(&str, &App) -> Option<Role>>;

pub struct MarkdownInputElements {
    rest: RestClient,
    lookup_user: UserLookup,
    lookup_role: RoleLookup,
    effect_hover: RefCell<Option<(Range<usize>, Instant)>>,
}

impl MarkdownInputElements {
    pub fn new(rest: RestClient, lookup_user: UserLookup, lookup_role: RoleLookup) -> Self {
        Self {
            rest,
            lookup_user,
            lookup_role,
            effect_hover: RefCell::new(None),
        }
    }
}

fn emoji_box(url: Option<String>, size: Pixels) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .size(size)
        .children(url.map(|url| img(url).size_full().object_fit(ObjectFit::Contain)))
        .into_any_element()
}

fn heading_level(level: u8) -> TypographyLevel {
    match level {
        1 => TypographyLevel::H3,
        2 => TypographyLevel::H4,
        _ => TypographyLevel::H5,
    }
}

fn code_line_style(kind: InputCodeLineKind, metrics: InputTextMetrics, cx: &App) -> InputLineStyle {
    let theme = cx.theme();
    let font_size = metrics.font_size * CODE_FONT_SCALE;
    let surface = theme.colors.surface.solid();
    let background = if theme.kind == ThemeKind::Dark {
        darken(surface, CODE_DARK_DARKEN_RATIO)
    } else {
        surface
    };
    let edge = px(BORDER_WIDTH);
    let mut style = InputLineStyle {
        font_size: Some(font_size),
        line_height: Some(metrics.line_height * CODE_FONT_SCALE),
        padding_left: font_size * CODE_PADDING_X_EM,
        padding_right: font_size * CODE_PADDING_X_EM,
        border_left: edge,
        border_right: edge,
        border_color: Some(with_alpha(theme.colors.neutral, CODE_BORDER_ALPHA)),
        background: Some(background),
        ..InputLineStyle::default()
    };
    match kind {
        InputCodeLineKind::FenceOpen => {
            style.border_top = edge;
            style.radius_top = px(CODE_RADIUS);
            style.padding_top = font_size * CODE_PADDING_Y_EM;
        }
        InputCodeLineKind::FenceClose => {
            style.border_bottom = edge;
            style.radius_bottom = px(CODE_RADIUS);
            style.padding_bottom = font_size * CODE_PADDING_Y_EM;
        }
        InputCodeLineKind::Code => {}
    }
    style
}

fn heading_line_style(level: u8, cx: &App) -> InputLineStyle {
    let typography = cx.theme().typography.levels.get(heading_level(level));
    InputLineStyle {
        font_size: Some(px(typography.font_size)),
        line_height: Some(px(typography.font_size * typography.line_height)),
        ..InputLineStyle::default()
    }
}

fn quote_line_style(metrics: InputTextMetrics, cx: &App) -> InputLineStyle {
    InputLineStyle {
        border_left: px(QUOTE_BORDER_WIDTH),
        border_color: Some(cx.theme().typography.colors.muted),
        padding_left: metrics.font_size * QUOTE_PADDING_EM,
        ..InputLineStyle::default()
    }
}

fn bold_headings(text: &str, decorations: &mut Vec<InputDecoration>) {
    let headings: Vec<Range<usize>> = input_blocks(text)
        .into_iter()
        .filter(|block| matches!(block.kind, InputBlockKind::Heading(_)))
        .map(|block| block.range)
        .collect();
    if headings.is_empty() {
        return;
    }
    for (range, style) in decorations.iter_mut() {
        if style.font_weight.is_none()
            && headings
                .iter()
                .any(|heading| heading.start <= range.start && range.end <= heading.end)
        {
            style.font_weight = Some(FontWeight::BOLD);
        }
    }
    let mut gaps = Vec::new();
    for heading in headings {
        let mut cursor = heading.start;
        for (range, _style) in decorations
            .iter()
            .filter(|(range, _style)| heading.start <= range.start && range.end <= heading.end)
        {
            if range.start > cursor {
                gaps.push(cursor..range.start);
            }
            cursor = cursor.max(range.end);
        }
        if cursor < heading.end {
            gaps.push(cursor..heading.end);
        }
    }
    decorations.extend(gaps.into_iter().map(|gap| {
        (
            gap,
            InputTextStyle {
                font_weight: Some(FontWeight::BOLD),
                ..InputTextStyle::default()
            },
        )
    }));
    decorations.sort_by_key(|(range, _style)| range.start);
}

impl InputAtoms for MarkdownInputElements {
    fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        let mut ranges: Vec<Range<usize>> = composer_atoms(text)
            .into_iter()
            .map(|atom| atom.range)
            .chain(input_block_prefixes(text))
            .collect();
        ranges.sort_by_key(|range| range.start);
        ranges
    }

    fn render(&self, source: &str, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if is_input_block_prefix(source) {
            return Some(div().w(px(0.0)).h(px(0.0)).into_any_element());
        }
        let atom = composer_atoms(source).into_iter().next()?;
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let emoji_size = font_size * EMOJI_SIZE_EM;
        match atom.kind {
            ComposerAtomKind::Emoji { url, .. } => Some(emoji_box(Some(url), emoji_size)),
            ComposerAtomKind::CustomEmoji { id, .. } => {
                match expression_store::lookup(&id, &self.rest, cx) {
                    ExpressionLookup::Found(expression) => Some(emoji_box(
                        Some(self.rest.expression_url(&expression)),
                        emoji_size,
                    )),
                    ExpressionLookup::Pending => Some(emoji_box(None, emoji_size)),
                    ExpressionLookup::Missing => None,
                }
            }
            ComposerAtomKind::UserMention(user_id) => {
                let user = (self.lookup_user)(&user_id, cx)?;
                Some(user_mention(
                    gpui::SharedString::from(format!("composer-mention-{user_id}")),
                    &user,
                    user.display_name(),
                    &self.rest,
                    window,
                    cx,
                ))
            }
            ComposerAtomKind::Everyone => Some(default_mention("everyone", cx)),
            ComposerAtomKind::Here => Some(default_mention("here", cx)),
            ComposerAtomKind::RoleMention(role_id) => {
                let role = (self.lookup_role)(&role_id, cx)?;
                Some(role_mention(&role, cx))
            }
        }
    }

    fn decorations(&self, text: &str, hovered: Option<usize>, cx: &App) -> Vec<InputDecoration> {
        let leaves = input_leaves(text, code_theme_type(cx));
        let hovered_effect = hovered.and_then(|offset| {
            leaves
                .iter()
                .filter_map(|span| span.leaf.effect_range.clone())
                .find(|range| range.start <= offset && offset <= range.end)
        });
        let hovered_since = {
            let mut effect_hover = self.effect_hover.borrow_mut();
            match hovered_effect {
                Some(range) => {
                    let since = match effect_hover.as_ref() {
                        Some((previous, since)) if *previous == range => *since,
                        _ => Instant::now(),
                    };
                    *effect_hover = Some((range.clone(), since));
                    Some((range, since))
                }
                None => {
                    *effect_hover = None;
                    None
                }
            }
        };
        let mut decorations: Vec<InputDecoration> = leaves
            .into_iter()
            .flat_map(|span| {
                let since = hovered_since
                    .as_ref()
                    .filter(|(range, _since)| span.leaf.effect_range.as_ref() == Some(range))
                    .map(|(_range, since)| *since);
                leaf_decorations(text, span.range, &span.leaf, since, cx)
            })
            .collect();
        let marker = InputTextStyle {
            font_weight: Some(FontWeight::NORMAL),
            color: Some(cx.theme().typography.colors.secondary),
            ..InputTextStyle::default()
        };
        decorations.extend(
            input_block_markers(text)
                .into_iter()
                .map(|range| (range, marker.clone())),
        );
        decorations.sort_by_key(|(range, _style)| range.start);
        bold_headings(text, &mut decorations);
        decorations
    }

    fn line_styles(
        &self,
        text: &str,
        metrics: InputTextMetrics,
        cx: &App,
    ) -> Vec<Option<InputLineStyle>> {
        input_blocks(text)
            .into_iter()
            .map(|block| match block.kind {
                InputBlockKind::Line => None,
                InputBlockKind::Heading(level) => Some(heading_line_style(level, cx)),
                InputBlockKind::Quote => Some(quote_line_style(metrics, cx)),
                InputBlockKind::Code(kind) => Some(code_line_style(kind, metrics, cx)),
            })
            .collect()
    }
}
