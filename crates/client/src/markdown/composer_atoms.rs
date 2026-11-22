use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::emoji_data::{DefaultEmoji, emoji_for_shortcode};
use super::plugins::TWEMOJI_URL;

static VOID_INLINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<a?:[^:]+:\d+>|<@&?\d+>|@everyone|@here|:[a-zA-Z0-9_]+:")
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
    Everyone,
    Here,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerAtom {
    pub range: Range<usize>,
    pub kind: ComposerAtomKind,
}

pub fn composer_atoms(text: &str) -> Vec<ComposerAtom> {
    VOID_INLINE_RE
        .find_iter(text)
        .filter_map(|found| {
            let kind = atom_kind(found.as_str())?;
            Some(ComposerAtom {
                range: found.range(),
                kind,
            })
        })
        .collect()
}

fn atom_kind(part: &str) -> Option<ComposerAtomKind> {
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
