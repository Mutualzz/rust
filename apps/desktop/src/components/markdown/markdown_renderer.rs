use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, ObjectFit, SharedString, Stateful, Window, div, img,
    prelude::*, px, relative,
};
use mutualzz_client::RestClient;
use mutualzz_client::app_url::parse_app_url;
use mutualzz_client::markdown::{MarkdownBlock, MarkdownInline, MentionKind};
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, hex};

use crate::components::markdown::blockquote::blockquote;
use crate::components::markdown::code_block::code_block;
use crate::components::markdown::emoji_preview::{EmojiPreview, emoji_with_preview};
use crate::components::markdown::line_clamp::{
    ClampMeasure, ClampRun, ClampState, ELLIPSIS, decide_cut,
};
use crate::components::markdown::link_pill::{app_link, channel_link, unknown_mention};
use crate::components::markdown::mention::{default_mention, role_mention, user_mention};
use crate::components::markdown::spoiler::spoiler;
use crate::components::markdown::text_animation::{
    AnimationPaint, MAX_ANIMATED_LETTERS, TextAnimationKind, split_letters,
};
use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};
use crate::components::markdown::timestamp::timestamp_words;
use crate::stores::expression_store::{self, ExpressionLookup};
use crate::stores::{client_state_store, link_resolver_store};

pub const PROFILE_MARKDOWN_LINE_HEIGHT: f32 = 1.45;

const LIST_MARGIN_EM: f32 = 0.5;
const LIST_INDENT_EM: f32 = 1.5;
const LIST_ITEM_GAP_EM: f32 = 0.35;
const LIST_MARKER_GAP_EM: f32 = 0.4;
const ZERO_WIDTH_SPACE: &str = "\u{200b}";
const SMALL_TEXT_EM: f32 = 0.8;
const EMOJI_SIZE_EM: f32 = 1.2;
const EMOJI_ONLY_SIZE_EM: f32 = 2.25;
const PILL_BASELINE_DROP: f32 = 2.5;
const EMOJI_BASELINE_DROP: f32 = 4.0;

#[derive(Clone, Copy)]
pub struct MarkdownLook {
    pub role: mutualzz_client::markdown::MarkdownRole,
    pub level: Option<TypographyLevel>,
    pub text_color: Hsla,
}

pub struct MarkdownContext<'a> {
    pub key: &'a str,
    pub rest: &'a RestClient,
    pub users: &'a HashMap<String, User>,
    pub member_names: Option<&'a HashMap<String, String>>,
    pub member_cosmetics: Option<&'a HashMap<String, mutualzz_protocol::EquippedCosmetics>>,
    pub roles: &'a [mutualzz_protocol::Role],
    pub text_color: Hsla,
    pub font_weight: Option<FontWeight>,
    pub level: Option<TypographyLevel>,
    pub emoji_only: bool,
    pub font_scale: f32,
    pub on_open_profile: Option<crate::routes::authenticated::ProfilePopoutOpener>,
    pub block_effect: Option<EffectPaint>,
    pub block_fill: Option<mutualzz_ui_core::GradientFill>,
    pub line_clamp: Option<usize>,
    pub line_height: Option<f32>,
}

impl MarkdownContext<'_> {
    fn base_font_size(&self) -> f32 {
        match self.level {
            Some(level) => level.style().font_size,
            None => TypographyLevel::BodyMd.style().font_size * self.font_scale,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct InlineStyle {
    bold: bool,
    semibold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    monospace: bool,
    small: bool,
    color: Option<Hsla>,
}

#[derive(Debug, Clone, Copy, Default)]
struct EffectHover {
    hovered_pieces: usize,
    since: Option<Instant>,
}

#[derive(Clone)]
struct ActiveEffect {
    paint: EffectPaint,
    total_characters: usize,
    consumed: usize,
    hover: Option<gpui::Entity<EffectHover>>,
}

struct ActiveAnimation {
    paint: AnimationPaint,
    hover: gpui::Entity<EffectHover>,
    next_letter: usize,
    per_letter: bool,
}

fn track_hover(hover: &gpui::Entity<EffectHover>, hovered: bool, cx: &mut App) {
    hover.update(cx, |state, cx| {
        if hovered {
            state.hovered_pieces += 1;
            state.since.get_or_insert_with(Instant::now);
        } else {
            state.hovered_pieces = state.hovered_pieces.saturating_sub(1);
            if state.hovered_pieces == 0 {
                state.since = None;
            }
        }
        cx.notify();
    });
}

fn fill_text(fill: &mut ActiveFill, text: &str) -> gpui::StyledText {
    let total = fill.total_characters.max(1) as f32;
    let first_character = fill.consumed;
    fill.consumed += text.chars().count();
    let highlights: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = text
        .char_indices()
        .enumerate()
        .filter_map(|(position, (byte_index, character))| {
            let fraction = (first_character + position) as f32 / total + 0.5 / total;
            fill.gradient.sample(fraction).map(|color| {
                (
                    byte_index..byte_index + character.len_utf8(),
                    gpui::HighlightStyle {
                        color: Some(color),
                        ..gpui::HighlightStyle::default()
                    },
                )
            })
        })
        .collect();
    gpui::StyledText::new(text.to_owned()).with_highlights(highlights)
}

struct FlowLine {
    pieces: Vec<AnyElement>,
    indices: Vec<Option<usize>>,
}

struct Flow<'a, 'b> {
    context: &'b MarkdownContext<'a>,
    clamp: Option<&'b ClampRun>,
    lines: Vec<FlowLine>,
    pieces: Vec<AnyElement>,
    piece_indices: Vec<Option<usize>>,
    line_has_content: bool,
    next_id: usize,
    effect: Option<ActiveEffect>,
    fill: Option<ActiveFill>,
    animation: Option<ActiveAnimation>,
}

struct ActiveFill {
    gradient: mutualzz_ui_core::GradientFill,
    total_characters: usize,
    consumed: usize,
}

fn count_characters(inlines: &[MarkdownInline]) -> usize {
    inlines
        .iter()
        .map(|inline| match inline {
            MarkdownInline::Text(text) | MarkdownInline::Code(text) => text.chars().count(),
            inline => count_characters(inline.children()),
        })
        .sum()
}

impl<'a, 'b> Flow<'a, 'b> {
    fn new(context: &'b MarkdownContext<'a>, clamp: Option<&'b ClampRun>) -> Self {
        Self {
            context,
            clamp,
            lines: Vec::new(),
            pieces: Vec::new(),
            piece_indices: Vec::new(),
            line_has_content: false,
            next_id: 0,
            effect: context.block_effect.map(|paint| ActiveEffect {
                paint,
                total_characters: 0,
                consumed: 0,
                hover: None,
            }),
            fill: context.block_fill.clone().map(|gradient| ActiveFill {
                gradient,
                total_characters: 0,
                consumed: 0,
            }),
            animation: None,
        }
    }

    fn element_id(&mut self, prefix: &str) -> SharedString {
        self.next_id += 1;
        SharedString::from(format!("md-{prefix}-{}-{}", self.context.key, self.next_id))
    }

    fn next_index(&self) -> Option<usize> {
        self.clamp.map(ClampRun::allocate)
    }

    fn is_cut(&self, index: Option<usize>) -> bool {
        self.clamp
            .zip(index)
            .is_some_and(|(clamp, index)| clamp.is_cut(index))
    }

    fn place(&mut self, element: AnyElement, index: Option<usize>) {
        let hidden = self
            .clamp
            .zip(index)
            .is_some_and(|(clamp, index)| clamp.is_hidden(index));
        let element = if hidden {
            div()
                .flex_none()
                .invisible()
                .child(element)
                .into_any_element()
        } else {
            element
        };
        self.pieces.push(element);
        self.piece_indices.push(index);
        if self.is_cut(index) {
            self.pieces.push(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(ELLIPSIS)
                    .into_any_element(),
            );
            self.piece_indices.push(None);
        }
        self.line_has_content = true;
    }

    fn take_line(&mut self) -> FlowLine {
        FlowLine {
            pieces: std::mem::take(&mut self.pieces),
            indices: std::mem::take(&mut self.piece_indices),
        }
    }

    fn push_text(&mut self, text: &str, style: InlineStyle, link: Option<&str>, cx: &App) {
        let info = cx.theme().colors.info;
        let mut piece_start = 0;
        let mut seen_space = false;
        for (index, character) in text.char_indices() {
            if character.is_whitespace() {
                seen_space = true;
                continue;
            }
            if seen_space {
                self.push_piece(&text[piece_start..index], style, link, info);
                piece_start = index;
                seen_space = false;
            }
        }
        if piece_start < text.len() {
            self.push_piece(&text[piece_start..], style, link, info);
        }
    }

    fn push_piece(&mut self, piece: &str, style: InlineStyle, link: Option<&str>, info: Hsla) {
        let index = self.next_index();
        let piece = if self.is_cut(index) {
            piece.trim_end()
        } else {
            piece
        };
        let spacer;
        let piece = if !piece.is_empty() && piece.trim().is_empty() {
            spacer = "\u{a0}".repeat(piece.chars().count());
            spacer.as_str()
        } else {
            piece
        };
        let color = if link.is_some() {
            Some(info)
        } else {
            style.color
        };
        let styled = move || {
            div()
                .flex_none()
                .whitespace_nowrap()
                .when(style.bold, |piece| piece.font_weight(FontWeight::BOLD))
                .when(style.semibold && !style.bold, |piece| {
                    piece.font_weight(FontWeight::SEMIBOLD)
                })
                .when(style.italic, |piece| piece.italic())
                .when(style.underline, |piece| piece.underline())
                .when(style.strikethrough, |piece| piece.line_through())
                .when(style.monospace, |piece| {
                    piece.font_family(crate::fonts::monospace_font())
                })
                .when_some(color, |piece, color| piece.text_color(color))
        };
        if self.animation.is_some() && !piece.trim().is_empty() {
            let element = self.animated_piece(piece, &styled);
            return self.finish_piece(element, link, index);
        }
        let element = match self.effect.as_mut() {
            Some(effect) => {
                let first_character = effect.consumed;
                effect.consumed += piece.chars().count();
                let painted = effect.paint.paint_piece(
                    styled,
                    piece,
                    first_character,
                    effect.total_characters,
                );
                let hover = effect.hover.clone();
                let piece_id = self.element_id("effect-piece");
                let Some(hover) = hover else {
                    return self.finish_piece(
                        div().id(piece_id).flex_none().child(painted),
                        link,
                        index,
                    );
                };
                div()
                    .id(piece_id)
                    .flex_none()
                    .on_hover(move |hovered, _window, cx| track_hover(&hover, *hovered, cx))
                    .child(painted)
            }
            None => match self.fill.as_mut() {
                Some(fill) => styled()
                    .child(fill_text(fill, piece))
                    .id(self.element_id("piece")),
                None => styled()
                    .child(piece.to_owned())
                    .id(self.element_id("piece")),
            },
        };
        self.finish_piece(element, link, index);
    }

    fn paint_fragment(&mut self, text: &str, styled: &impl Fn() -> Div) -> AnyElement {
        if let Some(effect) = self.effect.as_mut() {
            let first_character = effect.consumed;
            effect.consumed += text.chars().count();
            return effect.paint.paint_piece(
                styled,
                text,
                first_character,
                effect.total_characters,
            );
        }
        match self.fill.as_mut() {
            Some(fill) => styled().child(fill_text(fill, text)).into_any_element(),
            None => styled().child(text.to_owned()).into_any_element(),
        }
    }

    fn next_animated_letter(&mut self) -> Option<(AnimationPaint, usize)> {
        let animation = self.animation.as_mut()?;
        let letter_index = animation.next_letter;
        if animation.per_letter {
            animation.next_letter += 1;
        }
        Some((animation.paint, letter_index))
    }

    fn hover_trackers(&self) -> Vec<gpui::Entity<EffectHover>> {
        self.animation
            .iter()
            .map(|animation| animation.hover.clone())
            .chain(self.effect.iter().filter_map(|effect| effect.hover.clone()))
            .collect()
    }

    fn animated_piece(&mut self, piece: &str, styled: &impl Fn() -> Div) -> Stateful<Div> {
        let font_size = self.context.base_font_size();
        let mut letters = Vec::new();
        for letter in split_letters(piece) {
            let painted = self.paint_fragment(letter, styled);
            let Some((paint, letter_index)) = self.next_animated_letter() else {
                letters.push(painted);
                continue;
            };
            letters.push(
                paint
                    .letter(div().flex_none(), letter_index, font_size)
                    .child(painted)
                    .into_any_element(),
            );
        }
        let hovers = self.hover_trackers();
        div()
            .id(self.element_id("anim-piece"))
            .flex_none()
            .flex()
            .flex_row()
            .whitespace_nowrap()
            .on_hover(move |hovered, _window, cx| {
                for hover in &hovers {
                    track_hover(hover, *hovered, cx);
                }
            })
            .children(letters)
    }

    fn finish_piece(&mut self, element: Stateful<Div>, link: Option<&str>, index: Option<usize>) {
        let element = match link {
            Some(href) => {
                let href = href.to_owned();
                element
                    .id(self.element_id("link"))
                    .cursor_pointer()
                    .when(mutualzz_ui::high_contrast(), |piece| piece.underline())
                    .hover(|piece| piece.underline())
                    .on_click(move |_event, window, cx| {
                        crate::components::open_link::open_link(&href, window, cx)
                    })
                    .into_any_element()
            }
            None => element.into_any_element(),
        };
        self.place(element, index);
    }

    fn push_element(&mut self, element: AnyElement) {
        let element = match self.next_animated_letter() {
            Some((paint, letter_index)) => {
                let font_size = self.context.base_font_size();
                let hovers = self.hover_trackers();
                div()
                    .id(self.element_id("anim-element"))
                    .flex_none()
                    .on_hover(move |hovered, _window, cx| {
                        for hover in &hovers {
                            track_hover(hover, *hovered, cx);
                        }
                    })
                    .child(
                        paint
                            .letter(div().flex_none(), letter_index, font_size)
                            .child(element),
                    )
                    .into_any_element()
            }
            None => element,
        };
        let index = self.next_index();
        self.place(element, index);
    }

    fn push_wrapping(&mut self, element: AnyElement) {
        self.push_element(
            div()
                .flex_none()
                .max_w_full()
                .child(element)
                .into_any_element(),
        );
    }

    fn push_pill(&mut self, element: AnyElement) {
        self.push_element(
            div()
                .relative()
                .top(px(PILL_BASELINE_DROP))
                .flex_none()
                .max_w_full()
                .child(element)
                .into_any_element(),
        );
    }

    fn emoji_image(&self, url: String, style: InlineStyle, window: &Window) -> AnyElement {
        let small_scale = if style.small { SMALL_TEXT_EM } else { 1.0 };
        let font_size = self.context.base_font_size() * small_scale;
        let emoji_only = self.context.emoji_only;
        let size = font_size
            * if emoji_only {
                EMOJI_ONLY_SIZE_EM
            } else {
                EMOJI_SIZE_EM
            };
        let drop = if emoji_only {
            None
        } else if self.context.line_clamp == Some(1) {
            Some(centered_emoji_drop(size, font_size, window))
        } else {
            Some(EMOJI_BASELINE_DROP)
        };
        div()
            .flex()
            .flex_none()
            .size(px(size))
            .when_some(drop, |emoji, drop| emoji.relative().top(px(drop)))
            .child(img(url).size_full().object_fit(ObjectFit::Contain))
            .into_any_element()
    }

    fn line_break(&mut self) {
        if !self.line_has_content {
            let index = self.next_index();
            self.place(div().child(ZERO_WIDTH_SPACE).into_any_element(), index);
        }
        let line = self.take_line();
        self.lines.push(line);
        self.line_has_content = false;
    }

    fn measure(&self) -> Option<Rc<RefCell<ClampMeasure>>> {
        self.clamp.map(|clamp| clamp.measure.clone())
    }

    fn into_lines(mut self) -> Vec<FlowLine> {
        if !self.pieces.is_empty() || self.lines.is_empty() {
            let line = self.take_line();
            self.lines.push(line);
        }
        self.lines
    }

    fn push_inlines(
        &mut self,
        inlines: &[MarkdownInline],
        style: InlineStyle,
        link: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for inline in inlines {
            match inline {
                MarkdownInline::Text(text) => self.push_text(text, style, link, cx),
                MarkdownInline::Strong(children) => self.push_inlines(
                    children,
                    InlineStyle {
                        bold: true,
                        ..style
                    },
                    link,
                    window,
                    cx,
                ),
                MarkdownInline::Emphasis(children) => self.push_inlines(
                    children,
                    InlineStyle {
                        italic: true,
                        ..style
                    },
                    link,
                    window,
                    cx,
                ),
                MarkdownInline::Underline(children) => self.push_inlines(
                    children,
                    InlineStyle {
                        underline: true,
                        ..style
                    },
                    link,
                    window,
                    cx,
                ),
                MarkdownInline::Strikethrough(children) => self.push_inlines(
                    children,
                    InlineStyle {
                        strikethrough: true,
                        ..style
                    },
                    link,
                    window,
                    cx,
                ),
                MarkdownInline::Code(text) => self.push_text(
                    text,
                    InlineStyle {
                        monospace: true,
                        ..style
                    },
                    link,
                    cx,
                ),
                MarkdownInline::Link {
                    href,
                    children,
                    escaped,
                } => {
                    if let Some(app_link_target) = parse_app_url(href)
                        .filter(|_target| !escaped && MarkdownInline::plain_text(children) == *href)
                    {
                        let element = app_link(
                            self.element_id("app-link"),
                            &app_link_target,
                            true,
                            self.context.rest,
                            window,
                            cx,
                        );
                        self.push_pill(element);
                        continue;
                    }
                    self.push_inlines(children, style, Some(href), window, cx)
                }
                MarkdownInline::ChannelLink { id } => {
                    let element = channel_link(
                        self.element_id("channel-link"),
                        id,
                        None,
                        false,
                        true,
                        window,
                        cx,
                    );
                    self.push_pill(element);
                }
                MarkdownInline::Timestamp(timestamp) => {
                    for word in
                        timestamp_words(self.element_id("timestamp"), *timestamp, window, cx)
                    {
                        self.push_wrapping(word);
                    }
                }
                MarkdownInline::Emoji { url, name, .. } => {
                    let image = self.emoji_image(url.clone(), style, window);
                    let element = emoji_with_preview(
                        self.element_id("emoji"),
                        image,
                        Some(EmojiPreview::Default {
                            name: name.clone(),
                            url: url.clone(),
                        }),
                        self.context.rest,
                        window,
                        cx,
                    );
                    self.push_element(element);
                }
                MarkdownInline::CustomEmoji { raw } => {
                    let Some(expression_id) = custom_emoji_id(raw) else {
                        self.push_text(raw, style, link, cx);
                        continue;
                    };
                    match expression_store::lookup(expression_id, self.context.rest, cx) {
                        ExpressionLookup::Found(expression) => {
                            let url = self.context.rest.expression_url(&expression);
                            let image = self.emoji_image(url, style, window);
                            let element = emoji_with_preview(
                                self.element_id("custom-emoji"),
                                image,
                                Some(EmojiPreview::Custom(expression)),
                                self.context.rest,
                                window,
                                cx,
                            );
                            self.push_element(element);
                        }
                        ExpressionLookup::Pending => {}
                        ExpressionLookup::Missing => self.push_text(raw, style, link, cx),
                    }
                }
                MarkdownInline::AuthorLabel { color, children } => {
                    let color = color
                        .as_deref()
                        .and_then(mutualzz_ui_core::parse_color)
                        .unwrap_or(cx.theme().typography.colors.primary);
                    self.push_inlines(
                        children,
                        InlineStyle {
                            semibold: true,
                            color: Some(color),
                            ..style
                        },
                        link,
                        window,
                        cx,
                    )
                }
                MarkdownInline::Color { color, children } => {
                    let color = hex(color);
                    self.push_inlines(
                        children,
                        InlineStyle {
                            color: Some(color),
                            ..style
                        },
                        link,
                        window,
                        cx,
                    )
                }
                MarkdownInline::Effect { effect, children } => {
                    let Some(kind) = TextEffectKind::from_name(effect) else {
                        self.push_inlines(children, style, link, window, cx);
                        continue;
                    };
                    let hover =
                        window.use_keyed_state(self.element_id("effect"), cx, |_window, _cx| {
                            EffectHover::default()
                        });
                    let theme = cx.theme();
                    let paint = EffectPaint {
                        kind,
                        effect_color: style.color.unwrap_or(theme.colors.primary),
                        base_text_color: style.color.unwrap_or(theme.typography.colors.primary),
                        reduced_motion: mutualzz_ui::reduced_motion(),
                        hovered_since: hover.read(cx).since,
                    };
                    if paint.needs_frames() {
                        window.request_animation_frame();
                    }
                    let previous = self.effect.replace(ActiveEffect {
                        paint,
                        total_characters: count_characters(children),
                        consumed: 0,
                        hover: Some(hover),
                    });
                    self.push_inlines(children, style, link, window, cx);
                    self.effect = previous;
                }
                MarkdownInline::Animation {
                    animation,
                    children,
                } => {
                    let Some(kind) = TextAnimationKind::from_name(animation) else {
                        self.push_inlines(children, style, link, window, cx);
                        continue;
                    };
                    let hover =
                        window.use_keyed_state(self.element_id("anim"), cx, |_window, _cx| {
                            EffectHover::default()
                        });
                    let paint = AnimationPaint {
                        kind,
                        reduced_motion: mutualzz_ui::reduced_motion(),
                        hovered_since: hover.read(cx).since,
                    };
                    if paint.needs_frames() {
                        window.request_animation_frame();
                    }
                    let previous = self.animation.replace(ActiveAnimation {
                        paint,
                        hover,
                        next_letter: 0,
                        per_letter: count_characters(children) <= MAX_ANIMATED_LETTERS,
                    });
                    self.push_inlines(children, style, link, window, cx);
                    self.animation = previous;
                }
                MarkdownInline::LineBreak => self.line_break(),
                MarkdownInline::Mention { kind, id } => {
                    let element = match kind {
                        MentionKind::User => self
                            .context
                            .users
                            .get(id)
                            .cloned()
                            .or_else(|| {
                                let state = client_state_store::get(cx)?;
                                state.read(cx).find_user(id).cloned()
                            })
                            .map(|user| {
                                let user = &user;
                                let name = self
                                    .context
                                    .member_names
                                    .and_then(|names| names.get(id))
                                    .map(String::as_str)
                                    .unwrap_or(user.display_name());
                                let mention = user_mention(
                                    self.element_id("user-mention"),
                                    user,
                                    name,
                                    self.context
                                        .member_cosmetics
                                        .and_then(|cosmetics| cosmetics.get(id)),
                                    self.context.rest,
                                    window,
                                    cx,
                                );
                                match self.context.on_open_profile.clone() {
                                    Some(opener) => {
                                        let popout_user = user.clone();
                                        crate::components::profile::trigger::profile_trigger(
                                            self.element_id("mention-trigger"),
                                            crate::components::profile::trigger::PopoverPlacement::Right,
                                            mention,
                                            std::rc::Rc::new(move |anchor, placement, window, cx| {
                                                opener(popout_user.clone(), None, anchor, placement, window, cx)
                                            }),
                                        )
                                    }
                                    None => mention,
                                }
                            }),
                        MentionKind::Role => self
                            .context
                            .roles
                            .iter()
                            .find(|role| &role.id == id)
                            .cloned()
                            .or_else(|| {
                                let state = client_state_store::get(cx)?;
                                state.read(cx).find_role(id).cloned()
                            })
                            .map(|role| role_mention(&role, cx)),
                        MentionKind::Everyone | MentionKind::Here => Some(default_mention(id, cx)),
                    };
                    match element {
                        Some(element) if *kind == MentionKind::User => self.push_pill(element),
                        Some(element) => self.push_wrapping(element),
                        None => {
                            let label = if *kind == MentionKind::User {
                                link_resolver_store::request_user(id, self.context.rest, cx);
                                t("chat:unknownUser")
                            } else {
                                t("chat:mentions.unknownRole")
                            };
                            let element = unknown_mention(
                                self.element_id("unknown-mention"),
                                label,
                                window,
                                cx,
                            );
                            self.push_pill(element);
                        }
                    }
                }
                MarkdownInline::Spoiler(children) => {
                    let id = self.element_id("spoiler");
                    let mut inner = Flow::new(self.context, self.clamp);
                    inner.next_id = self.next_id * 1000;
                    inner.effect = self.effect.clone();
                    inner.push_inlines(children, style, link, window, cx);
                    if let (Some(outer), Some(inner_effect)) =
                        (self.effect.as_mut(), inner.effect.as_ref())
                    {
                        outer.consumed = inner_effect.consumed;
                    }
                    let measure = inner.measure();
                    let single_line = self.context.line_clamp == Some(1);
                    let element = spoiler(
                        id,
                        flow_container(inner.into_lines(), measure, single_line),
                        window,
                        cx,
                    );
                    self.push_element(element);
                }
            }
        }
    }
}

fn centered_emoji_drop(size: f32, font_size: f32, window: &Window) -> f32 {
    let text_system = window.text_system();
    let font_id = text_system.resolve_font(&window.text_style().font());
    let ascent = f32::from(text_system.ascent(font_id, px(font_size)));
    let descent = f32::from(text_system.descent(font_id, px(font_size)));
    let text_center_above_baseline = (ascent - descent) / 2.0;
    let emoji_center_above_baseline = size / 2.0 - EMOJI_BASELINE_DROP;
    text_center_above_baseline - emoji_center_above_baseline
}

fn custom_emoji_id(raw: &str) -> Option<&str> {
    let inner = raw.strip_prefix('<')?.strip_suffix('>')?;
    let mut parts = inner.split(':');
    let (_, name, id) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || name.is_empty() || id.is_empty() {
        return None;
    }
    Some(id)
}

fn flow_line(
    line: FlowLine,
    measure: Option<Rc<RefCell<ClampMeasure>>>,
    single_line: bool,
) -> AnyElement {
    let FlowLine { pieces, indices } = line;
    div()
        .flex()
        .flex_row()
        .map(|row| {
            if single_line {
                row.flex_nowrap()
                    .overflow_hidden()
                    .items_center()
                    .pb(px(EMOJI_BASELINE_DROP))
                    .mb(px(-EMOJI_BASELINE_DROP))
            } else {
                row.flex_wrap().items_baseline()
            }
        })
        .min_w_0()
        .selection_block()
        .when_some(measure, |row, measure| {
            row.on_children_prepainted(move |children_bounds, _window, _cx| {
                let mut measure = measure.borrow_mut();
                for (bounds, index) in children_bounds.iter().zip(&indices) {
                    if let Some(index) = index {
                        measure.record(*index, *bounds);
                    }
                }
            })
        })
        .children(pieces)
        .into_any_element()
}

fn flow_container(
    mut lines: Vec<FlowLine>,
    measure: Option<Rc<RefCell<ClampMeasure>>>,
    single_line: bool,
) -> AnyElement {
    if single_line {
        let mut merged = FlowLine {
            pieces: Vec::new(),
            indices: Vec::new(),
        };
        for line in lines {
            merged.pieces.extend(line.pieces);
            merged.indices.extend(line.indices);
        }
        return flow_line(merged, measure, single_line);
    }
    if lines.len() == 1
        && let Some(line) = lines.pop()
    {
        return flow_line(line, measure, single_line);
    }
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .children(
            lines
                .into_iter()
                .map(|line| flow_line(line, measure.clone(), single_line)),
        )
        .into_any_element()
}

fn inline_block(
    inlines: &[MarkdownInline],
    style: InlineStyle,
    context: &MarkdownContext,
    clamp: Option<&ClampRun>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mut flow = Flow::new(context, clamp);
    if let Some(effect) = flow.effect.as_mut() {
        effect.total_characters = count_characters(inlines);
    }
    if let Some(fill) = flow.fill.as_mut() {
        fill.total_characters = count_characters(inlines);
    }
    flow.push_inlines(inlines, style, None, window, cx);
    let measure = flow.measure();
    let single_line = context.line_clamp == Some(1);
    flow_container(flow.into_lines(), measure, single_line)
}

fn heading_level(level: u8) -> Option<TypographyLevel> {
    match level {
        1 => Some(TypographyLevel::H3),
        2 => Some(TypographyLevel::H4),
        3 => Some(TypographyLevel::H5),
        _ => None,
    }
}

fn browser_heading_scale(level: u8) -> (f32, f32) {
    match level {
        4 => (1.0, 1.33),
        5 => (0.83, 1.67),
        _ => (0.67, 2.33),
    }
}

fn render_block(
    block: &MarkdownBlock,
    path: &str,
    context: &MarkdownContext,
    clamp: Option<&ClampRun>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let body_size = context.base_font_size();
    let base_style = InlineStyle::default();
    match block {
        MarkdownBlock::Paragraph(inlines) | MarkdownBlock::Inline(inlines) => div()
            .w_full()
            .when_some(context.level, |paragraph, level| {
                paragraph.typography(level).text_color(context.text_color)
            })
            .when_some(context.font_weight, |paragraph, weight| {
                paragraph.font_weight(weight)
            })
            .child(inline_block(
                inlines, base_style, context, clamp, window, cx,
            ))
            .into_any_element(),
        MarkdownBlock::Heading { level, children } => {
            let content = inline_block(children, base_style, context, clamp, window, cx);
            match heading_level(*level) {
                Some(typography) => div()
                    .w_full()
                    .typography(typography)
                    .text_color(context.text_color)
                    .font_weight(FontWeight::BOLD)
                    .child(content)
                    .into_any_element(),
                None => {
                    let (scale, margin) = browser_heading_scale(*level);
                    let font_size = body_size * scale;
                    div()
                        .w_full()
                        .text_size(px(font_size))
                        .font_weight(FontWeight::BOLD)
                        .my(px(font_size * margin))
                        .child(content)
                        .into_any_element()
                }
            }
        }
        MarkdownBlock::Small(children) => {
            let style = InlineStyle {
                small: true,
                ..base_style
            };
            div()
                .w_full()
                .text_size(px(body_size * SMALL_TEXT_EM))
                .text_color(cx.theme().typography.colors.muted)
                .child(inline_block(children, style, context, clamp, window, cx))
                .into_any_element()
        }
        MarkdownBlock::Blockquote(blocks) => blockquote(
            blocks
                .iter()
                .enumerate()
                .map(|(index, block)| {
                    render_block(
                        block,
                        &format!("{path}-{index}"),
                        context,
                        clamp,
                        window,
                        cx,
                    )
                })
                .collect(),
            body_size,
            cx,
        ),
        MarkdownBlock::List { start, items } => {
            let indent = body_size * LIST_INDENT_EM;
            div()
                .flex()
                .flex_col()
                .w_full()
                .my(px(body_size * LIST_MARGIN_EM))
                .pl(px(indent))
                .children(items.iter().enumerate().map(|(index, item)| {
                    let marker = match start {
                        Some(first) => format!("{}.", first + index as u32),
                        None => "•".to_owned(),
                    };
                    div()
                        .relative()
                        .w_full()
                        .mb(px(body_size * LIST_ITEM_GAP_EM))
                        .when_some(context.level, |item, level| {
                            item.typography(level).text_color(context.text_color)
                        })
                        .when_some(context.font_weight, |item, weight| item.font_weight(weight))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(-indent))
                                .w(px(indent - body_size * LIST_MARKER_GAP_EM))
                                .flex()
                                .justify_end()
                                .child(marker),
                        )
                        .children(
                            item.iter()
                                .enumerate()
                                .map(|(block_index, block)| {
                                    render_block(
                                        block,
                                        &format!("{path}-{index}-{block_index}"),
                                        context,
                                        clamp,
                                        window,
                                        cx,
                                    )
                                })
                                .collect::<Vec<_>>(),
                        )
                }))
                .into_any_element()
        }
        MarkdownBlock::Code { language, code } => code_block(
            &format!("{}-{path}", context.key),
            language.as_deref(),
            code,
            body_size,
            window,
            cx,
        ),
        MarkdownBlock::BlankLine => div().w_full().child(ZERO_WIDTH_SPACE).into_any_element(),
    }
}

pub fn markdown_renderer(
    blocks: &[MarkdownBlock],
    context: MarkdownContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if context
        .block_effect
        .is_some_and(|effect| effect.needs_frames())
    {
        window.request_animation_frame();
    }
    let line_height = context.line_height.unwrap_or(
        context
            .level
            .unwrap_or(TypographyLevel::BodyMd)
            .style()
            .line_height,
    );
    let clamp_state = context.line_clamp.map(|lines| {
        let state = window.use_keyed_state(
            SharedString::from(format!("md-clamp-{}", context.key)),
            cx,
            |_window, _cx| ClampState::default(),
        );
        (lines, state)
    });
    let clamp_run = clamp_state
        .as_ref()
        .map(|(_lines, state)| ClampRun::new(state.read(cx)));
    let children: Vec<AnyElement> = blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            render_block(
                block,
                &index.to_string(),
                &context,
                clamp_run.as_ref(),
                window,
                cx,
            )
        })
        .collect();
    let content = div()
        .flex()
        .flex_col()
        .min_w_0()
        .overflow_hidden()
        .when(context.level.is_none(), |root| {
            root.text_size(px(context.base_font_size()))
        })
        .line_height(relative(line_height))
        .text_color(context.text_color)
        .children(children);
    let Some((lines, state)) = clamp_state else {
        return content.into_any_element();
    };
    let clip_height = px(context.base_font_size() * line_height * lines as f32);
    let measure = state.read(cx).measure.clone();
    div()
        .relative()
        .min_w_0()
        .when(lines > 1, |clamp| clamp.max_h(clip_height))
        .overflow_hidden()
        .on_children_prepainted(move |children_bounds, window, cx| {
            let (Some(content), Some(ellipsis)) = (children_bounds.first(), children_bounds.get(1))
            else {
                return;
            };
            let cut = decide_cut(
                *content,
                &measure.borrow().pieces,
                clip_height,
                ellipsis.size.width,
                lines,
            );
            if state.read(cx).cut != cut {
                state.update(cx, |state, _cx| state.cut = cut);
                window.refresh();
            }
        })
        .child(content)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .invisible()
                .when_some(context.level, |probe, level| probe.typography(level))
                .when_some(context.font_weight, |probe, weight| {
                    probe.font_weight(weight)
                })
                .when(context.level.is_none(), |probe| {
                    probe.text_size(px(context.base_font_size()))
                })
                .whitespace_nowrap()
                .child(ELLIPSIS),
        )
        .into_any_element()
}
