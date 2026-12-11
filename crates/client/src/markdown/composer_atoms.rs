use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::emoji_data::{DefaultEmoji, emoji_for_shortcode};
use super::escapes::mask_markdown_escapes;
use super::input_code_blocks::is_line_inside_code_block;
use super::plugins::TWEMOJI_URL;
use super::timestamp::{ParsedTimestamp, TIMESTAMP_RE, parse_timestamp};
use crate::app_url::{ParsedAppUrl, app_url_source, parse_app_url};

static VOID_INLINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"<a?:[^:]+:\d+>|<@&?\d+>|<#[0-9]+>|{}|@everyone|@here|{}|:[a-zA-Z0-9_]+:",
        TIMESTAMP_RE.as_str(),
        app_url_source(),
    ))
    .expect("valid composer atom regex")
});

static CUSTOM_EMOJI_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^<(a)?:([^:]+):(\d+)>$").expect("valid custom emoji regex"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerAtomKind {
    Emoji {
        name: String,
        unicode: String,
        url: String,
    },
    CustomEmoji {
        id: String,
        name: String,
        animated: bool,
    },
    UserMention(String),
    RoleMention(String),
    ChannelLink(String),
    AppLink(ParsedAppUrl),
    Timestamp(ParsedTimestamp),
    Everyone,
    Here,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerAtom {
    pub range: Range<usize>,
    pub kind: ComposerAtomKind,
}

pub fn composer_atoms(text: &str) -> Vec<ComposerAtom> {
    let masked = mask_markdown_escapes(text);
    VOID_INLINE_RE
        .find_iter(&masked)
        .filter_map(|found| {
            let kind = atom_kind(&text[found.range()])?;
            let is_link = matches!(kind, ComposerAtomKind::AppLink(_));
            if is_link && !is_followed_by_space(&text[found.end()..]) {
                return None;
            }
            if kind.stays_text_in_code() && is_inside_code(text, found.start()) {
                return None;
            }
            Some(ComposerAtom {
                range: found.range(),
                kind,
            })
        })
        .collect()
}

impl ComposerAtomKind {
    fn stays_text_in_code(&self) -> bool {
        matches!(
            self,
            Self::ChannelLink(_) | Self::AppLink(_) | Self::Timestamp(_)
        )
    }
}

pub fn is_inside_inline_code(text_before: &str) -> bool {
    text_before.matches('`').count() % 2 == 1
}

fn is_inside_code(text: &str, offset: usize) -> bool {
    let line_start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    is_inside_inline_code(&text[line_start..offset]) || is_line_inside_code_block(text, offset)
}

pub fn is_followed_by_space(text_after: &str) -> bool {
    text_after
        .trim_start_matches(['*', '_', '~', '|'])
        .chars()
        .next()
        .is_none_or(char::is_whitespace)
}

fn atom_kind(part: &str) -> Option<ComposerAtomKind> {
    if let Some(timestamp) = parse_timestamp(part) {
        return Some(ComposerAtomKind::Timestamp(timestamp));
    }
    if let Some(channel_id) = part
        .strip_prefix("<#")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        return Some(ComposerAtomKind::ChannelLink(channel_id.to_owned()));
    }
    if part.starts_with("https://") {
        return parse_app_url(part).map(ComposerAtomKind::AppLink);
    }
    if let Some(captures) = CUSTOM_EMOJI_RE.captures(part) {
        return Some(ComposerAtomKind::CustomEmoji {
            animated: captures.get(1).is_some(),
            name: captures[2].to_owned(),
            id: captures[3].to_owned(),
        });
    }
    if let Some(role_id) = part
        .strip_prefix("<@&")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        return Some(ComposerAtomKind::RoleMention(role_id.to_owned()));
    }
    if let Some(user_id) = part
        .strip_prefix("<@")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        return Some(ComposerAtomKind::UserMention(user_id.to_owned()));
    }
    match part {
        "@everyone" => return Some(ComposerAtomKind::Everyone),
        "@here" => return Some(ComposerAtomKind::Here),
        _ => {}
    }
    let shortcode = part.strip_prefix(':')?.strip_suffix(':')?.to_lowercase();
    let DefaultEmoji {
        unicode,
        hexcode,
        name,
    } = emoji_for_shortcode(&shortcode)?;
    Some(ComposerAtomKind::Emoji {
        name: name.to_owned(),
        unicode: unicode.to_owned(),
        url: format!("{TWEMOJI_URL}/{hexcode}.svg"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_void_inline_like_markdown_to_slate() {
        let text = "hi :smile: <@123> <@&9> <a:party:42> @everyone @here :notanemoji:";
        let atoms = composer_atoms(text);
        let kinds: Vec<&ComposerAtomKind> = atoms.iter().map(|atom| &atom.kind).collect();
        assert_eq!(atoms.len(), 6);
        assert!(matches!(kinds[0], ComposerAtomKind::Emoji { .. }));
        assert_eq!(kinds[1], &ComposerAtomKind::UserMention("123".to_owned()));
        assert_eq!(kinds[2], &ComposerAtomKind::RoleMention("9".to_owned()));
        assert_eq!(
            kinds[3],
            &ComposerAtomKind::CustomEmoji {
                id: "42".to_owned(),
                name: "party".to_owned(),
                animated: true,
            }
        );
        assert_eq!(kinds[4], &ComposerAtomKind::Everyone);
        assert_eq!(kinds[5], &ComposerAtomKind::Here);
        assert_eq!(&text[atoms[0].range.clone()], ":smile:");
    }

    #[test]
    fn links_and_timestamps_are_atoms_outside_code() {
        let text =
            "<#1> <t:5:R> https://mutualzz.com/spaces/1/2 `<#1>` https://mutualzz.com/spaces/1x";
        let kinds: Vec<ComposerAtomKind> = composer_atoms(text)
            .into_iter()
            .map(|atom| atom.kind)
            .collect();
        assert_eq!(kinds.len(), 3);
        assert_eq!(kinds[0], ComposerAtomKind::ChannelLink("1".to_owned()));
        assert!(matches!(kinds[1], ComposerAtomKind::Timestamp(_)));
        assert!(matches!(kinds[2], ComposerAtomKind::AppLink(_)));
        assert!(composer_atoms("```\n<#1> <t:5>\n```").is_empty());
        assert!(composer_atoms("[a](https://mutualzz.com/spaces/1)").is_empty());
        assert_eq!(composer_atoms("**https://mutualzz.com/spaces/1**").len(), 1);
    }

    #[test]
    fn shortcodes_are_case_insensitive() {
        let atoms = composer_atoms(":SMILE:");
        assert_eq!(atoms.len(), 1);
        assert_eq!(atoms[0].range, 0..7);
    }

    #[test]
    fn unknown_shortcode_stays_text() {
        assert!(composer_atoms(":definitely_not_real:").is_empty());
    }
}
