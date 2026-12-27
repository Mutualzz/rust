mod code_themes;
mod color;
mod composer_atoms;
mod emoji_data;
mod emoticons;
mod escapes;
pub mod format;
mod format_nodes;
mod format_patterns;
pub mod highlight;
mod input_blocks;
mod input_code_blocks;
mod input_decorations;
mod input_spanning_formats;
mod nodes;
mod plugins;
mod small_text;
pub mod tag_suggestions;
mod tags;
mod timestamp;

use markdown_it::parser::core::CoreRule;
use markdown_it::parser::inline::builtin::InlineParserRule;
use markdown_it::parser::inline::{Text, TextSpecial};
use markdown_it::plugins::cmark::block::blockquote::Blockquote;
use markdown_it::plugins::cmark::block::code::CodeBlock;
use markdown_it::plugins::cmark::block::fence::CodeFence;
use markdown_it::plugins::cmark::block::heading::ATXHeading;
use markdown_it::plugins::cmark::block::lheading::SetextHeader;
use markdown_it::plugins::cmark::block::list::{BulletList, ListItem, OrderedList};
use markdown_it::plugins::cmark::block::paragraph::Paragraph;
use markdown_it::plugins::cmark::inline::autolink::Autolink;
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::plugins::cmark::inline::link::Link;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};
use markdown_it::plugins::cmark::{block, inline};
use markdown_it::plugins::extra::smartquotes::SmartQuotesRule;
use markdown_it::plugins::extra::typographer::TypographerRule;
use markdown_it::{MarkdownIt, Node};

pub use color::{MARKDOWN_COLOR_PRESETS, resolve_markdown_text_color};
pub use composer_atoms::{
    ComposerAtom, ComposerAtomKind, composer_atoms, is_followed_by_space, is_inside_inline_code,
};
pub use emoji_data::{
    DefaultEmoji, OrderedEmoji, default_emojis_in_order, emoji_for_emoticon, emoji_for_shortcode,
    emoji_for_unicode,
};
pub use emoticons::{EmoticonConversion, emoticon_conversion};
pub use escapes::{
    MarkdownTextScan, find_markdown_escapes, is_escaped_at, mask_markdown_escapes,
    scan_markdown_text,
};
use format_nodes::{
    process_emphasis, process_nested, process_strikethrough, process_underline,
    protect_from_typographer,
};
pub use format_patterns::{
    BOLD_PATTERN, ITALIC_PATTERN, ITALIC_UNDERSCORE_PATTERN, STRIKETHROUGH_PATTERN,
    UNDERLINE_PATTERN,
};
pub use input_blocks::{
    InputBlock, InputBlockKind, input_block_markers, input_block_prefixes, input_blocks,
    input_small_texts, is_input_block_prefix,
};
pub use input_code_blocks::{InputCodeLineKind, input_code_line_kinds, is_line_inside_code_block};
pub use input_decorations::{InputLeaf, InputLeafSpan, input_leaves};
use nodes::{
    BareLink, ChannelLinkNode, CustomEmojiNode, EmojiNode, FormatKind, FormatNode, MentionNode,
    PlainText, SpoilerNode, TagClose, TagOpen, TimestampNode,
};
pub use plugins::{CHANNEL_LINK_RE, TWEMOJI_URL, URL_RE, strip_markdown_suffix};
use small_text::SmallText;
pub use tags::{
    ANIM_TAG, COLOR_TAG, EFFECT_TAG, TEXT_ANIMATIONS, TEXT_EFFECTS, TagDefinition,
    resolve_markdown_text_animation, resolve_markdown_text_effect,
};
pub use timestamp::{ParsedTimestamp, TIMESTAMP_RE, TimestampStyle, parse_timestamp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MentionKind {
    User,
    Role,
    Everyone,
    Here,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownInline {
    Text(String),
    Strong(Vec<MarkdownInline>),
    Emphasis(Vec<MarkdownInline>),
    Underline(Vec<MarkdownInline>),
    Strikethrough(Vec<MarkdownInline>),
    Code(String),
    Link {
        href: String,
        children: Vec<MarkdownInline>,
        escaped: bool,
    },
    Mention {
        kind: MentionKind,
        id: String,
    },
    ChannelLink {
        id: String,
    },
    Timestamp(ParsedTimestamp),
    Emoji {
        unicode: String,
        name: String,
        url: String,
    },
    CustomEmoji {
        raw: String,
    },
    Spoiler(Vec<MarkdownInline>),
    Color {
        color: String,
        children: Vec<MarkdownInline>,
    },
    Effect {
        effect: String,
        children: Vec<MarkdownInline>,
    },
    Animation {
        animation: String,
        children: Vec<MarkdownInline>,
    },
    AuthorLabel {
        color: Option<String>,
        children: Vec<MarkdownInline>,
    },
    LineBreak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    Paragraph(Vec<MarkdownInline>),
    Inline(Vec<MarkdownInline>),
    Heading {
        level: u8,
        children: Vec<MarkdownInline>,
    },
    Small(Vec<MarkdownInline>),
    Blockquote(Vec<MarkdownBlock>),
    List {
        start: Option<u32>,
        items: Vec<Vec<MarkdownBlock>>,
    },
    Code {
        language: Option<String>,
        code: String,
    },
    BlankLine,
}

impl MarkdownInline {
    pub fn children(&self) -> &[MarkdownInline] {
        match self {
            Self::Strong(children)
            | Self::Emphasis(children)
            | Self::Underline(children)
            | Self::Strikethrough(children)
            | Self::Link { children, .. }
            | Self::Spoiler(children)
            | Self::Color { children, .. }
            | Self::Effect { children, .. }
            | Self::Animation { children, .. }
            | Self::AuthorLabel { children, .. } => children,
            Self::Text(_)
            | Self::Code(_)
            | Self::Mention { .. }
            | Self::ChannelLink { .. }
            | Self::Timestamp(_)
            | Self::Emoji { .. }
            | Self::CustomEmoji { .. }
            | Self::LineBreak => &[],
        }
    }

    pub fn plain_text(inlines: &[MarkdownInline]) -> String {
        inlines
            .iter()
            .map(|inline| match inline {
                Self::Text(text) => text.clone(),
                inline => Self::plain_text(inline.children()),
            })
            .collect()
    }

    fn visit(inlines: &[MarkdownInline], visitor: &mut impl FnMut(&MarkdownInline)) {
        for inline in inlines {
            visitor(inline);
            Self::visit(inline.children(), visitor);
        }
    }
}

impl MarkdownBlock {
    pub fn visit_inlines(blocks: &[MarkdownBlock], visitor: &mut impl FnMut(&MarkdownInline)) {
        for block in blocks {
            match block {
                Self::Paragraph(inlines)
                | Self::Inline(inlines)
                | Self::Small(inlines)
                | Self::Heading {
                    children: inlines, ..
                } => MarkdownInline::visit(inlines, visitor),
                Self::Blockquote(blocks) => Self::visit_inlines(blocks, visitor),
                Self::List { items, .. } => {
                    for item in items {
                        Self::visit_inlines(item, visitor);
                    }
                }
                Self::Code { .. } | Self::BlankLine => {}
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MarkdownRole {
    #[default]
    Chat,
    Channel,
    Profile,
    Preview,
    Label,
}

impl MarkdownRole {
    pub fn is_inline(self) -> bool {
        !matches!(self, Self::Chat | Self::Profile)
    }

    fn has_mentions(self) -> bool {
        matches!(self, Self::Chat | Self::Channel | Self::Preview)
    }

    const fn id(self) -> u8 {
        match self {
            Self::Chat => 0,
            Self::Channel => 1,
            Self::Profile => 2,
            Self::Preview => 3,
            Self::Label => 4,
        }
    }

    const fn from_id(id: u8) -> Self {
        match id {
            1 => Self::Channel,
            2 => Self::Profile,
            3 => Self::Preview,
            4 => Self::Label,
            _ => Self::Chat,
        }
    }
}

const CHAT_ROLE: u8 = MarkdownRole::Chat.id();
const CHANNEL_ROLE: u8 = MarkdownRole::Channel.id();
const PROFILE_ROLE: u8 = MarkdownRole::Profile.id();
const PREVIEW_ROLE: u8 = MarkdownRole::Preview.id();
const LABEL_ROLE: u8 = MarkdownRole::Label.id();

struct MutualzzPluginsRule<const ROLE: u8>;

impl<const ROLE: u8> CoreRule for MutualzzPluginsRule<ROLE> {
    fn run(root: &mut Node, _: &MarkdownIt) {
        apply_plugins(root, MarkdownRole::from_id(ROLE));
        protect_from_typographer(&mut root.children, false);
    }
}

fn apply_plugins(node: &mut Node, role: MarkdownRole) {
    if node.is::<CodeInline>() {
        return;
    }
    let children_are_inline = !node.is::<Link>() && !node.is::<Autolink>();
    for child in &mut node.children {
        apply_plugins(child, role);
    }
    let is_label = role == MarkdownRole::Label;
    let children = &mut node.children;
    plugins::process_emoji(children);
    plugins::process_custom_emoji(children);
    if !is_label {
        plugins::process_links(children);
    }
    process_nested(children, process_underline);
    process_nested(children, process_emphasis);
    process_nested(children, process_strikethrough);
    if !is_label {
        process_nested(children, plugins::process_timestamps);
    }
    if role.has_mentions() {
        process_nested(children, plugins::process_channel_links);
        process_nested(children, plugins::process_mentions);
    }
    process_nested(children, |children| {
        tags::process_tags(children, &tags::COLOR_TAG)
    });
    process_nested(children, |children| {
        tags::process_tags(children, &tags::EFFECT_TAG)
    });
    process_nested(children, |children| {
        tags::process_tags(children, &tags::ANIM_TAG)
    });
    if children_are_inline && !is_label {
        plugins::process_spoilers(children);
    }
}

fn build_parser<const ROLE: u8>() -> MarkdownIt {
    let role = MarkdownRole::from_id(ROLE);
    let is_label = role == MarkdownRole::Label;
    let mut parser = MarkdownIt::new();
    if !is_label {
        inline::newline::add(&mut parser);
        inline::backticks::add(&mut parser);
        inline::link::add(&mut parser);
        inline::autolink::add(&mut parser);
    }
    inline::entity::add(&mut parser);
    inline::escape::add(&mut parser);
    if !role.is_inline() {
        block::code::add(&mut parser);
        block::fence::add(&mut parser);
        block::blockquote::add(&mut parser);
        block::list::add(&mut parser);
        block::reference::add(&mut parser);
        block::heading::add(&mut parser);
        block::lheading::add(&mut parser);
    }
    block::paragraph::add(&mut parser);
    if !role.is_inline() {
        small_text::add(&mut parser);
    }
    parser
        .add_rule::<MutualzzPluginsRule<ROLE>>()
        .after::<InlineParserRule>();
    parser
        .add_rule::<TypographerRule>()
        .after::<MutualzzPluginsRule<ROLE>>();
    parser
        .add_rule::<SmartQuotesRule<'‘', '’', '“', '”'>>()
        .after::<TypographerRule>();
    parser
}

thread_local! {
    static CHAT_PARSER: MarkdownIt = build_parser::<CHAT_ROLE>();
    static CHANNEL_PARSER: MarkdownIt = build_parser::<CHANNEL_ROLE>();
    static PROFILE_PARSER: MarkdownIt = build_parser::<PROFILE_ROLE>();
    static PREVIEW_PARSER: MarkdownIt = build_parser::<PREVIEW_ROLE>();
    static LABEL_PARSER: MarkdownIt = build_parser::<LABEL_ROLE>();
}

fn parse_with_role(source: &str, role: MarkdownRole) -> Node {
    let parse = |parser: &MarkdownIt| parser.parse(source);
    match role {
        MarkdownRole::Chat => CHAT_PARSER.with(parse),
        MarkdownRole::Channel => CHANNEL_PARSER.with(parse),
        MarkdownRole::Profile => PROFILE_PARSER.with(parse),
        MarkdownRole::Preview => PREVIEW_PARSER.with(parse),
        MarkdownRole::Label => LABEL_PARSER.with(parse),
    }
}

static LINE_BREAK_RE: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"\s*\n\s*").expect("valid regex"));

fn mentions_as_text(inlines: &mut [MarkdownInline]) {
    for inline in inlines.iter_mut() {
        match inline {
            MarkdownInline::Mention {
                kind: MentionKind::Everyone,
                ..
            } => *inline = MarkdownInline::Text("@everyone".to_owned()),
            MarkdownInline::Mention {
                kind: MentionKind::Here,
                ..
            } => *inline = MarkdownInline::Text("@here".to_owned()),
            MarkdownInline::Strong(children)
            | MarkdownInline::Emphasis(children)
            | MarkdownInline::Underline(children)
            | MarkdownInline::Strikethrough(children)
            | MarkdownInline::Link { children, .. }
            | MarkdownInline::Spoiler(children)
            | MarkdownInline::Color { children, .. }
            | MarkdownInline::Effect { children, .. }
            | MarkdownInline::Animation { children, .. }
            | MarkdownInline::AuthorLabel { children, .. } => mentions_as_text(children),
            _ => {}
        }
    }
}

pub fn parse_markdown(source: &str) -> Vec<MarkdownBlock> {
    parse_markdown_with_role(source, MarkdownRole::Chat)
}

pub fn parse_markdown_with_role(source: &str, role: MarkdownRole) -> Vec<MarkdownBlock> {
    if !role.is_inline() {
        return parse_block_markdown(source, role);
    }
    let joined = LINE_BREAK_RE.replace_all(source.trim(), " ");
    let root = parse_with_role(&joined, role);
    let mut blocks: Vec<MarkdownBlock> = root.children.iter().filter_map(convert_block).collect();
    if role == MarkdownRole::Channel {
        for block in &mut blocks {
            if let MarkdownBlock::Paragraph(inlines) | MarkdownBlock::Inline(inlines) = block {
                mentions_as_text(inlines);
            }
        }
    }
    blocks
}

fn custom_emoji_name(raw: &str) -> Option<&str> {
    let inner = raw.strip_prefix('<')?.strip_suffix('>')?;
    let inner = inner.strip_prefix('a').unwrap_or(inner);
    let (name, id) = inner.strip_prefix(':')?.split_once(':')?;
    (!name.is_empty() && !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some(name)
}

fn collect_plain_text(inlines: &[MarkdownInline], output: &mut String) {
    for inline in inlines {
        match inline {
            MarkdownInline::Text(text) | MarkdownInline::Code(text) => output.push_str(text),
            MarkdownInline::Emoji { unicode, .. } => output.push_str(unicode),
            MarkdownInline::CustomEmoji { raw } => match custom_emoji_name(raw) {
                Some(name) => {
                    output.push(':');
                    output.push_str(name);
                    output.push(':');
                }
                None => output.push_str(raw),
            },
            MarkdownInline::LineBreak => output.push(' '),
            inline => collect_plain_text(inline.children(), output),
        }
    }
}

pub fn markdown_plain_text(source: &str, role: MarkdownRole) -> String {
    let mut output = String::new();
    for block in parse_markdown_with_role(source, role) {
        if let MarkdownBlock::Paragraph(inlines) | MarkdownBlock::Inline(inlines) = block {
            if !output.is_empty() {
                output.push(' ');
            }
            collect_plain_text(&inlines, &mut output);
        }
    }
    output.trim().to_owned()
}

fn parse_block_markdown(source: &str, role: MarkdownRole) -> Vec<MarkdownBlock> {
    let root = parse_with_role(source, role);
    let line_starts = line_starts(source);
    let source_lines: Vec<&str> = source.split('\n').collect();
    let mut blocks = Vec::new();
    let mut previous_block_end: Option<usize> = None;
    for child in &root.children {
        if let Some(srcmap) = child.srcmap {
            let (start_byte, end_byte) = srcmap.get_byte_offsets();
            let block_start = line_of(&line_starts, start_byte);
            let block_end = line_of(&line_starts, end_byte.max(start_byte)) + 1;
            if let Some(previous_end) = previous_block_end {
                for _ in previous_end..block_start {
                    blocks.push(MarkdownBlock::BlankLine);
                }
            }
            let mut content_end = block_end;
            while content_end > block_start
                && source_lines
                    .get(content_end - 1)
                    .is_some_and(|line| line.trim().is_empty())
            {
                content_end -= 1;
            }
            previous_block_end = Some(content_end);
        }
        blocks.extend(convert_block(child));
    }
    blocks
}

fn line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(source.match_indices('\n').map(|(index, _)| index + 1))
        .collect()
}

fn line_of(line_starts: &[usize], byte: usize) -> usize {
    line_starts
        .partition_point(|start| *start <= byte)
        .saturating_sub(1)
}

fn is_inline(node: &Node) -> bool {
    !(node.is::<Paragraph>()
        || node.is::<ATXHeading>()
        || node.is::<SetextHeader>()
        || node.is::<SmallText>()
        || node.is::<Blockquote>()
        || node.is::<BulletList>()
        || node.is::<OrderedList>()
        || node.is::<ListItem>()
        || node.is::<CodeFence>()
        || node.is::<CodeBlock>())
}

fn convert_blocks(children: &[Node]) -> Vec<MarkdownBlock> {
    let mut blocks = Vec::new();
    let mut inline_run: Vec<&Node> = Vec::new();
    for child in children {
        if is_inline(child) {
            inline_run.push(child);
            continue;
        }
        if !inline_run.is_empty() {
            blocks.push(MarkdownBlock::Inline(convert_inlines(&inline_run)));
            inline_run.clear();
        }
        blocks.extend(convert_block(child));
    }
    if !inline_run.is_empty() {
        blocks.push(MarkdownBlock::Inline(convert_inlines(&inline_run)));
    }
    blocks
}

fn children_inlines(node: &Node) -> Vec<MarkdownInline> {
    convert_inlines(&node.children.iter().collect::<Vec<_>>())
}

fn convert_block(node: &Node) -> Option<MarkdownBlock> {
    if node.is::<Paragraph>() {
        return Some(MarkdownBlock::Paragraph(children_inlines(node)));
    }
    if let Some(heading) = node.cast::<ATXHeading>() {
        return Some(MarkdownBlock::Heading {
            level: heading.level,
            children: children_inlines(node),
        });
    }
    if let Some(heading) = node.cast::<SetextHeader>() {
        return Some(MarkdownBlock::Heading {
            level: heading.level,
            children: children_inlines(node),
        });
    }
    if node.is::<SmallText>() {
        return Some(MarkdownBlock::Small(children_inlines(node)));
    }
    if node.is::<Blockquote>() {
        return Some(MarkdownBlock::Blockquote(convert_blocks(&node.children)));
    }
    if node.is::<BulletList>() || node.is::<OrderedList>() {
        let start = node.cast::<OrderedList>().map(|list| list.start);
        let items = node
            .children
            .iter()
            .map(|item| convert_blocks(&item.children))
            .collect();
        return Some(MarkdownBlock::List { start, items });
    }
    if let Some(fence) = node.cast::<CodeFence>() {
        let language = fence
            .info
            .split_whitespace()
            .next()
            .filter(|language| !language.is_empty())
            .map(str::to_owned);
        return Some(MarkdownBlock::Code {
            language,
            code: fence
                .content
                .strip_suffix('\n')
                .unwrap_or(&fence.content)
                .to_owned(),
        });
    }
    if let Some(code) = node.cast::<CodeBlock>() {
        return Some(MarkdownBlock::Code {
            language: None,
            code: code
                .content
                .strip_suffix('\n')
                .unwrap_or(&code.content)
                .to_owned(),
        });
    }
    None
}

struct TagFrame {
    name: &'static str,
    value: String,
    children: Vec<MarkdownInline>,
}

fn close_frame(frame: TagFrame) -> MarkdownInline {
    match frame.name {
        "color" => MarkdownInline::Color {
            color: frame.value,
            children: frame.children,
        },
        "anim" => MarkdownInline::Animation {
            animation: frame.value,
            children: frame.children,
        },
        _ => MarkdownInline::Effect {
            effect: frame.value,
            children: frame.children,
        },
    }
}

fn convert_inlines(nodes: &[&Node]) -> Vec<MarkdownInline> {
    let mut root: Vec<MarkdownInline> = Vec::new();
    let mut stack: Vec<TagFrame> = Vec::new();
    for node in nodes {
        if let Some(open) = node.cast::<TagOpen>() {
            stack.push(TagFrame {
                name: open.name,
                value: open.value.clone(),
                children: Vec::new(),
            });
            continue;
        }
        if let Some(close) = node.cast::<TagClose>() {
            if let Some(position) = stack.iter().rposition(|frame| frame.name == close.name) {
                while stack.len() > position {
                    let frame = stack.pop().expect("frame exists");
                    let element = close_frame(frame);
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(element),
                        None => root.push(element),
                    }
                }
            }
            continue;
        }
        let Some(element) = convert_inline(node) else {
            continue;
        };
        match stack.last_mut() {
            Some(frame) => frame.children.push(element),
            None => root.push(element),
        }
    }
    while let Some(frame) = stack.pop() {
        let element = close_frame(frame);
        match stack.last_mut() {
            Some(parent) => parent.children.push(element),
            None => root.push(element),
        }
    }
    root
}

fn convert_inline(node: &Node) -> Option<MarkdownInline> {
    if let Some(text) = node.cast::<Text>() {
        return Some(MarkdownInline::Text(text.content.clone()));
    }
    if let Some(text) = node.cast::<TextSpecial>() {
        return Some(MarkdownInline::Text(text.content.clone()));
    }
    if node.is::<Softbreak>() || node.is::<Hardbreak>() {
        return Some(MarkdownInline::LineBreak);
    }
    if node.is::<CodeInline>() {
        return Some(MarkdownInline::Code(node.collect_text()));
    }
    if let Some(link) = node.cast::<Link>() {
        return Some(MarkdownInline::Link {
            href: link.url.clone(),
            children: children_inlines(node),
            escaped: false,
        });
    }
    if let Some(link) = node.cast::<Autolink>() {
        return Some(MarkdownInline::Link {
            href: link.url.clone(),
            children: children_inlines(node),
            escaped: false,
        });
    }
    if let Some(text) = node.cast::<PlainText>() {
        return Some(MarkdownInline::Text(text.content.clone()));
    }
    if let Some(format) = node.cast::<FormatNode>() {
        let children = children_inlines(node);
        return Some(match format.kind {
            FormatKind::Strong => MarkdownInline::Strong(children),
            FormatKind::Emphasis => MarkdownInline::Emphasis(children),
            FormatKind::Underline => MarkdownInline::Underline(children),
            FormatKind::Strikethrough => MarkdownInline::Strikethrough(children),
        });
    }
    if let Some(link) = node.cast::<ChannelLinkNode>() {
        return Some(MarkdownInline::ChannelLink {
            id: link.id.clone(),
        });
    }
    if let Some(node) = node.cast::<TimestampNode>() {
        return Some(MarkdownInline::Timestamp(node.timestamp));
    }
    if let Some(link) = node.cast::<BareLink>() {
        return Some(MarkdownInline::Link {
            href: link.href.clone(),
            children: vec![MarkdownInline::Text(link.href.clone())],
            escaped: link.escaped,
        });
    }
    if let Some(mention) = node.cast::<MentionNode>() {
        let kind = match mention.mention_type {
            "user" => MentionKind::User,
            "role" => MentionKind::Role,
            "everyone" => MentionKind::Everyone,
            _ => MentionKind::Here,
        };
        return Some(MarkdownInline::Mention {
            kind,
            id: mention.id.clone(),
        });
    }
    if let Some(emoji) = node.cast::<EmojiNode>() {
        return Some(MarkdownInline::Emoji {
            unicode: emoji.unicode.clone(),
            name: emoji.name.clone(),
            url: emoji.url.clone(),
        });
    }
    if let Some(emoji) = node.cast::<CustomEmojiNode>() {
        return Some(MarkdownInline::CustomEmoji {
            raw: emoji.raw.clone(),
        });
    }
    if node.is::<SpoilerNode>() {
        return Some(MarkdownInline::Spoiler(children_inlines(node)));
    }
    None
}

static CUSTOM_EMOJI_ONLY_RE: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"<a?:[^:]+:\d+>").expect("valid regex"));
static SHORTCODE_ONLY_RE: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r":[\d+_a-z-]+:").expect("valid regex"));
static UNICODE_EMOJI_RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"[0-9#*]\x{fe0f}?\x{20e3}|[\p{Extended_Pictographic}\p{Emoji_Modifier}\x{1f1e6}-\x{1f1ff}\x{fe0f}\x{200d}\x{e0020}-\x{e007f}]",
    )
    .expect("valid regex")
});

pub fn is_emoji_only_message(value: &str) -> bool {
    if value.trim().is_empty() {
        return false;
    }
    let without_custom = CUSTOM_EMOJI_ONLY_RE.replace_all(value, "");
    let without_shortcodes = SHORTCODE_ONLY_RE.replace_all(&without_custom, "");
    UNICODE_EMOJI_RE
        .replace_all(&without_shortcodes, "")
        .trim()
        .is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph(source: &str) -> Vec<MarkdownInline> {
        match parse_markdown(source).into_iter().next() {
            Some(MarkdownBlock::Paragraph(inlines)) => inlines,
            other => panic!("expected a paragraph, got {other:?}"),
        }
    }

    fn text(value: &str) -> MarkdownInline {
        MarkdownInline::Text(value.to_owned())
    }

    fn single_paragraph(source: &str, role: MarkdownRole) -> Vec<MarkdownInline> {
        let blocks = parse_markdown_with_role(source, role);
        assert_eq!(blocks.len(), 1, "expected one block, got {blocks:?}");
        match blocks.into_iter().next() {
            Some(MarkdownBlock::Paragraph(inlines)) => inlines,
            other => panic!("expected a paragraph, got {other:?}"),
        }
    }

    fn shown(source: &str) -> (String, String) {
        let inlines = paragraph(source);
        (MarkdownInline::plain_text(&inlines), format!("{inlines:?}"))
    }

    #[test]
    fn backslash_escapes_show_the_character_without_formatting() {
        for (source, expected, forbidden) in [
            (r"\*not italic\*", "*not italic*", "Emphasis"),
            (r"\*\*not bold\*\*", "**not bold**", "Strong"),
            (r"\|\|not spoiler\|\|", "||not spoiler||", "Spoiler"),
            (r"\<@123>", "<@123>", "Mention"),
            (r"\@everyone", "@everyone", "Mention"),
            (r"\:smile:", ":smile:", "Emoji"),
            (r"\<#123>", "<#123>", "ChannelLink"),
            (r"\[color=red]x[/color]", "[color=red]x[/color]", "Color"),
            (r"\~~not struck~~", "~~not struck~~", "Strikethrough"),
        ] {
            let (plain, debug) = shown(source);
            assert_eq!(plain, expected, "{source}");
            assert!(!debug.contains(forbidden), "{source}: {debug}");
        }
    }

    #[test]
    fn backslash_escapes_keep_literal_backslashes_and_code() {
        assert_eq!(shown(r"\# not heading").0, "# not heading");
        assert_eq!(shown(r"a\b").0, r"a\b");
        assert_eq!(shown(r"¯\_(ツ)_/¯").0, "¯_(ツ)_/¯");
        assert_eq!(
            paragraph(r"`\*code\*`"),
            vec![MarkdownInline::Code(r"\*code\*".to_owned())]
        );
    }

    #[test]
    fn escaped_links_stay_links_but_are_flagged() {
        assert_eq!(
            paragraph(r"\https://mutualzz.com/x yes"),
            vec![
                MarkdownInline::Link {
                    href: "https://mutualzz.com/x".into(),
                    children: vec![text("https://mutualzz.com/x")],
                    escaped: true,
                },
                text(" yes"),
            ]
        );
    }

    #[test]
    fn label_keeps_formatting_but_not_links_or_blocks() {
        assert_eq!(
            single_paragraph("# **general** <https://example.com>", MarkdownRole::Label),
            vec![
                text("# "),
                MarkdownInline::Strong(vec![text("general")]),
                text(" <https://example.com>"),
            ]
        );
    }

    #[test]
    fn channel_role_joins_lines_and_shows_everyone_as_text() {
        let inlines = single_paragraph("hello\n\n- @everyone", MarkdownRole::Channel);
        assert_eq!(MarkdownInline::plain_text(&inlines), "hello - @everyone");
        assert!(
            !inlines
                .iter()
                .any(|inline| matches!(inline, MarkdownInline::Mention { .. }))
        );
    }

    #[test]
    fn preview_role_keeps_mentions_on_one_line() {
        let inlines = single_paragraph("```\ncode\n```\n<@123>", MarkdownRole::Preview);
        assert!(inlines.iter().any(|inline| matches!(
            inline,
            MarkdownInline::Mention {
                kind: MentionKind::User,
                ..
            }
        )));
    }

    #[test]
    fn profile_role_has_no_mention_pills() {
        let inlines = single_paragraph("hi <@123>", MarkdownRole::Profile);
        assert!(
            !inlines
                .iter()
                .any(|inline| matches!(inline, MarkdownInline::Mention { .. }))
        );
    }

    #[test]
    fn plain_text_drops_markup() {
        assert_eq!(
            markdown_plain_text("**gen** __eral__ :smile:", MarkdownRole::Label),
            "gen eral 😄"
        );
    }

    #[test]
    fn plain_text_names_custom_emojis() {
        assert_eq!(
            markdown_plain_text("<a:uwu:1825645672>**Welcome**", MarkdownRole::Label),
            ":uwu:Welcome"
        );
    }

    #[test]
    fn emphasis_plugins_follow_electron_order() {
        assert_eq!(
            paragraph("**bold** *it* _it2_ __under__ ~~gone~~"),
            vec![
                MarkdownInline::Strong(vec![text("bold")]),
                text(" "),
                MarkdownInline::Emphasis(vec![text("it")]),
                text(" "),
                MarkdownInline::Emphasis(vec![text("it2")]),
                text(" "),
                MarkdownInline::Underline(vec![text("under")]),
                text(" "),
                MarkdownInline::Strikethrough(vec![text("gone")]),
            ]
        );
    }

    #[test]
    fn mentions_links_and_spoilers() {
        assert_eq!(
            paragraph("hi <@12> see https://a.com/x** ||secret||"),
            vec![
                text("hi "),
                MarkdownInline::Mention {
                    kind: MentionKind::User,
                    id: "12".into()
                },
                text(" see "),
                MarkdownInline::Link {
                    href: "https://a.com/x".into(),
                    children: vec![text("https://a.com/x")],
                    escaped: false,
                },
                text("**"),
                text(" "),
                MarkdownInline::Spoiler(vec![text("secret")]),
            ]
        );
    }

    #[test]
    fn color_tags_nest_their_content() {
        assert_eq!(
            paragraph("[color=red]**hot**[/color]!"),
            vec![
                MarkdownInline::Color {
                    color: "#ed4245".into(),
                    children: vec![MarkdownInline::Strong(vec![text("hot")])]
                },
                text("!"),
            ]
        );
    }

    #[test]
    fn anim_tags_nest_with_effects_and_ignore_unknown_names() {
        assert_eq!(
            paragraph("[anim=Wave][effect=rainbow]hi[/effect][/anim]"),
            vec![MarkdownInline::Animation {
                animation: "wave".into(),
                children: vec![MarkdownInline::Effect {
                    effect: "rainbow".into(),
                    children: vec![text("hi")]
                }]
            }]
        );
        assert_eq!(
            paragraph("[anim=spin]x[/anim]"),
            vec![text("[anim=spin]x[/anim]")]
        );
    }

    #[test]
    fn multiple_color_tags_in_one_line() {
        assert_eq!(
            paragraph("[color=red]hi[/color] [color=blue]jeff[/color]"),
            vec![
                MarkdownInline::Color {
                    color: "#ed4245".into(),
                    children: vec![text("hi")]
                },
                text(" "),
                MarkdownInline::Color {
                    color: "#3498db".into(),
                    children: vec![text("jeff")]
                },
            ]
        );
    }

    #[test]
    fn typographer_runs_after_plugins() {
        assert_eq!(
            paragraph("\"a\" -- b... **x -- y**"),
            vec![
                text("“a” – b… "),
                MarkdownInline::Strong(vec![text("x -- y")]),
            ]
        );
    }

    #[test]
    fn blank_lines_become_breaks_and_fences_keep_language() {
        assert_eq!(
            parse_markdown("one\n\n\ntwo\n```rs\nlet a = 1;\n```"),
            vec![
                MarkdownBlock::Paragraph(vec![text("one")]),
                MarkdownBlock::BlankLine,
                MarkdownBlock::BlankLine,
                MarkdownBlock::Paragraph(vec![text("two")]),
                MarkdownBlock::Code {
                    language: Some("rs".into()),
                    code: "let a = 1;".into()
                },
            ]
        );
    }

    #[test]
    fn shortcodes_become_twemoji_and_unknown_ones_stay_text() {
        let smile = MarkdownInline::Emoji {
            unicode: "😄".into(),
            name: "grinning_face_with_closed_eyes".into(),
            url: format!("{TWEMOJI_URL}/1f604.svg"),
        };
        assert_eq!(
            paragraph("hi :smile: :nope: <:x:1>"),
            vec![
                text("hi "),
                smile.clone(),
                text(" :nope: "),
                MarkdownInline::CustomEmoji {
                    raw: "<:x:1>".into()
                },
            ]
        );
        assert_eq!(paragraph("::smile::"), vec![smile]);
    }

    #[test]
    fn unicode_emojis_and_symbols_become_twemoji() {
        let urls = |source: &str| -> Vec<String> {
            paragraph(source)
                .into_iter()
                .filter_map(|inline| match inline {
                    MarkdownInline::Emoji { url, .. } => Some(url),
                    _ => None,
                })
                .collect()
        };
        let url = |hexcode: &str| format!("{TWEMOJI_URL}/{hexcode}.svg");
        assert_eq!(
            urls("hi :smile: 👋 👍🏽"),
            vec![url("1f604"), url("1f44b"), url("1f44d-1f3fd")]
        );
        assert_eq!(
            urls("❤ ❤️ © ™"),
            vec![url("2764"), url("2764"), url("a9"), url("2122")]
        );
        assert!(urls("10:30 #1 * → ★").is_empty());
    }

    #[test]
    fn emoji_only_detection() {
        assert!(is_emoji_only_message(":smile: 👍🏽 <a:party:12>"));
        assert!(!is_emoji_only_message("123"));
        assert!(!is_emoji_only_message("hi :smile:"));
        assert!(!is_emoji_only_message("  "));
    }

    #[test]
    fn images_are_not_rendered() {
        assert_eq!(
            paragraph("![img](https://example.com/a.png)"),
            vec![
                text("!"),
                MarkdownInline::Link {
                    href: "https://example.com/a.png".to_owned(),
                    children: vec![text("img")],
                    escaped: false,
                },
            ]
        );
    }

    #[test]
    fn composer_newlines_stay_line_breaks() {
        let blocks = parse_markdown(
            "hii
hii",
        );
        assert_eq!(
            blocks,
            vec![MarkdownBlock::Paragraph(vec![
                text("hii"),
                MarkdownInline::LineBreak,
                text("hii")
            ])]
        );
    }

    #[test]
    fn soft_breaks_are_line_breaks() {
        assert_eq!(
            paragraph("a\nb"),
            vec![text("a"), MarkdownInline::LineBreak, text("b")]
        );
    }

    #[test]
    fn formatting_wraps_links_emoji_code_and_lines() {
        assert_eq!(
            paragraph("**see https://a.com/x `y`\nnext** ***both***"),
            vec![
                MarkdownInline::Strong(vec![
                    text("see "),
                    MarkdownInline::Link {
                        href: "https://a.com/x".into(),
                        children: vec![text("https://a.com/x")],
                        escaped: false,
                    },
                    text(" "),
                    MarkdownInline::Code("y".into()),
                    MarkdownInline::LineBreak,
                    text("next"),
                ]),
                text(" "),
                MarkdownInline::Emphasis(vec![MarkdownInline::Strong(vec![text("both")])]),
            ]
        );
        assert_eq!(
            paragraph("**hi <@1> <#2> <t:5:R>**"),
            vec![MarkdownInline::Strong(vec![
                text("hi "),
                MarkdownInline::Mention {
                    kind: MentionKind::User,
                    id: "1".into()
                },
                text(" "),
                MarkdownInline::ChannelLink { id: "2".into() },
                text(" "),
                MarkdownInline::Timestamp(ParsedTimestamp {
                    seconds: 5,
                    style: TimestampStyle::Relative
                }),
            ])]
        );
        assert_eq!(paragraph("snake_case_name"), vec![text("snake_case_name")]);
    }

    #[test]
    fn code_keeps_channel_links_and_timestamps_as_text() {
        assert_eq!(
            paragraph("`<#1> <t:5>`"),
            vec![MarkdownInline::Code("<#1> <t:5>".into())]
        );
        assert_eq!(
            paragraph("<t:9999999999999>"),
            vec![text("<t:9999999999999>")]
        );
    }

    #[test]
    fn link_suffixes_only_lose_underscores_after_an_opening_one() {
        assert_eq!(
            paragraph("https://a.com/x_"),
            vec![MarkdownInline::Link {
                href: "https://a.com/x_".into(),
                children: vec![text("https://a.com/x_")],
                escaped: false,
            }]
        );
        assert_eq!(
            paragraph("_https://a.com/x_"),
            vec![MarkdownInline::Emphasis(vec![MarkdownInline::Link {
                href: "https://a.com/x".into(),
                children: vec![text("https://a.com/x")],
                escaped: false,
            }])]
        );
    }

    #[test]
    fn small_text_is_a_block_that_interrupts_paragraphs() {
        assert_eq!(
            parse_markdown("hi\n-# **tiny**\n-# two\n-#no\n> -# quoted\n\n- -# listed"),
            vec![
                MarkdownBlock::Paragraph(vec![text("hi")]),
                MarkdownBlock::Small(vec![MarkdownInline::Strong(vec![text("tiny")])]),
                MarkdownBlock::Small(vec![text("two")]),
                MarkdownBlock::Paragraph(vec![text("-#no")]),
                MarkdownBlock::Blockquote(vec![MarkdownBlock::Small(vec![text("quoted")])]),
                MarkdownBlock::BlankLine,
                MarkdownBlock::List {
                    start: None,
                    items: vec![vec![MarkdownBlock::Small(vec![text("listed")])]]
                },
            ]
        );
    }
}
