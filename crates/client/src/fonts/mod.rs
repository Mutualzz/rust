mod font_catalog;
pub mod library;
mod prepare;

use anyhow::{Result, bail};

pub use font_catalog::FONT_CATALOG;
pub use prepare::{FontDescription, prepare_font};

pub const CUSTOM_FONT_PREFIX: &str = "font:";
pub const DEFAULT_FONT_FAMILY: &str = "Rubik";
const WEB_FONT_FAMILY_MAX_LENGTH: usize = 80;
pub const DEFAULT_FONT_WEIGHTS: [u16; 4] = [400, 500, 600, 700];
const TRUETYPE_USER_AGENT: &str = "Mozilla/4.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontProvider {
    Google,
    Fontshare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontDefinition {
    pub id: &'static str,
    pub family: &'static str,
    pub category: &'static str,
    pub weights: &'static [u16],
    pub provider: FontProvider,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontSource {
    Web {
        family: String,
        weights: Vec<u16>,
        provider: FontProvider,
    },
    Custom {
        hash: String,
        extension: String,
    },
    CustomId {
        font_id: String,
    },
}

pub fn font_by_family(family: &str) -> Option<&'static FontDefinition> {
    let key = family.trim().to_lowercase();
    FONT_CATALOG
        .iter()
        .find(|font| font.family.to_lowercase() == key || font.id == key)
}

pub fn provider_label(provider: FontProvider) -> &'static str {
    match provider {
        FontProvider::Fontshare => "Fontshare",
        FontProvider::Google => "Google / Bunny",
    }
}

pub fn search_fonts(query: &str) -> Vec<&'static FontDefinition> {
    let trimmed = query.trim().to_lowercase();
    if trimmed.is_empty() {
        return FONT_CATALOG.iter().collect();
    }
    FONT_CATALOG
        .iter()
        .filter(|font| {
            let provider_words = match font.provider {
                FontProvider::Fontshare => "fontshare indian type foundry",
                FontProvider::Google => "google bunny",
            };
            font.family.to_lowercase().contains(&trimmed)
                || font.id.contains(&trimmed)
                || font.category.contains(&trimmed)
                || provider_words.contains(&trimmed)
        })
        .collect()
}

pub fn extract_primary_font_family(font_family: &str) -> Option<String> {
    let trimmed = font_family.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_custom_font_ref(trimmed) {
        return Some(trimmed.to_owned());
    }
    let quoted = trimmed.find(['\'', '"']).and_then(|start| {
        let quote = trimmed[start..].chars().next()?;
        let rest = &trimmed[start + 1..];
        let end = rest.find(quote)?;
        Some(rest[..end].to_owned()).filter(|name| !name.is_empty())
    });
    let primary = quoted.or_else(|| {
        trimmed
            .split(',')
            .next()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    })?;
    Some(
        font_by_family(&primary)
            .map(|font| font.family.to_owned())
            .unwrap_or(primary),
    )
}

pub fn parse_custom_font_id(value: &str) -> Option<String> {
    let font_id = value.strip_prefix(CUSTOM_FONT_PREFIX)?;
    let valid =
        (1..=19).contains(&font_id.len()) && font_id.bytes().all(|byte| byte.is_ascii_digit());
    valid.then(|| font_id.to_owned())
}

pub fn is_custom_font_ref(value: &str) -> bool {
    if parse_custom_font_id(value).is_some() {
        return true;
    }
    let Some(rest) = value.strip_prefix(CUSTOM_FONT_PREFIX) else {
        return false;
    };
    let (hash, extension) = match rest.split_once('.') {
        Some((hash, extension)) => (hash, Some(extension.to_lowercase())),
        None => (rest, None),
    };
    hash.len() == 64
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        && extension
            .as_deref()
            .is_none_or(|extension| matches!(extension, "woff2" | "woff" | "ttf" | "otf"))
}

pub fn is_valid_web_font_family_name(value: &str) -> bool {
    let trimmed = value.trim();
    let mut characters = trimmed.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    trimmed.chars().count() <= WEB_FONT_FAMILY_MAX_LENGTH
        && first.is_alphanumeric()
        && characters.all(|character| {
            character.is_alphanumeric() || matches!(character, ' ' | '\'' | '&' | '.' | ',' | '-')
        })
}

pub fn parse_custom_font_ref(value: &str) -> Option<(String, String)> {
    let rest = value.strip_prefix(CUSTOM_FONT_PREFIX)?;
    let (hash, extension) = match rest.split_once('.') {
        Some((hash, extension)) => (hash, extension.to_lowercase()),
        None => (rest, "woff2".to_owned()),
    };
    let valid_hash = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
    let valid_extension = matches!(extension.as_str(), "woff2" | "woff" | "ttf" | "otf");
    (valid_hash && valid_extension).then(|| (hash.to_lowercase(), extension))
}

pub fn font_source(value: &str) -> Option<FontSource> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(font_id) = parse_custom_font_id(trimmed) {
        return Some(FontSource::CustomId { font_id });
    }
    if let Some((hash, extension)) = parse_custom_font_ref(trimmed) {
        return Some(FontSource::Custom { hash, extension });
    }
    let definition = font_by_family(trimmed);
    Some(FontSource::Web {
        family: definition.map_or_else(|| trimmed.to_owned(), |font| font.family.to_owned()),
        weights: definition.map_or_else(
            || DEFAULT_FONT_WEIGHTS.to_vec(),
            |font| font.weights.to_vec(),
        ),
        provider: definition.map_or(FontProvider::Google, |font| font.provider),
    })
}

fn family_parameter(family: &str) -> String {
    url::form_urlencoded::byte_serialize(family.as_bytes())
        .collect::<String>()
        .replace("%20", "+")
}

fn sorted_weights(weights: &[u16]) -> Vec<u16> {
    let mut sorted = weights.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
}

pub fn stylesheet_url(family: &str, weights: &[u16], provider: FontProvider) -> String {
    let weights = sorted_weights(weights);
    match provider {
        FontProvider::Google => {
            let weight_parameter = weights
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(";");
            format!(
                "https://fonts.googleapis.com/css2?family={}:wght@{weight_parameter}&display=swap",
                family_parameter(family)
            )
        }
        FontProvider::Fontshare => {
            let slug = family
                .to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("-");
            let weight_parameter = weights
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            format!("https://api.fontshare.com/v2/css?f[]={slug}@{weight_parameter}&display=swap")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StylesheetFont {
    pub url: String,
    pub weight: Option<u16>,
    pub italic: bool,
}

fn declared_value<'a>(block: &'a str, property: &str) -> Option<&'a str> {
    block
        .split([';', '{', '}'])
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(name, _value)| name.trim().eq_ignore_ascii_case(property))
        .map(|(_name, value)| value.trim())
}

fn loadable_url(block: &str) -> Option<String> {
    block.split("url(").skip(1).find_map(|source| {
        let (raw, rest) = source.split_once(')')?;
        let url = raw.trim().trim_matches(['"', '\'']).trim();
        let declared = rest
            .split([',', ';'])
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let lower_url = url.to_lowercase();
        let path = lower_url.split(['?', '#']).next().unwrap_or_default();
        let is_loadable = declared.contains("truetype")
            || declared.contains("opentype")
            || path.ends_with(".ttf")
            || path.ends_with(".otf");
        if !is_loadable || url.is_empty() {
            return None;
        }
        Some(if let Some(protocol_relative) = url.strip_prefix("//") {
            format!("https://{protocol_relative}")
        } else {
            url.to_owned()
        })
    })
}

pub fn stylesheet_fonts(stylesheet: &str, family: &str) -> Vec<StylesheetFont> {
    let mut fonts: Vec<StylesheetFont> = Vec::new();
    for block in stylesheet.split("@font-face").skip(1) {
        let is_requested = declared_value(block, "font-family").is_some_and(|declared| {
            declared
                .trim_matches(['"', '\''])
                .eq_ignore_ascii_case(family)
        });
        let Some(url) = loadable_url(block).filter(|_url| is_requested) else {
            continue;
        };
        if fonts.iter().any(|font| font.url == url) {
            continue;
        }
        fonts.push(StylesheetFont {
            url,
            weight: declared_value(block, "font-weight").and_then(|weight| weight.parse().ok()),
            italic: declared_value(block, "font-style") == Some("italic"),
        });
    }
    fonts
}

pub fn web_font_family(family: &str) -> String {
    format!("Mutualzz {family}")
}

pub fn custom_font_family(owner_user_id: &str, hash: &str) -> String {
    let hash = hash.get(..16).unwrap_or(hash);
    format!("MutualzzFont-{owner_user_id}-{hash}")
}

pub fn custom_font_id_family(font_id: &str) -> String {
    format!("MutualzzFont-id-{font_id}")
}

pub fn font_family_name(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    let names = face.names();
    let pick = |name_id: u16| {
        names
            .into_iter()
            .filter(|name| name.name_id == name_id && name.is_unicode())
            .find_map(|name| name.to_string())
    };
    pick(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(ttf_parser::name_id::FAMILY))
}

pub fn is_loadable_font_extension(extension: &str) -> bool {
    matches!(extension, "ttf" | "otf" | "woff" | "woff2")
}

pub async fn fetch_public(url: &str) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .user_agent(TRUETYPE_USER_AGENT)
        .build()?;
    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        bail!("font request failed with {}", response.status());
    }
    Ok(response.bytes().await?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_font_family_matches_electron() {
        assert_eq!(
            extract_primary_font_family("'Inter', system-ui, sans-serif").as_deref(),
            Some("Inter")
        );
        assert_eq!(
            extract_primary_font_family("\"Fira Code\", monospace").as_deref(),
            Some("Fira Code")
        );
        assert_eq!(
            extract_primary_font_family("Lobster, cursive").as_deref(),
            Some("Lobster")
        );
        assert_eq!(extract_primary_font_family("  "), None);
    }

    #[test]
    fn font_search_and_name_rules_match_electron() {
        assert_eq!(search_fonts("").len(), FONT_CATALOG.len());
        assert!(
            search_fonts("rubik")
                .iter()
                .any(|font| font.family == "Rubik")
        );
        assert!(is_valid_web_font_family_name("Open Sans"));
        assert!(!is_valid_web_font_family_name("-bad"));
        assert!(!is_valid_web_font_family_name(""));
        assert!(is_custom_font_ref(&format!("font:{}.ttf", "a".repeat(64))));
        assert!(!is_custom_font_ref("font:abc"));
    }

    #[test]
    fn font_id_refs_match_electron() {
        assert!(is_custom_font_ref("font:1234567890123456789"));
        assert_eq!(
            font_source("font:1234567890123456789"),
            Some(FontSource::CustomId {
                font_id: "1234567890123456789".to_owned()
            })
        );
        assert_eq!(
            extract_primary_font_family("font:42").as_deref(),
            Some("font:42")
        );
        assert_eq!(parse_custom_font_id("font:"), None);
        assert_eq!(parse_custom_font_id("font:12345678901234567890"), None);
        assert_eq!(parse_custom_font_id("font:12a"), None);
        assert_eq!(custom_font_id_family("42"), "MutualzzFont-id-42");
    }

    #[test]
    fn catalog_families_resolve_with_providers() {
        assert_eq!(
            font_source("pacifico"),
            Some(FontSource::Web {
                family: "Pacifico".to_owned(),
                weights: vec![400],
                provider: FontProvider::Google
            })
        );
        assert!(matches!(
            font_source("Stardom"),
            Some(FontSource::Web {
                provider: FontProvider::Fontshare,
                ..
            })
        ));
        let hash = "a".repeat(64);
        assert_eq!(
            font_source(&format!("font:{hash}.ttf")),
            Some(FontSource::Custom {
                hash,
                extension: "ttf".to_owned()
            })
        );
        assert_eq!(font_source(""), None);
    }

    #[test]
    fn stylesheet_urls_match_electron() {
        assert_eq!(
            stylesheet_url("Open Sans", &[700, 400, 400], FontProvider::Google),
            "https://fonts.googleapis.com/css2?family=Open+Sans:wght@400;700&display=swap"
        );
        assert_eq!(
            stylesheet_url("Clash Display", &[400, 500], FontProvider::Fontshare),
            "https://api.fontshare.com/v2/css?f[]=clash-display@400,500&display=swap"
        );
    }

    #[test]
    fn only_loadable_sources_of_the_requested_family_are_used() {
        let css = "@font-face { font-family: 'Open Sans'; src: url(https://a/x.woff2) format('woff2'), url('//b/y.ttf') format('truetype'); font-weight: 700; font-style: italic; }\n@font-face { font-family: \"open sans\"; src: url(https://c/z.otf); font-weight: 300 800 }\n@font-face { font-family: 'Other'; src: url(https://d/o.ttf); font-weight: 400; }";
        assert_eq!(
            stylesheet_fonts(css, "Open Sans"),
            [
                StylesheetFont {
                    url: "https://b/y.ttf".to_owned(),
                    weight: Some(700),
                    italic: true,
                },
                StylesheetFont {
                    url: "https://c/z.otf".to_owned(),
                    weight: None,
                    italic: false,
                },
            ]
        );
    }
}
