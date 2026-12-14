use std::collections::HashSet;

use mutualzz_protocol::{SpaceLink, SpaceTrait};

use crate::profile::link::{ProfileLinkKind, format_profile_url_label, resolve_profile_url};

pub const SPACE_TRAIT_LIMIT: usize = 10;
pub const SPACE_TRAIT_MAX_LENGTH: usize = 24;
pub const SPACE_GAME_LIMIT: usize = 25;
pub const SPACE_LINK_LIMIT: usize = 10;

pub const DEFAULT_BANNER_ASPECT_RATIO: f32 = 16.0 / 9.0;
pub const WIDEST_BANNER_ASPECT_RATIO: f32 = 4.0;
pub const COLOR_BANNER_ASPECT_RATIO: f32 = 17.0 / 6.0;

pub const SPACE_LOCALE_NAMES: [(&str, &str); 47] = [
    ("ar", "العربية"),
    ("az", "Azərbaycanca"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("et", "Eesti"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fil", "Filipino"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("hy", "Հայերեն"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ka", "ქართული"),
    ("kk", "Қазақ тілі"),
    ("ko", "한국어"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("ms", "Bahasa Melayu"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sk", "Slovenčina"),
    ("sl", "Slovenščina"),
    ("sr", "Српски"),
    ("sv", "Svenska"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("ur", "اردو"),
    ("vi", "Tiếng Việt"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
];

pub fn space_language_options(current: Option<&str>) -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = SPACE_LOCALE_NAMES
        .iter()
        .map(|(code, name)| ((*code).to_owned(), (*name).to_owned()))
        .collect();
    if let Some(current) = current
        && !SPACE_LOCALE_NAMES
            .iter()
            .any(|(code, _name)| *code == current)
    {
        options.push((current.to_owned(), current.to_owned()));
    }
    options.sort_by_key(|(_code, name)| name.to_lowercase());
    options
}

pub fn banner_aspect_ratio(width: f32, height: f32) -> Option<f32> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some((width / height).clamp(DEFAULT_BANNER_ASPECT_RATIO, WIDEST_BANNER_ASPECT_RATIO))
}

pub fn duplicate_trait_texts<'trait_text>(
    texts: impl IntoIterator<Item = &'trait_text str>,
) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut duplicates = HashSet::new();
    for text in texts {
        let key = text.trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        if !seen.insert(key.clone()) {
            duplicates.insert(key);
        }
    }
    duplicates
}

pub fn is_duplicate_trait(duplicates: &HashSet<String>, text: &str) -> bool {
    duplicates.contains(&text.trim().to_lowercase())
}

pub fn cleaned_traits(traits: &[SpaceTrait]) -> Vec<SpaceTrait> {
    traits
        .iter()
        .map(|space_trait| SpaceTrait {
            text: space_trait.text.trim().to_owned(),
            emoji: space_trait.emoji.clone(),
        })
        .filter(|space_trait| !space_trait.text.is_empty())
        .collect()
}

pub fn cleaned_links(urls: &[String]) -> Vec<SpaceLink> {
    urls.iter()
        .map(|url| url.trim())
        .filter(|url| !url.is_empty())
        .map(|url| SpaceLink {
            url: url.to_owned(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceLinkDisplay {
    pub url: String,
    pub kind: ProfileLinkKind,
    pub label: String,
}

pub fn is_https_link(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| parsed.scheme() == "https")
}

pub fn space_link_display(url: &str) -> Option<SpaceLinkDisplay> {
    if !is_https_link(url) {
        return None;
    }
    let resolved = resolve_profile_url(url)?;
    let label = if resolved.kind == ProfileLinkKind::Website {
        resolved.hostname.clone()
    } else {
        format_profile_url_label(&resolved)
    };
    Some(SpaceLinkDisplay {
        url: url.to_owned(),
        kind: resolved.kind,
        label,
    })
}

pub fn space_link_displays(links: &[SpaceLink]) -> Vec<SpaceLinkDisplay> {
    links
        .iter()
        .filter_map(|link| space_link_display(link.url.trim()))
        .collect()
}

pub fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_ratio_is_clamped_between_16_9_and_4_1() {
        assert_eq!(banner_aspect_ratio(0.0, 10.0), None);
        assert_eq!(
            banner_aspect_ratio(100.0, 100.0),
            Some(DEFAULT_BANNER_ASPECT_RATIO)
        );
        assert_eq!(banner_aspect_ratio(1000.0, 100.0), Some(4.0));
        assert_eq!(banner_aspect_ratio(300.0, 100.0), Some(3.0));
    }

    #[test]
    fn duplicates_ignore_case_and_spacing() {
        let duplicates = duplicate_trait_texts(["Chill", " chill ", "Music", ""]);
        assert_eq!(duplicates.len(), 1);
        assert!(is_duplicate_trait(&duplicates, "CHILL"));
        assert!(!is_duplicate_trait(&duplicates, "music"));
    }

    #[test]
    fn cleaning_trims_and_drops_empty_entries() {
        let traits = cleaned_traits(&[
            SpaceTrait {
                text: "  Art ".to_owned(),
                emoji: None,
            },
            SpaceTrait {
                text: "   ".to_owned(),
                emoji: None,
            },
        ]);
        assert_eq!(traits.len(), 1);
        assert_eq!(traits[0].text, "Art");
        let links = cleaned_links(&[" https://a.com ".to_owned(), String::new()]);
        assert_eq!(
            links,
            vec![SpaceLink {
                url: "https://a.com".to_owned()
            }]
        );
    }

    #[test]
    fn links_need_https_and_websites_show_the_hostname() {
        assert_eq!(space_link_display("http://example.com"), None);
        assert_eq!(space_link_display("example.com"), None);
        let website = space_link_display("https://www.example.com/about").unwrap();
        assert_eq!(website.kind, ProfileLinkKind::Website);
        assert_eq!(website.label, "example.com");
        let github = space_link_display("https://github.com/mutualzz").unwrap();
        assert_eq!(github.kind, ProfileLinkKind::Github);
    }

    #[test]
    fn unknown_saved_languages_stay_in_the_list() {
        assert_eq!(space_language_options(None).len(), 47);
        let options = space_language_options(Some("eo"));
        assert!(
            options
                .iter()
                .any(|(code, name)| code == "eo" && name == "eo")
        );
    }

    #[test]
    fn hex_colors_need_six_digits() {
        assert!(is_hex_color("#a1B2c3"));
        assert!(!is_hex_color("#abc"));
        assert!(!is_hex_color("a1b2c3f"));
    }
}
