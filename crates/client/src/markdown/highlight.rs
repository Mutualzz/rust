use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::str::FromStr;
use std::sync::{Arc, Mutex, OnceLock};

use syntect::easy::HighlightLines;
use syntect::highlighting::{
    Color, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings,
};
use syntect::parsing::{SyntaxReference, SyntaxSet};

use super::code_themes::{GITHUB_DARK, GITHUB_LIGHT};

const CACHE_LIMIT: usize = 256;
const PLAIN_TEXT: &str = "Plain Text";
const LANGUAGE_ALIASES: [(&str, &str); 12] = [
    ("c++", "cpp"),
    ("c#", "cs"),
    ("csharp", "cs"),
    ("shell", "sh"),
    ("shellscript", "sh"),
    ("zsh", "sh"),
    ("docker", "dockerfile"),
    ("golang", "go"),
    ("objective-c", "m"),
    ("objc", "m"),
    ("powershell", "ps1"),
    ("jsonc", "json"),
];

pub struct CodeThemeRule {
    pub scopes: &'static [&'static str],
    pub foreground: &'static str,
}

pub struct CodeThemeData {
    pub name: &'static str,
    pub foreground: &'static str,
    pub rules: &'static [CodeThemeRule],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodeThemeType {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeToken {
    pub content: String,
    pub color: CodeColor,
}

pub type HighlightedCode = Arc<Vec<Vec<CodeToken>>>;

fn parse_hex(value: &str) -> Option<Color> {
    let hex = value.trim().strip_prefix('#')?;
    let expanded: String = match hex.len() {
        3 | 4 => hex.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => hex.to_owned(),
        _ => return None,
    };
    let channel = |index: usize| u8::from_str_radix(expanded.get(index..index + 2)?, 16).ok();
    Some(Color {
        r: channel(0)?,
        g: channel(2)?,
        b: channel(4)?,
        a: if expanded.len() == 8 {
            channel(6)?
        } else {
            255
        },
    })
}

fn build_theme(data: &CodeThemeData) -> Theme {
    Theme {
        name: Some(data.name.to_owned()),
        author: None,
        settings: ThemeSettings {
            foreground: parse_hex(data.foreground),
            ..ThemeSettings::default()
        },
        scopes: data
            .rules
            .iter()
            .filter_map(|rule| {
                Some(ThemeItem {
                    scope: ScopeSelectors::from_str(&rule.scopes.join(", ")).ok()?,
                    style: StyleModifier {
                        foreground: parse_hex(rule.foreground),
                        background: None,
                        font_style: None,
                    },
                })
            })
            .collect(),
    }
}

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(two_face::syntax::extra_newlines)
}

fn theme(theme_type: CodeThemeType) -> &'static Theme {
    static THEMES: OnceLock<(Theme, Theme)> = OnceLock::new();
    let (dark, light) =
        THEMES.get_or_init(|| (build_theme(&GITHUB_DARK), build_theme(&GITHUB_LIGHT)));
    match theme_type {
        CodeThemeType::Dark => dark,
        CodeThemeType::Light => light,
    }
}

pub fn resolve_code_language(input: Option<&str>) -> Option<&'static SyntaxReference> {
    let name = input?.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let token = LANGUAGE_ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name.as_str(), |(_, target)| target);
    syntaxes()
        .find_syntax_by_token(token)
        .filter(|syntax| syntax.name != PLAIN_TEXT)
}

fn highlight_uncached(
    code: &str,
    syntax: &SyntaxReference,
    theme_type: CodeThemeType,
) -> Option<Vec<Vec<CodeToken>>> {
    let mut highlighter = HighlightLines::new(syntax, theme(theme_type));
    let mut lines = Vec::new();
    for line in code.split('\n') {
        let with_ending = format!("{line}\n");
        let ranges = highlighter.highlight_line(&with_ending, syntaxes()).ok()?;
        let tokens = ranges
            .into_iter()
            .filter_map(|(style, text)| {
                let content = text.trim_end_matches('\n');
                (!content.is_empty()).then(|| CodeToken {
                    content: content.to_owned(),
                    color: CodeColor {
                        red: style.foreground.r,
                        green: style.foreground.g,
                        blue: style.foreground.b,
                        alpha: style.foreground.a,
                    },
                })
            })
            .collect();
        lines.push(tokens);
    }
    Some(lines)
}

pub fn highlight_code(
    code: &str,
    language: Option<&str>,
    theme_type: CodeThemeType,
) -> Option<HighlightedCode> {
    static CACHE: OnceLock<Mutex<HashMap<u64, HighlightedCode>>> = OnceLock::new();
    let syntax = resolve_code_language(language)?;
    let mut hasher = DefaultHasher::new();
    (code, &syntax.name, theme_type).hash(&mut hasher);
    let key = hasher.finish();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache.lock().ok()?.get(&key) {
        return Some(cached.clone());
    }
    let highlighted = Arc::new(highlight_uncached(code, syntax, theme_type)?);
    let mut cache = cache.lock().ok()?;
    if cache.len() >= CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(key, highlighted.clone());
    Some(highlighted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(hex: &str) -> CodeColor {
        let parsed = parse_hex(hex).unwrap();
        CodeColor {
            red: parsed.r,
            green: parsed.g,
            blue: parsed.b,
            alpha: parsed.a,
        }
    }

    #[test]
    fn highlights_with_the_github_themes() {
        let lines = highlight_code("let value = 1;\n// note", Some("rust"), CodeThemeType::Dark)
            .expect("rust is supported");
        assert_eq!(lines.len(), 2);
        let keyword = lines[0]
            .iter()
            .find(|token| token.content == "let")
            .unwrap();
        assert_eq!(keyword.color, color("#f97583"));
        let comment = lines[1]
            .iter()
            .find(|token| token.content.contains("note"))
            .unwrap();
        assert_eq!(comment.color, color("#6a737d"));
        let light = highlight_code("let value = 1;", Some("rs"), CodeThemeType::Light).unwrap();
        assert_ne!(light[0][0].color, keyword.color);
    }

    #[test]
    fn resolves_aliases_and_rejects_unknown_languages() {
        for language in [
            "js",
            "typescript",
            "ts",
            "py",
            "c++",
            "c#",
            "shell",
            "json",
            "yaml",
        ] {
            assert!(
                resolve_code_language(Some(language)).is_some(),
                "{language}"
            );
        }
        assert!(resolve_code_language(Some("definitely-not-a-language")).is_none());
        assert!(resolve_code_language(Some("txt")).is_none());
        assert!(resolve_code_language(None).is_none());
        assert_eq!(parse_hex("#fff").unwrap().r, 255);
    }
}
