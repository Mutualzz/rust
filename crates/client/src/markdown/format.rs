use std::collections::HashSet;
use std::ops::Range;

use super::tags::TagDefinition;

pub const BOLD: &str = "**";
pub const ITALIC: &str = "*";
pub const UNDERLINE: &str = "__";
pub const STRIKETHROUGH: &str = "~~";
pub const SPOILER: &str = "||";
pub const CODE: &str = "`";

const BLOCKQUOTE_PREFIX: &str = "> ";

const MARKERS: [(&str, &str); 7] = [
    ("**", BOLD),
    ("__", UNDERLINE),
    ("~~", STRIKETHROUGH),
    ("||", SPOILER),
    ("*", ITALIC),
    ("`", CODE),
    ("_", ITALIC),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatEdit {
    pub text: String,
    pub selection: Range<usize>,
}

pub fn active_formats(text: &str, selection: Range<usize>) -> Vec<&'static str> {
    if selection.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut open: Vec<(&'static str, usize)> = Vec::new();
    let mut active_at: Vec<HashSet<&'static str>> = vec![HashSet::new(); text.len() + 1];
    let mut index = 0;
    while index < bytes.len() {
        if !text.is_char_boundary(index) {
            index += 1;
            continue;
        }
        let hit = MARKERS
            .iter()
            .find(|(marker, _)| text[index..].starts_with(marker));
        match hit {
            Some((marker, kind)) => {
                match open.iter().rposition(|(open_kind, _)| open_kind == kind) {
                    Some(position) => {
                        let (_, open_at) = open.remove(position);
                        let content_start = open_at + marker.len();
                        for slot in active_at.iter_mut().take(index).skip(content_start) {
                            slot.insert(kind);
                        }
                    }
                    None => open.push((kind, index)),
                }
                index += marker.len();
            }
            None => index += 1,
        }
    }
    let mut formats: Vec<&'static str> = Vec::new();
    for slot in active_at
        .iter()
        .take(selection.end.min(text.len()))
        .skip(selection.start)
    {
        for kind in slot {
            if !formats.contains(kind) {
                formats.push(kind);
            }
        }
    }
    formats
}

pub fn wrap_selection(
    text: &str,
    selection: Range<usize>,
    wrapper: &'static str,
    active: &[&'static str],
) -> Option<FormatEdit> {
    if selection.is_empty() {
        return None;
    }
    let outer_length: usize = active.iter().map(|marker| marker.len()).sum();
    let left = selection.start.checked_sub(outer_length)?;
    let right = (selection.end + outer_length).min(text.len());
    let mut core = text.get(left..right)?.to_owned();
    for marker in active {
        if core.len() < marker.len() * 2 {
            return None;
        }
        core = core[marker.len()..core.len() - marker.len()].to_owned();
    }
    let wrappers: Vec<&'static str> = if active.contains(&wrapper) {
        active
            .iter()
            .copied()
            .filter(|marker| *marker != wrapper)
            .collect()
    } else {
        active
            .iter()
            .copied()
            .filter(|marker| *marker != wrapper)
            .chain(std::iter::once(wrapper))
            .collect()
    };
    let mut wrapped = core.clone();
    for marker in wrappers.iter().rev() {
        wrapped = format!("{marker}{wrapped}{marker}");
    }
    let new_outer: usize = wrappers.iter().map(|marker| marker.len()).sum();
    Some(FormatEdit {
        text: format!("{}{}{}", &text[..left], wrapped, &text[right..]),
        selection: left + new_outer..left + new_outer + core.len(),
    })
}

pub fn is_blockquote(text: &str) -> bool {
    text.starts_with(BLOCKQUOTE_PREFIX)
}

pub fn toggle_blockquote(text: &str, selection: Range<usize>) -> FormatEdit {
    if is_blockquote(text) {
        let shift = BLOCKQUOTE_PREFIX.len();
        FormatEdit {
            text: text[shift..].to_owned(),
            selection: selection.start.saturating_sub(shift)..selection.end.saturating_sub(shift),
        }
    } else {
        let shift = BLOCKQUOTE_PREFIX.len();
        FormatEdit {
            text: format!("{BLOCKQUOTE_PREFIX}{text}"),
            selection: selection.start + shift..selection.end + shift,
        }
    }
}

fn open_tag_before<'text>(before: &'text str, tag_name: &str) -> Option<(usize, &'text str)> {
    let without_bracket = before.strip_suffix(']')?;
    let open_marker = format!("[{tag_name}=");
    let open_index = without_bracket.to_ascii_lowercase().rfind(&open_marker)?;
    let value = &without_bracket[open_index + open_marker.len()..];
    if value.is_empty() || value.contains(']') {
        return None;
    }
    Some((open_index, value))
}

pub fn wrap_selection_with_tag(
    text: &str,
    selection: Range<usize>,
    tag: &TagDefinition,
    value_input: &str,
) -> Option<FormatEdit> {
    if selection.is_empty() {
        return None;
    }
    let value = value_input.trim();
    let resolved = (tag.resolve)(value)?;
    let selected = text.get(selection.clone())?;
    let before = &text[..selection.start];
    let after = &text[selection.end..];
    let open_tag = format!("[{}={value}]", tag.name);
    let close_tag = format!("[/{}]", tag.name);

    if let Some((open_index, existing)) = open_tag_before(before, tag.name)
        && after.starts_with(&close_tag)
    {
        let same_value = existing.eq_ignore_ascii_case(value)
            || (tag.resolve)(existing).as_deref() == Some(resolved.as_str());
        let rest = &after[close_tag.len()..];
        if same_value {
            return Some(FormatEdit {
                text: format!("{}{selected}{rest}", &text[..open_index]),
                selection: open_index..open_index + selected.len(),
            });
        }
        let start = open_index + open_tag.len();
        return Some(FormatEdit {
            text: format!(
                "{}{open_tag}{selected}{close_tag}{rest}",
                &text[..open_index]
            ),
            selection: start..start + selected.len(),
        });
    }

    let start = selection.start + open_tag.len();
    Some(FormatEdit {
        text: format!("{before}{open_tag}{selected}{close_tag}{after}"),
        selection: start..start + selected.len(),
    })
}

pub fn active_tag_value(text: &str, selection: Range<usize>, tag_name: &str) -> Option<String> {
    let selected = text.get(selection.clone())?;
    if selected.contains('\n') {
        return None;
    }
    let pattern = regex::Regex::new(&format!(
        r"(?is)\[{name}=([^\]]+)\](.*?)\[/{name}\]",
        name = regex::escape(tag_name)
    ))
    .ok()?;
    let mut active = None;
    for captures in pattern.captures_iter(text) {
        let (Some(value), Some(content)) = (captures.get(1), captures.get(2)) else {
            continue;
        };
        if selection.start >= content.start() && selection.end <= content.end() {
            active = Some(value.as_str().to_owned());
        }
    }
    active
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::tags::{COLOR_TAG, EFFECT_TAG};

    #[test]
    fn active_tag_value_finds_the_enclosing_tag() {
        let text = "a [color=red]hello[/color] b";
        assert_eq!(
            active_tag_value(text, 13..18, "color").as_deref(),
            Some("red")
        );
        assert_eq!(active_tag_value(text, 0..1, "color"), None);
        assert_eq!(active_tag_value(text, 13..18, "effect"), None);
        let nested = "[effect=glow][color=blue]x[/color][/effect]";
        assert_eq!(
            active_tag_value(nested, 25..26, "effect").as_deref(),
            Some("glow")
        );
        assert_eq!(
            active_tag_value(nested, 25..26, "color").as_deref(),
            Some("blue")
        );
    }

    #[test]
    fn active_formats_follow_paired_markers() {
        let text = "a **bold** and *it*";
        assert_eq!(active_formats(text, 4..8), vec![BOLD]);
        assert_eq!(active_formats(text, 16..18), vec![ITALIC]);
        assert!(active_formats(text, 0..1).is_empty());
        assert_eq!(active_formats("ünï **ç**", 7..9), vec![BOLD]);
    }

    #[test]
    fn wrapping_adds_and_removes_markers() {
        let added = wrap_selection("say hi", 4..6, BOLD, &[]).unwrap();
        assert_eq!(added.text, "say **hi**");
        assert_eq!(added.selection, 6..8);

        let active = active_formats(&added.text, added.selection.clone());
        let removed = wrap_selection(&added.text, added.selection, BOLD, &active).unwrap();
        assert_eq!(removed.text, "say hi");
        assert_eq!(removed.selection, 4..6);

        let both = wrap_selection("say **hi**", 6..8, ITALIC, &[BOLD]).unwrap();
        assert_eq!(both.text, "say ***hi***");
        assert_eq!(both.selection, 7..9);
    }

    #[test]
    fn blockquote_toggles_the_line_prefix() {
        let quoted = toggle_blockquote("hello", 0..5);
        assert_eq!(quoted.text, "> hello");
        assert_eq!(quoted.selection, 2..7);
        let plain = toggle_blockquote(&quoted.text, quoted.selection);
        assert_eq!(plain.text, "hello");
        assert_eq!(plain.selection, 0..5);
    }

    #[test]
    fn color_tags_wrap_replace_and_unwrap() {
        let colored = wrap_selection_with_tag("hey you", 4..7, &COLOR_TAG, "red").unwrap();
        assert_eq!(colored.text, "hey [color=red]you[/color]");
        assert_eq!(colored.selection, 15..18);

        let recolored = wrap_selection_with_tag(
            &colored.text,
            colored.selection.clone(),
            &COLOR_TAG,
            "#3498db",
        )
        .unwrap();
        assert_eq!(recolored.text, "hey [color=#3498db]you[/color]");

        let removed =
            wrap_selection_with_tag(&colored.text, colored.selection, &COLOR_TAG, "#ED4245")
                .unwrap();
        assert_eq!(removed.text, "hey you");
        assert_eq!(removed.selection, 4..7);

        assert!(wrap_selection_with_tag("abc", 0..3, &COLOR_TAG, "notacolor").is_none());
    }

    #[test]
    fn effect_tags_wrap_replace_and_unwrap() {
        let glowing = wrap_selection_with_tag("hey you", 4..7, &EFFECT_TAG, "glow").unwrap();
        assert_eq!(glowing.text, "hey [effect=glow]you[/effect]");
        assert_eq!(glowing.selection, 17..20);

        let rainbow = wrap_selection_with_tag(
            &glowing.text,
            glowing.selection.clone(),
            &EFFECT_TAG,
            "rainbow",
        )
        .unwrap();
        assert_eq!(rainbow.text, "hey [effect=rainbow]you[/effect]");

        let removed =
            wrap_selection_with_tag(&glowing.text, glowing.selection, &EFFECT_TAG, "Glow").unwrap();
        assert_eq!(removed.text, "hey you");
        assert_eq!(removed.selection, 4..7);

        assert!(wrap_selection_with_tag("abc", 0..3, &EFFECT_TAG, "sparkle").is_none());
    }
}
