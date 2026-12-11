use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::color::resolve_markdown_text_color;
use super::composer_atoms::composer_atoms;
use super::escapes::{find_markdown_escapes, mask_markdown_escapes};
use super::format_patterns::is_word_character;
use super::highlight::{CodeColor, CodeThemeType, highlight_code};
use super::input_blocks::input_small_texts;
use super::input_code_blocks::{InputCodeLineKind, input_code_line_kinds};
use super::input_spanning_formats::spanning_formats;
use super::tags::{resolve_markdown_text_animation, resolve_markdown_text_effect};

static COLOR_RANGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[color=([^\]]+)\]([\s\S]*?)\[/color\]").expect("valid regex")
});
static EFFECT_RANGE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[effect=([^\]]+)\]([\s\S]*?)\[/effect\]").expect("valid regex")
});
const COLOR_CLOSE: &str = "[/color]";
static ANIM_RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\[anim=([^\]]+)\]([\s\S]*?)\[/anim\]").expect("valid regex"));
const EFFECT_CLOSE: &str = "[/effect]";
const ANIM_CLOSE: &str = "[/anim]";
const SPOILER_TOKEN: &str = "||";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Code,
}

const TOKEN_DEFINITIONS: [(&str, TokenType); 6] = [
    ("**", TokenType::Bold),
    ("*", TokenType::Italic),
    ("__", TokenType::Underline),
    ("~~", TokenType::Strikethrough),
    ("`", TokenType::Code),
    ("_", TokenType::Italic),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputLeaf {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub spoiler: bool,
    pub is_marker: bool,
    pub code_block: bool,
    pub small: bool,
    pub color: Option<String>,
    pub effect: Option<String>,
    pub effect_range: Option<Range<usize>>,
    pub code_color: Option<CodeColor>,
}

impl InputLeaf {
    fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputLeafSpan {
    pub range: Range<usize>,
    pub leaf: InputLeaf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Code,
    Spoiler,
    Marker,
    CodeBlock,
    Small,
    Color(String),
    Effect(String, Range<usize>),
    CodeColor(CodeColor),
}

impl Mark {
    fn apply(&self, leaf: &mut InputLeaf) {
        match self {
            Mark::Bold => leaf.bold = true,
            Mark::Italic => leaf.italic = true,
            Mark::Underline => leaf.underline = true,
            Mark::Strikethrough => leaf.strikethrough = true,
            Mark::Code => leaf.code = true,
            Mark::Spoiler => leaf.spoiler = true,
            Mark::Marker => leaf.is_marker = true,
            Mark::CodeBlock => leaf.code_block = true,
            Mark::Small => leaf.small = true,
            Mark::Color(color) => leaf.color = Some(color.clone()),
            Mark::Effect(effect, range) => {
                leaf.effect = Some(effect.clone());
                leaf.effect_range = Some(range.clone());
            }
            Mark::CodeColor(color) => leaf.code_color = Some(*color),
        }
    }
}

type Marks = Vec<(Range<usize>, Mark)>;

fn token_mark(token: TokenType) -> Mark {
    match token {
        TokenType::Bold => Mark::Bold,
        TokenType::Italic => Mark::Italic,
        TokenType::Underline => Mark::Underline,
        TokenType::Strikethrough => Mark::Strikethrough,
        TokenType::Code => Mark::Code,
    }
}

fn can_use_underscore(text: &str, index: usize, is_closing: bool) -> bool {
    let neighbour = if is_closing {
        text[index + 1..].chars().next()
    } else {
        text[..index].chars().next_back()
    };
    !neighbour.is_some_and(is_word_character)
}

fn markdown_marks(text: &str, offset: usize, marks: &mut Marks) {
    let mut stacks: Vec<(TokenType, usize, &str)> = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let Some((symbol, token)) = TOKEN_DEFINITIONS
            .iter()
            .find(|(symbol, token)| {
                text[index..].starts_with(symbol)
                    && (*symbol != "_" || {
                        let is_closing = stacks
                            .iter()
                            .rfind(|(stacked_token, _start, _symbol)| stacked_token == token)
                            .is_some_and(|(_token, _start, symbol)| *symbol == "_");
                        can_use_underscore(text, index, is_closing)
                    })
            })
            .copied()
        else {
            index += text[index..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        match stacks
            .iter()
            .rposition(|(stacked_token, _start, _symbol)| *stacked_token == token)
        {
            Some(position) => {
                let (_token, start, _symbol) = stacks.remove(position);
                let content_start = start + symbol.len();
                let content_end = index;
                if content_end > content_start {
                    marks.push((offset + start..offset + content_start, Mark::Marker));
                    marks.push((
                        offset + content_start..offset + content_end,
                        token_mark(token),
                    ));
                    marks.push((
                        offset + content_end..offset + content_end + symbol.len(),
                        Mark::Marker,
                    ));
                }
            }
            None => stacks.push((token, index, symbol)),
        }
        index += symbol.len();
    }
}

fn tag_marks(
    text: &str,
    offset: usize,
    pattern: &Regex,
    close: &str,
    resolve: fn(&str) -> Option<String>,
    mark: fn(String, Range<usize>) -> Option<Mark>,
    marks: &mut Marks,
) {
    for captures in pattern.captures_iter(text) {
        let (Some(whole), Some(value), Some(content)) =
            (captures.get(0), captures.get(1), captures.get(2))
        else {
            continue;
        };
        let Some(resolved) = resolve(value.as_str()) else {
            continue;
        };
        let start = whole.start();
        let content_start = content.start();
        let content_end = content.end();
        let end = content_end + close.len();
        marks.push((offset + start..offset + content_start, Mark::Marker));
        let content_range = offset + content_start..offset + content_end;
        if content_end > content_start
            && let Some(content_mark) = mark(resolved, content_range.clone())
        {
            marks.push((content_range, content_mark));
        }
        marks.push((offset + content_end..offset + end, Mark::Marker));
    }
}

fn spoiler_marks(segments: &[Range<usize>], text: &str, marks: &mut Marks) {
    let tokens: Vec<usize> = segments
        .iter()
        .flat_map(|segment| {
            text[segment.clone()]
                .match_indices(SPOILER_TOKEN)
                .map(move |(index, _token)| segment.start + index)
        })
        .collect();
    let mut cursor = 0;
    let mut tokens_iter = tokens.into_iter().peekable();
    while let Some(open) = tokens_iter.next() {
        if open < cursor {
            continue;
        }
        let content_start = open + SPOILER_TOKEN.len();
        let Some(close) = tokens_iter.find(|token| *token >= content_start) else {
            break;
        };
        marks.push((open..content_start, Mark::Marker));
        if close > content_start {
            for segment in segments {
                let start = segment.start.max(content_start);
                let end = segment.end.min(close);
                if end > start {
                    marks.push((start..end, Mark::Spoiler));
                }
            }
        }
        marks.push((close..close + SPOILER_TOKEN.len(), Mark::Marker));
        cursor = close + SPOILER_TOKEN.len();
    }
}

fn line_segments(line: Range<usize>, atoms: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut segments = Vec::new();
    let mut cursor = line.start;
    for atom in atoms
        .iter()
        .filter(|atom| atom.start >= line.start && atom.end <= line.end)
    {
        if atom.start > cursor {
            segments.push(cursor..atom.start);
        }
        cursor = cursor.max(atom.end);
    }
    if cursor < line.end || segments.is_empty() {
        segments.push(cursor..line.end);
    }
    segments
}

fn code_block_marks(
    text: &str,
    lines: &[Range<usize>],
    line_atoms: &[bool],
    theme_type: CodeThemeType,
    marks: &mut Marks,
) {
    let kinds = input_code_line_kinds(text);
    let mut line_index = 0;
    while line_index < lines.len() {
        if kinds.get(line_index).copied().flatten() != Some(InputCodeLineKind::FenceOpen) {
            line_index += 1;
            continue;
        }
        let open_line = line_index;
        let language = text[lines[open_line].clone()]
            .trim()
            .trim_start_matches("```")
            .trim()
            .to_owned();
        marks.push((lines[open_line].clone(), Mark::Marker));
        marks.push((lines[open_line].clone(), Mark::CodeBlock));
        let mut code_lines = Vec::new();
        line_index += 1;
        while line_index < lines.len() {
            match kinds.get(line_index).copied().flatten() {
                Some(InputCodeLineKind::Code) => {
                    code_lines.push(line_index);
                    marks.push((lines[line_index].clone(), Mark::CodeBlock));
                    line_index += 1;
                }
                Some(InputCodeLineKind::FenceClose) => {
                    marks.push((lines[line_index].clone(), Mark::Marker));
                    marks.push((lines[line_index].clone(), Mark::CodeBlock));
                    line_index += 1;
                    break;
                }
                _ => break,
            }
        }
        if code_lines.is_empty() || language.is_empty() {
            continue;
        }
        let code_text = code_lines
            .iter()
            .map(|index| &text[lines[*index].clone()])
            .collect::<Vec<_>>()
            .join("\n");
        let Some(tokens) = highlight_code(&code_text, Some(&language), theme_type) else {
            continue;
        };
        for (token_line, line) in code_lines.iter().enumerate() {
            if line_atoms[*line] {
                continue;
            }
            let mut offset = lines[*line].start;
            for token in tokens.get(token_line).into_iter().flatten() {
                let end = offset + token.content.len();
                marks.push((offset..end, Mark::CodeColor(token.color)));
                offset = end;
            }
        }
    }
}

pub fn input_leaves(text: &str, theme_type: CodeThemeType) -> Vec<InputLeafSpan> {
    let masked = mask_markdown_escapes(text);
    let atoms: Vec<Range<usize>> = composer_atoms(text)
        .into_iter()
        .map(|atom| atom.range)
        .collect();
    let mut lines = Vec::new();
    let mut line_start = 0;
    for line in text.split('\n') {
        lines.push(line_start..line_start + line.len());
        line_start += line.len() + 1;
    }
    let line_atoms: Vec<bool> = lines
        .iter()
        .map(|line| {
            atoms
                .iter()
                .any(|atom| atom.start >= line.start && atom.end <= line.end)
        })
        .collect();
    let kinds = input_code_line_kinds(text);
    let mut marks: Marks = Vec::new();
    code_block_marks(text, &lines, &line_atoms, theme_type, &mut marks);
    let mut all_segments = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let segments = line_segments(line.clone(), &atoms);
        if kinds.get(line_index).copied().flatten().is_none() {
            for segment in &segments {
                let segment_text = &masked[segment.clone()];
                markdown_marks(segment_text, segment.start, &mut marks);
                tag_marks(
                    segment_text,
                    segment.start,
                    &COLOR_RANGE_RE,
                    COLOR_CLOSE,
                    resolve_markdown_text_color,
                    |color, _range| Some(Mark::Color(color)),
                    &mut marks,
                );
                tag_marks(
                    segment_text,
                    segment.start,
                    &EFFECT_RANGE_RE,
                    EFFECT_CLOSE,
                    resolve_markdown_text_effect,
                    |effect, range| Some(Mark::Effect(effect, range)),
                    &mut marks,
                );
                tag_marks(
                    segment_text,
                    segment.start,
                    &ANIM_RANGE_RE,
                    ANIM_CLOSE,
                    resolve_markdown_text_animation,
                    |_animation, _range| None,
                    &mut marks,
                );
            }
        }
        spoiler_marks(&segments, &masked, &mut marks);
        all_segments.extend(segments);
    }
    for escape in find_markdown_escapes(text) {
        let line_index = lines
            .iter()
            .position(|line| line.start <= escape && escape < line.end);
        let in_code_block =
            line_index.is_some_and(|index| kinds.get(index).copied().flatten().is_some());
        let in_atom = atoms.iter().any(|atom| atom.contains(&escape));
        if !in_code_block && !in_atom {
            marks.push((escape..escape + 1, Mark::Marker));
        }
    }
    for format in spanning_formats(&masked, &atoms, &all_segments) {
        marks.push((format.open, Mark::Marker));
        marks.push((format.content, token_mark(format.token)));
        marks.push((format.close, Mark::Marker));
    }
    for (range, marker) in input_small_texts(text) {
        marks.push((range, Mark::Small));
        marks.push((marker, Mark::Marker));
    }
    merge_marks(text.len(), &marks)
}

fn merge_marks(total: usize, marks: &Marks) -> Vec<InputLeafSpan> {
    let mut boundaries: Vec<usize> = marks
        .iter()
        .flat_map(|(range, _mark)| [range.start.min(total), range.end.min(total)])
        .collect();
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .filter_map(|pair| {
            let range = pair[0]..pair[1];
            let mut leaf = InputLeaf::default();
            for (mark_range, mark) in marks {
                if mark_range.start <= range.start && range.end <= mark_range.end {
                    mark.apply(&mut leaf);
                }
            }
            (!leaf.is_plain()).then_some(InputLeafSpan { range, leaf })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf_at(spans: &[InputLeafSpan], offset: usize) -> InputLeaf {
        spans
            .iter()
            .find(|span| span.range.contains(&offset))
            .map(|span| span.leaf.clone())
            .unwrap_or_default()
    }

    #[test]
    fn bold_markers_and_content_are_split() {
        let spans = input_leaves("a **bold** b", CodeThemeType::Dark);
        assert!(leaf_at(&spans, 2).is_marker);
        assert!(leaf_at(&spans, 5).bold);
        assert!(!leaf_at(&spans, 5).is_marker);
        assert!(leaf_at(&spans, 8).is_marker);
        assert!(leaf_at(&spans, 0).is_plain());
    }

    #[test]
    fn formats_span_lines_and_atoms() {
        let spans = input_leaves("**a\nb** **<@1> c**", CodeThemeType::Dark);
        assert!(leaf_at(&spans, 0).is_marker);
        assert!(leaf_at(&spans, 2).bold && leaf_at(&spans, 4).bold);
        assert!(leaf_at(&spans, 5).is_marker);
        assert!(leaf_at(&spans, 8).is_marker);
        assert!(leaf_at(&spans, 15).bold);
        assert!(input_leaves("**a\n\nb**", CodeThemeType::Dark).is_empty());
        assert!(input_leaves("snake_case_name", CodeThemeType::Dark).is_empty());
    }

    #[test]
    fn small_text_marks_the_line_and_its_marker() {
        let spans = input_leaves("-# tiny\n> -# quoted", CodeThemeType::Dark);
        assert!(leaf_at(&spans, 0).is_marker && leaf_at(&spans, 0).small);
        assert!(leaf_at(&spans, 4).small && !leaf_at(&spans, 4).is_marker);
        assert!(leaf_at(&spans, 11).is_marker);
        assert!(leaf_at(&spans, 14).small);
        assert!(input_leaves("-#no", CodeThemeType::Dark).is_empty());
    }

    #[test]
    fn empty_pairs_and_unclosed_tokens_are_left_plain() {
        assert!(input_leaves("****", CodeThemeType::Dark).is_empty());
        assert!(input_leaves("**open", CodeThemeType::Dark).is_empty());
    }

    #[test]
    fn nested_marks_combine_like_slate_leaves() {
        let spans = input_leaves("**_both_**", CodeThemeType::Dark);
        let inner = leaf_at(&spans, 3);
        assert!(inner.bold && inner.italic);
    }

    #[test]
    fn color_and_effect_tags_mark_their_tags() {
        let spans = input_leaves("[color=red]hi[/color]", CodeThemeType::Dark);
        assert!(leaf_at(&spans, 0).is_marker);
        assert!(leaf_at(&spans, 11).color.is_some());
        assert!(leaf_at(&spans, 14).is_marker);
        let effect = input_leaves("[effect=glow]x[/effect]", CodeThemeType::Dark);
        assert_eq!(leaf_at(&effect, 13).effect.as_deref(), Some("glow"));
        assert!(input_leaves("[color=notacolor]x[/color]", CodeThemeType::Dark).is_empty());
        let animated = input_leaves("[anim=wave]x[/anim]", CodeThemeType::Dark);
        assert!(leaf_at(&animated, 0).is_marker);
        assert!(leaf_at(&animated, 11).is_plain());
        assert!(leaf_at(&animated, 12).is_marker);
    }

    #[test]
    fn spoilers_span_across_atoms_on_one_line() {
        let text = "||a <@123> b||";
        let spans = input_leaves(text, CodeThemeType::Dark);
        assert!(leaf_at(&spans, 0).is_marker);
        assert!(leaf_at(&spans, 2).spoiler);
        assert!(leaf_at(&spans, text.len() - 3).spoiler);
        assert!(leaf_at(&spans, 4).is_plain());
        assert!(leaf_at(&spans, text.len() - 1).is_marker);
    }

    #[test]
    fn code_block_lines_skip_inline_markdown() {
        let text = "```\n**not bold**\n```";
        let spans = input_leaves(text, CodeThemeType::Dark);
        assert!(leaf_at(&spans, 0).is_marker && leaf_at(&spans, 0).code_block);
        let code = leaf_at(&spans, 6);
        assert!(code.code_block && !code.bold && !code.is_marker);
        assert!(leaf_at(&spans, text.len() - 1).is_marker);
    }

    #[test]
    fn highlighted_code_gets_token_colors() {
        let spans = input_leaves("```rust\nlet x = 1;\n```", CodeThemeType::Dark);
        assert!(leaf_at(&spans, 8).code_color.is_some());
    }
}
