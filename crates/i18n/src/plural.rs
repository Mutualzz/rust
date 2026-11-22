#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Zero => "_zero",
            Self::One => "_one",
            Self::Two => "_two",
            Self::Few => "_few",
            Self::Many => "_many",
            Self::Other => "_other",
        }
    }
}

const MILLION: u64 = 1_000_000;

fn slavic_few(count: u64) -> bool {
    (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100))
}

fn romance_many(count: u64) -> bool {
    count != 0 && count.is_multiple_of(MILLION)
}

pub fn plural_category(locale: &str, count: i64) -> PluralCategory {
    let count = count.unsigned_abs();
    let language = locale.split('-').next().unwrap_or(locale);
    match language {
        "ja" | "ko" | "zh" => PluralCategory::Other,
        "fr" | "pt" => {
            if count <= 1 {
                PluralCategory::One
            } else if romance_many(count) {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "es" | "it" => {
            if count == 1 {
                PluralCategory::One
            } else if romance_many(count) {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "ru" | "uk" => {
            if count % 10 == 1 && count % 100 != 11 {
                PluralCategory::One
            } else if slavic_few(count) {
                PluralCategory::Few
            } else {
                PluralCategory::Many
            }
        }
        "pl" => {
            if count == 1 {
                PluralCategory::One
            } else if slavic_few(count) {
                PluralCategory::Few
            } else {
                PluralCategory::Many
            }
        }
        "ar" => match count {
            0 => PluralCategory::Zero,
            1 => PluralCategory::One,
            2 => PluralCategory::Two,
            _ if (3..=10).contains(&(count % 100)) => PluralCategory::Few,
            _ if (11..=99).contains(&(count % 100)) => PluralCategory::Many,
            _ => PluralCategory::Other,
        },
        _ => {
            if count == 1 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PluralCategory::*;
    use super::plural_category;

    #[test]
    fn matches_cldr_integer_rules() {
        assert_eq!(plural_category("en", 1), One);
        assert_eq!(plural_category("en", 0), Other);
        assert_eq!(plural_category("en", -1), One);
        assert_eq!(plural_category("fr", 0), One);
        assert_eq!(plural_category("pt-BR", 1), One);
        assert_eq!(plural_category("es", 0), Other);
        assert_eq!(plural_category("es", 2_000_000), Many);
        assert_eq!(plural_category("it", 1_000_001), Other);
        assert_eq!(plural_category("ja", 1), Other);
        assert_eq!(plural_category("zh-TW", 1), Other);
        assert_eq!(plural_category("ru", 21), One);
        assert_eq!(plural_category("ru", 11), Many);
        assert_eq!(plural_category("uk", 22), Few);
        assert_eq!(plural_category("ru", 12), Many);
        assert_eq!(plural_category("pl", 1), One);
        assert_eq!(plural_category("pl", 21), Many);
        assert_eq!(plural_category("pl", 24), Few);
        assert_eq!(plural_category("ar", 0), Zero);
        assert_eq!(plural_category("ar", 2), Two);
        assert_eq!(plural_category("ar", 105), Few);
        assert_eq!(plural_category("ar", 111), Many);
        assert_eq!(plural_category("ar", 100), Other);
        assert_eq!(plural_category("tr", 1), One);
    }
}
