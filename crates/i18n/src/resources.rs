use crate::catalog::SUPPORTED_LOCALES;

pub const DEFAULT_LOCALE: &str = "en";

const LANGUAGE_FALLBACKS: [(&str, &str); 2] = [("pt", "pt-BR"), ("zh", "zh-CN")];

const TAG_FALLBACKS: [(&str, &str); 4] = [
    ("zh-hans", "zh-CN"),
    ("zh-hant", "zh-TW"),
    ("zh-hk", "zh-TW"),
    ("zh-mo", "zh-TW"),
];

pub fn resolve_locale(language_tag: Option<&str>) -> &'static str {
    let Some(language_tag) = language_tag.filter(|tag| !tag.is_empty()) else {
        return DEFAULT_LOCALE;
    };
    let lower = language_tag.replace('_', "-").to_lowercase();

    if let Some(exact) = SUPPORTED_LOCALES
        .iter()
        .find(|locale| locale.to_lowercase() == lower)
    {
        return exact;
    }
    if let Some((_tag, locale)) = TAG_FALLBACKS.iter().find(|(tag, _locale)| *tag == lower) {
        return locale;
    }
    let language = lower.split('-').next().unwrap_or(&lower);
    if let Some(language_match) = SUPPORTED_LOCALES.iter().find(|locale| **locale == language) {
        return language_match;
    }
    if let Some((_language, locale)) = LANGUAGE_FALLBACKS
        .iter()
        .find(|(fallback_language, _locale)| *fallback_language == language)
    {
        return locale;
    }
    DEFAULT_LOCALE
}

pub fn is_supported_locale(locale: &str) -> bool {
    SUPPORTED_LOCALES.contains(&locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_like_the_typescript_package() {
        assert_eq!(resolve_locale(None), "en");
        assert_eq!(resolve_locale(Some("")), "en");
        assert_eq!(resolve_locale(Some("pt_br")), "pt-BR");
        assert_eq!(resolve_locale(Some("ZH-cn")), "zh-CN");
        assert_eq!(resolve_locale(Some("zh-Hant")), "zh-TW");
        assert_eq!(resolve_locale(Some("zh-HK")), "zh-TW");
        assert_eq!(resolve_locale(Some("es-MX")), "es");
        assert_eq!(resolve_locale(Some("pt-PT")), "pt-BR");
        assert_eq!(resolve_locale(Some("zh-SG")), "zh-CN");
        assert_eq!(resolve_locale(Some("en-GB")), "en");
        assert_eq!(resolve_locale(Some("xx-YY")), "en");
    }
}
