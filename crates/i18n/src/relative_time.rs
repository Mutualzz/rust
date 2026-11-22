use crate::locale_data_types::{RelativeStrings, locale_data};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeUnit {
    Seconds,
    Minute,
    Minutes,
    Hour,
    Hours,
    Day,
    Days,
    Month,
    Months,
    Year,
    Years,
}

impl RelativeUnit {
    fn template(self, strings: &RelativeStrings) -> Option<&'static str> {
        match self {
            Self::Seconds => strings.seconds,
            Self::Minute => strings.minute,
            Self::Minutes => strings.minutes,
            Self::Hour => strings.hour,
            Self::Hours => strings.hours,
            Self::Day => strings.day,
            Self::Days => strings.days,
            Self::Month => strings.month,
            Self::Months => strings.months,
            Self::Year => strings.year,
            Self::Years => strings.years,
        }
    }
}

fn polish_plural(number: i64) -> bool {
    number % 10 < 5 && number % 10 > 1 && (number / 10) % 10 != 1
}

fn slavic_plural(forms: [&str; 3], number: i64) -> &str {
    if number % 10 == 1 && number % 100 != 11 {
        forms[0]
    } else if (2..=4).contains(&(number % 10)) && (number % 100 < 10 || number % 100 >= 20) {
        forms[1]
    } else {
        forms[2]
    }
}

fn german(unit: RelativeUnit) -> &'static str {
    match unit {
        RelativeUnit::Seconds => "ein paar Sekunden",
        RelativeUnit::Minute => "einer Minute",
        RelativeUnit::Minutes => "%d Minuten",
        RelativeUnit::Hour => "einer Stunde",
        RelativeUnit::Hours => "%d Stunden",
        RelativeUnit::Day => "einem Tag",
        RelativeUnit::Days => "%d Tagen",
        RelativeUnit::Month => "einem Monat",
        RelativeUnit::Months => "%d Monaten",
        RelativeUnit::Year => "einem Jahr",
        RelativeUnit::Years => "%d Jahren",
    }
}

fn polish(unit: RelativeUnit, number: i64) -> Option<String> {
    let plural = polish_plural(number);
    let counted = |few: &str, many: &str| format!("{number} {}", if plural { few } else { many });
    Some(match unit {
        RelativeUnit::Minute => "minutę".to_owned(),
        RelativeUnit::Minutes => counted("minuty", "minut"),
        RelativeUnit::Hour => "godzinę".to_owned(),
        RelativeUnit::Hours => counted("godziny", "godzin"),
        RelativeUnit::Months => counted("miesiące", "miesięcy"),
        RelativeUnit::Years => counted("lata", "lat"),
        _ => return None,
    })
}

fn russian(unit: RelativeUnit, number: i64) -> Option<String> {
    let forms = match unit {
        RelativeUnit::Minute => return Some("минуту".to_owned()),
        RelativeUnit::Minutes => ["минуту", "минуты", "минут"],
        RelativeUnit::Hours => ["час", "часа", "часов"],
        RelativeUnit::Days => ["день", "дня", "дней"],
        RelativeUnit::Months => ["месяц", "месяца", "месяцев"],
        RelativeUnit::Years => ["год", "года", "лет"],
        _ => return None,
    };
    Some(format!("{number} {}", slavic_plural(forms, number)))
}

fn ukrainian(unit: RelativeUnit, number: i64) -> Option<String> {
    let forms = match unit {
        RelativeUnit::Minute => return Some("хвилину".to_owned()),
        RelativeUnit::Hour => return Some("годину".to_owned()),
        RelativeUnit::Minutes => ["хвилину", "хвилини", "хвилин"],
        RelativeUnit::Hours => ["годину", "години", "годин"],
        RelativeUnit::Days => ["день", "дні", "днів"],
        RelativeUnit::Months => ["місяць", "місяці", "місяців"],
        RelativeUnit::Years => ["рік", "роки", "років"],
        _ => return None,
    };
    Some(format!("{number} {}", slavic_plural(forms, number)))
}

fn unit_text(locale: &str, unit: RelativeUnit, number: i64) -> String {
    let special = match locale {
        "de" => Some(german(unit).replacen("%d", &number.to_string(), 1)),
        "pl" => polish(unit, number),
        "ru" => russian(unit, number),
        "uk" => ukrainian(unit, number),
        _ => None,
    };
    special.unwrap_or_else(|| {
        let strings = &locale_data(locale).relative;
        let template = unit
            .template(strings)
            .or_else(|| unit.template(&locale_data("en").relative))
            .unwrap_or_default();
        template.replacen("%d", &number.to_string(), 1)
    })
}

pub fn relative_time_text(locale: &str, unit: RelativeUnit, number: i64, future: bool) -> String {
    let text = unit_text(locale, unit, number);
    let strings = &locale_data(locale).relative;
    let wrapper = if future { strings.future } else { strings.past }.unwrap_or(if future {
        "in %s"
    } else {
        "%s ago"
    });
    wrapper.replacen("%s", &text, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_matches_the_plugin_defaults() {
        assert_eq!(
            relative_time_text("en", RelativeUnit::Seconds, 10, false),
            "a few seconds ago"
        );
        assert_eq!(
            relative_time_text("en", RelativeUnit::Hours, 3, false),
            "3 hours ago"
        );
        assert_eq!(
            relative_time_text("en", RelativeUnit::Days, 4, true),
            "in 4 days"
        );
    }

    #[test]
    fn locales_with_rules_pick_the_right_forms() {
        assert_eq!(
            relative_time_text("de", RelativeUnit::Days, 3, false),
            "vor 3 Tagen"
        );
        assert_eq!(
            relative_time_text("de", RelativeUnit::Hour, 1, true),
            "in einer Stunde"
        );
        assert_eq!(
            relative_time_text("pl", RelativeUnit::Minutes, 3, false),
            "3 minuty temu"
        );
        assert_eq!(
            relative_time_text("pl", RelativeUnit::Minutes, 12, false),
            "12 minut temu"
        );
        assert_eq!(
            relative_time_text("ru", RelativeUnit::Days, 21, false),
            "21 день назад"
        );
        assert_eq!(
            relative_time_text("ru", RelativeUnit::Days, 3, false),
            "3 дня назад"
        );
        assert_eq!(
            relative_time_text("ru", RelativeUnit::Days, 11, false),
            "11 дней назад"
        );
        assert_eq!(
            relative_time_text("uk", RelativeUnit::Hour, 1, false),
            "годину тому"
        );
        assert_eq!(
            relative_time_text("fr", RelativeUnit::Months, 2, false),
            "il y a 2 mois"
        );
        assert_eq!(
            relative_time_text("it", RelativeUnit::Hour, 1, false),
            "un'ora fa"
        );
    }
}
