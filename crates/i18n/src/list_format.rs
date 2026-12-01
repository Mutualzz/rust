use icu_list::ListFormatter;
use icu_list::options::{ListFormatterOptions, ListLength};
use icu_locale_core::Locale;

pub fn conjunction_list_for(locale: &str, items: &[String]) -> String {
    let formatter = Locale::try_from_str(locale).ok().and_then(|parsed_locale| {
        ListFormatter::try_new_and(
            (&parsed_locale).into(),
            ListFormatterOptions::default().with_length(ListLength::Wide),
        )
        .ok()
    });
    match formatter {
        Some(formatter) => formatter.format_to_string(items.iter()),
        None => items.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn english_matches_intl_list_format() {
        assert_eq!(conjunction_list_for("en", &names(&["Ann"])), "Ann");
        assert_eq!(
            conjunction_list_for("en", &names(&["Ann", "Bo"])),
            "Ann and Bo"
        );
        assert_eq!(
            conjunction_list_for("en", &names(&["Ann", "Bo", "Cy"])),
            "Ann, Bo, and Cy"
        );
    }

    #[test]
    fn other_locales_use_their_own_conjunction() {
        assert_eq!(
            conjunction_list_for("es", &names(&["Ana", "Bo", "Cy"])),
            "Ana, Bo y Cy"
        );
        assert_eq!(
            conjunction_list_for("de", &names(&["Ana", "Bo", "Cy"])),
            "Ana, Bo und Cy"
        );
    }

    #[test]
    fn region_locales_parse() {
        assert_eq!(
            conjunction_list_for("pt-BR", &names(&["Ana", "Bo"])),
            "Ana e Bo"
        );
    }
}
