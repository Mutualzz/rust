const DEFAULT_VERSION: &str = "3-0";
const FALLBACK_LANGUAGE: &str = "en-US";
const DICTIONARY_URL: &str = "https://redirector.gvt1.com/edgedl/chrome/dict/";
const BRITISH_ENGLISH_REGIONS: [&str; 5] = ["au", "ca", "in", "nz", "za"];

const LANGUAGES: [(&str, &str); 59] = [
    ("af", "af-ZA"),
    ("bg", "bg-BG"),
    ("ca", "ca-ES"),
    ("cs", "cs-CZ"),
    ("cy", "cy-GB"),
    ("da", "da-DK"),
    ("de", "de-DE"),
    ("de-DE", "de-DE"),
    ("el", "el-GR"),
    ("en", "en-US"),
    ("en-AU", "en-AU"),
    ("en-CA", "en-CA"),
    ("en-GB", "en-GB"),
    ("en-GB-oxendict", "en-GB-oxendict"),
    ("en-US", "en-US"),
    ("es", "es-ES"),
    ("es-419", "es-ES"),
    ("es-AR", "es-ES"),
    ("es-ES", "es-ES"),
    ("es-MX", "es-ES"),
    ("es-US", "es-ES"),
    ("et", "et-EE"),
    ("fa", "fa-IR"),
    ("fo", "fo-FO"),
    ("fr", "fr-FR"),
    ("fr-FR", "fr-FR"),
    ("gl", "gl"),
    ("he", "he-IL"),
    ("hi", "hi-IN"),
    ("hr", "hr-HR"),
    ("hu", "hu-HU"),
    ("hy", "hy"),
    ("id", "id-ID"),
    ("it", "it-IT"),
    ("it-IT", "it-IT"),
    ("ko", "ko"),
    ("lt", "lt-LT"),
    ("lv", "lv-LV"),
    ("nb", "nb-NO"),
    ("nl", "nl-NL"),
    ("no", "nb-NO"),
    ("pl", "pl-PL"),
    ("pt", "pt-BR"),
    ("pt-BR", "pt-BR"),
    ("pt-PT", "pt-PT"),
    ("ro", "ro-RO"),
    ("ru", "ru-RU"),
    ("sh", "sh"),
    ("sk", "sk-SK"),
    ("sl", "sl-SI"),
    ("sq", "sq"),
    ("sr", "sr"),
    ("sv", "sv-SE"),
    ("ta", "ta-IN"),
    ("tg", "tg-TG"),
    ("tr", "tr-TR"),
    ("uk", "uk-UA"),
    ("vi", "vi-VN"),
    ("vi-VN", "vi-VN"),
];

const SPECIAL_VERSIONS: [(&str, &str); 14] = [
    ("cy-GB", "1-0"),
    ("en-AU", "10-1"),
    ("en-CA", "10-1"),
    ("en-GB", "10-1"),
    ("en-GB-oxendict", "10-1"),
    ("en-US", "10-1"),
    ("fa-IR", "9-0"),
    ("gl", "1-0"),
    ("hy", "1-0"),
    ("sh", "4-0"),
    ("sr", "4-0"),
    ("tg-TG", "5-0"),
    ("tr-TR", "4-0"),
    ("uk-UA", "5-0"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dictionary {
    pub region: &'static str,
}

impl Dictionary {
    pub fn file_name(self) -> String {
        let version = SPECIAL_VERSIONS
            .iter()
            .find(|(region, _version)| *region == self.region)
            .map_or(DEFAULT_VERSION, |(_region, version)| version);
        format!("{}-{version}.bdic", self.region)
    }

    pub fn url(self) -> String {
        format!("{DICTIONARY_URL}{}", self.file_name().to_lowercase())
    }

    pub fn contains_letter(self, character: char) -> bool {
        let language = self.region.split('-').next().unwrap_or_default();
        let code = u32::from(character);
        match language {
            "bg" | "ru" | "sr" | "tg" | "uk" => matches!(code, 0x0400..=0x052F),
            "el" => matches!(code, 0x0370..=0x03FF | 0x1F00..=0x1FFF),
            "he" => matches!(code, 0x0590..=0x05FF),
            "fa" => matches!(code, 0x0600..=0x06FF | 0x0750..=0x077F),
            "hi" => matches!(code, 0x0900..=0x097F),
            "hy" => matches!(code, 0x0530..=0x058F),
            "ko" => matches!(code, 0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7A3),
            "ta" => matches!(code, 0x0B80..=0x0BFF),
            _ => matches!(
                code,
                0x0041..=0x005A
                    | 0x0061..=0x007A
                    | 0x00AA
                    | 0x00BA
                    | 0x00C0..=0x00D6
                    | 0x00D8..=0x00F6
                    | 0x00F8..=0x024F
                    | 0x0300..=0x036F
                    | 0x1E00..=0x1EFF
            ),
        }
    }
}

fn find(language: &str) -> Option<Dictionary> {
    LANGUAGES
        .iter()
        .find(|(candidate, _region)| candidate.eq_ignore_ascii_case(language))
        .map(|(_candidate, region)| Dictionary { region })
}

pub fn dictionary_for(locale: Option<&str>) -> Dictionary {
    let locale = locale.unwrap_or(FALLBACK_LANGUAGE).replace('_', "-");
    let locale = locale.split(['.', '@']).next().unwrap_or_default();
    let mut parts = locale.split('-');
    let language = parts.next().unwrap_or_default().to_lowercase();
    let region = parts.next().unwrap_or_default().to_lowercase();
    let requested = match (language.as_str(), region.as_str()) {
        ("en", "us" | "") => "en-US".to_owned(),
        ("en", "gb") => "en-GB".to_owned(),
        ("en", region) if BRITISH_ENGLISH_REGIONS.contains(&region) => "en-GB".to_owned(),
        ("en", _) => FALLBACK_LANGUAGE.to_owned(),
        ("es", "es" | "") => "es".to_owned(),
        ("es", _) => "es-419".to_owned(),
        ("pt", "pt") => "pt-PT".to_owned(),
        _ => language,
    };
    find(&requested).unwrap_or(Dictionary {
        region: FALLBACK_LANGUAGE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_locales_choose_chromium_dictionaries() {
        let region = |locale: &str| dictionary_for(Some(locale)).region;
        assert_eq!(region("en_US"), "en-US");
        assert_eq!(region("en_GB.UTF-8"), "en-GB");
        assert_eq!(region("en_AU"), "en-GB");
        assert_eq!(region("de_AT"), "de-DE");
        assert_eq!(region("es_MX"), "es-ES");
        assert_eq!(region("pt_PT"), "pt-PT");
        assert_eq!(region("pt_BR"), "pt-BR");
        assert_eq!(region("sr_RS@latin"), "sr");
        assert_eq!(region("ja_JP"), "en-US");
        assert_eq!(region("C"), "en-US");
        assert_eq!(dictionary_for(None).region, "en-US");
    }

    #[test]
    fn dictionaries_use_chromium_file_versions() {
        let english = dictionary_for(Some("en_US"));
        assert_eq!(english.file_name(), "en-US-10-1.bdic");
        assert_eq!(
            english.url(),
            "https://redirector.gvt1.com/edgedl/chrome/dict/en-us-10-1.bdic"
        );
        assert_eq!(dictionary_for(Some("de_DE")).file_name(), "de-DE-3-0.bdic");
    }

    #[test]
    fn letters_belong_to_the_dictionary_script() {
        assert!(dictionary_for(Some("en_US")).contains_letter('é'));
        assert!(!dictionary_for(Some("en_US")).contains_letter('ж'));
        assert!(dictionary_for(Some("ru_RU")).contains_letter('ж'));
        assert!(!dictionary_for(Some("ru_RU")).contains_letter('a'));
    }
}
