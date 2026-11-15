use std::sync::LazyLock;

use gpui::{App, Global, Hsla, Rgba, SharedString};
use serde::Deserialize;

const THEMES_JSON: &str = include_str!("../themes.json");
pub const DEFAULT_THEME_ID: &str = "baseDark";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub on_primary: Hsla,
    pub neutral: Hsla,
    pub background: Hsla,
    pub surface: Hsla,
    pub surface_raised: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub danger: Hsla,
    pub warning: Hsla,
    pub success: Hsla,
    pub info: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_accent: Hsla,
    pub text_muted: Hsla,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: ThemeKind,
    pub colors: ThemeColors,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThemeFileEntry {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: ThemeKind,
    colors: SemanticColors,
    on_primary: String,
    typography: TypographyColors,
}

#[derive(Deserialize)]
struct SemanticColors {
    primary: String,
    neutral: String,
    background: String,
    surface: String,
    danger: String,
    warning: String,
    success: String,
    info: String,
}

#[derive(Deserialize)]
struct TypographyColors {
    primary: String,
    secondary: String,
    accent: String,
    muted: String,
}

static BUILT_IN_THEMES: LazyLock<Vec<Theme>> = LazyLock::new(|| {
    let entries: Vec<ThemeFileEntry> =
        serde_json::from_str(THEMES_JSON).expect("themes.json is valid");
    entries.into_iter().map(Theme::from_entry).collect()
});

fn parse_hex(value: &str) -> Hsla {
    Rgba::try_from(value)
        .map(Hsla::from)
        .unwrap_or_else(|_| panic!("invalid color {value:?} in themes.json"))
}

impl Theme {
    fn from_entry(entry: ThemeFileEntry) -> Self {
        let text_primary = parse_hex(&entry.typography.primary);
        let primary = parse_hex(&entry.colors.primary);
        let surface = parse_hex(&entry.colors.surface);

        Self {
            id: entry.id.into(),
            name: entry.name.into(),
            kind: entry.kind,
            colors: ThemeColors {
                primary,
                primary_hover: primary.opacity(0.85),
                on_primary: parse_hex(&entry.on_primary),
                neutral: parse_hex(&entry.colors.neutral),
                background: parse_hex(&entry.colors.background),
                surface,
                surface_raised: surface.blend(text_primary.opacity(0.04)),
                hover: text_primary.opacity(0.06),
                selected: text_primary.opacity(0.12),
                border: text_primary.opacity(0.12),
                danger: parse_hex(&entry.colors.danger),
                warning: parse_hex(&entry.colors.warning),
                success: parse_hex(&entry.colors.success),
                info: parse_hex(&entry.colors.info),
                text_primary,
                text_secondary: parse_hex(&entry.typography.secondary),
                text_accent: parse_hex(&entry.typography.accent),
                text_muted: parse_hex(&entry.typography.muted),
            },
        }
    }
}

pub fn built_in_themes() -> &'static [Theme] {
    &BUILT_IN_THEMES
}

pub fn find_theme(theme_id: &str) -> Option<&'static Theme> {
    BUILT_IN_THEMES
        .iter()
        .find(|theme| theme.id.as_ref() == theme_id)
}

struct GlobalTheme(Theme);

impl Global for GlobalTheme {}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        &self.global::<GlobalTheme>().0
    }
}

pub fn set_theme(theme_id: Option<&str>, cx: &mut App) {
    let theme = theme_id
        .and_then(find_theme)
        .or_else(|| find_theme(DEFAULT_THEME_ID))
        .expect("default theme exists in themes.json")
        .clone();

    let is_same_theme = cx
        .try_global::<GlobalTheme>()
        .is_some_and(|current| current.0.id == theme.id);
    if is_same_theme {
        return;
    }

    cx.set_global(GlobalTheme(theme));
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_theme_parses() {
        assert!(built_in_themes().len() > 2);
        assert!(find_theme(DEFAULT_THEME_ID).is_some());
        assert!(find_theme("baseLight").is_some());
    }

    #[test]
    fn theme_ids_are_unique() {
        let mut ids: Vec<&str> = built_in_themes()
            .iter()
            .map(|theme| theme.id.as_ref())
            .collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }
}
