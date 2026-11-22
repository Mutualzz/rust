use std::collections::HashSet;
use std::ops::Range;

use super::color::resolve_markdown_text_color;

pub const BOLD: &str = "**";
pub const ITALIC: &str = "*";
pub const UNDERLINE: &str = "__";
pub const STRIKETHROUGH: &str = "~~";
pub const SPOILER: &str = "||";
pub const CODE: &str = "`";

const BLOCKQUOTE_PREFIX: &str = "> ";
const COLOR_CLOSE: &str = "[/color]";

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

fn open_color_tag_before(before: &str) -> Option<(usize, &str)> {
    let without_bracket = before.strip_suffix(']')?;
    let open_index = without_bracket.rfind("[color=")?;
    let lowered_prefix = before[open_index..open_index + "[color=".len()].to_ascii_lowercase();
    if lowered_prefix != "[color=" {
        return None;
    }
    let value = &without_bracket[open_index + "[color=".len()..];
    if value.is_empty() || value.contains(']') {
        return None;
    }
    Some((open_index, value))
}

pub fn wrap_selection_with_color(
    text: &str,
    selection: Range<usize>,
    color_input: &str,
) -> Option<FormatEdit> {
    if selection.is_empty() {
        return None;
    }
    let color = color_input.trim();
    let resolved = resolve_markdown_text_color(color)?;
    let selected = text.get(selection.clone())?;
    let before = &text[..selection.start];
    let after = &text[selection.end..];
    let open_tag = format!("[color={color}]");

    if let (Some((open_index, existing)), true) = (
        open_color_tag_before(before),
        after.starts_with(COLOR_CLOSE),
    ) {
        let same_color = existing.eq_ignore_ascii_case(color)
            || resolve_markdown_text_color(existing).as_deref() == Some(resolved.as_str());
        let rest = &after[COLOR_CLOSE.len()..];
        if same_color {
            return Some(FormatEdit {
                text: format!("{}{selected}{rest}", &text[..open_index]),
                selection: open_index..open_index + selected.len(),
            });
        }
        let start = open_index + open_tag.len();
        return Some(FormatEdit {
            text: format!(
                "{}{open_tag}{selected}{COLOR_CLOSE}{rest}",
                &text[..open_index]
            ),
            selection: start..start + selected.len(),
        });
    }

    let start = selection.start + open_tag.len();
    Some(FormatEdit {
        text: format!("{before}{open_tag}{selected}{COLOR_CLOSE}{after}"),
        selection: start..start + selected.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let colored = wrap_selection_with_color("hey you", 4..7, "red").unwrap();
        assert_eq!(colored.text, "hey [color=red]you[/color]");
        assert_eq!(colored.selection, 15..18);

        let recolored =
            wrap_selection_with_color(&colored.text, colored.selection.clone(), "#3498db").unwrap();
        assert_eq!(recolored.text, "hey [color=#3498db]you[/color]");

        let removed =
            wrap_selection_with_color(&colored.text, colored.selection, "#ED4245").unwrap();
        assert_eq!(removed.text, "hey you");
        assert_eq!(removed.selection, 4..7);

        assert!(wrap_selection_with_color("abc", 0..3, "notacolor").is_none());
    }
}
