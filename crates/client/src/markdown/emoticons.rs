use std::ops::Range;

use super::emoji_data::{emoji_for_emoticon, emoticon_keys};
use super::escapes::mask_markdown_escapes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmoticonConversion {
    pub range: Range<usize>,
    pub replacement: String,
}

pub fn emoticon_conversion(previous: &str, text: &str, caret: usize) -> Option<EmoticonConversion> {
    let before_caret = text.get(..caret)?;
    let typed = before_caret.chars().next_back()?;
    if !typed.is_whitespace() {
        return None;
    }
    let typed_start = caret - typed.len_utf8();
    let typed_only_this = text.len() == previous.len() + typed.len_utf8()
        && previous.get(..typed_start) == text.get(..typed_start)
        && previous.get(typed_start..) == text.get(caret..);
    if !typed_only_this {
        return None;
    }
    let before_typed = mask_markdown_escapes(&before_caret[..typed_start]);
    let emoticon = emoticon_keys()
        .filter(|key| before_typed.ends_with(key))
        .max_by_key(|key| key.len())?;
    let emoji = emoji_for_emoticon(emoticon)?;
    let start = typed_start - emoticon.len();
    Some(EmoticonConversion {
        range: start..caret,
        replacement: format!(":{}: ", emoji.name.trim_matches(':').to_lowercase()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_the_emoticon_before_the_typed_space() {
        let conversion = emoticon_conversion("hi :)", "hi :) ", 6).unwrap();
        assert_eq!(conversion.range, 3..6);
        assert!(conversion.replacement.starts_with(':'));
        assert!(conversion.replacement.ends_with(": "));
    }

    #[test]
    fn converts_mid_text_when_the_space_is_typed_there() {
        let conversion = emoticon_conversion("a :)b", "a :) b", 5).unwrap();
        assert_eq!(conversion.range, 2..5);
    }

    #[test]
    fn prefers_the_longest_emoticon() {
        let short = emoticon_conversion(":)", ":) ", 3).unwrap();
        let long = emoticon_conversion(">:)", ">:) ", 4).unwrap();
        assert_eq!(long.range, 0..4);
        assert_ne!(short.replacement, long.replacement);
    }

    #[test]
    fn needs_a_single_typed_space_after_a_known_emoticon() {
        assert!(emoticon_conversion("hi :", "hi :)", 5).is_none());
        assert!(emoticon_conversion("hello", "hello ", 6).is_none());
        assert!(emoticon_conversion(">.<", ">.< ", 4).is_none());
        assert!(emoticon_conversion("hi :)  ", "hi :) ", 6).is_none());
        assert!(emoticon_conversion("", "hi :) ", 6).is_none());
    }
}
