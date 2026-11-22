use std::sync::LazyLock;

use regex::Regex;

pub const MARKDOWN_COLOR_PRESETS: [(&str, &str); 8] = [
    ("red", "#ed4245"),
    ("orange", "#e67e22"),
    ("yellow", "#f1c40f"),
    ("green", "#57f287"),
    ("blue", "#3498db"),
    ("purple", "#9b59b6"),
    ("pink", "#eb459e"),
    ("gray", "#95a5a6"),
];

static HEX_COLOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$").expect("valid regex"));

fn normalize_hex(hex: &str) -> String {
    let raw = hex[1..].to_lowercase();
    if raw.len() == 3 {
        let expanded: String = raw.chars().flat_map(|digit| [digit, digit]).collect();
        return format!("#{expanded}");
    }
    format!("#{raw}")
}

pub fn resolve_markdown_text_color(input: &str) -> Option<String> {
    let value = input.trim();
    if value.is_empty() {
        return None;
    }
    let lowercase = value.to_lowercase();
    if let Some((_, hex)) = MARKDOWN_COLOR_PRESETS
        .iter()
        .find(|(name, _)| *name == lowercase)
    {
        return Some((*hex).to_owned());
    }
    if !HEX_COLOR_RE.is_match(value) {
        return None;
    }
    Some(normalize_hex(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_presets_and_short_hex() {
        assert_eq!(
            resolve_markdown_text_color("Red").as_deref(),
            Some("#ed4245")
        );
        assert_eq!(
            resolve_markdown_text_color("#ABC").as_deref(),
            Some("#aabbcc")
        );
        assert!(resolve_markdown_text_color("#abcd").is_none());
        assert!(resolve_markdown_text_color("  ").is_none());
    }
}
