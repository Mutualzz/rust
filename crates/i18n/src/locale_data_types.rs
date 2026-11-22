use crate::locale_data::LOCALES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MonthFormatRule {
    Never,
    DayBeforeMonth,
    DayBeforeMonthSlavic,
}

pub(crate) struct RelativeStrings {
    pub future: Option<&'static str>,
    pub past: Option<&'static str>,
    pub seconds: Option<&'static str>,
    pub minute: Option<&'static str>,
    pub minutes: Option<&'static str>,
    pub hour: Option<&'static str>,
    pub hours: Option<&'static str>,
    pub day: Option<&'static str>,
    pub days: Option<&'static str>,
    pub month: Option<&'static str>,
    pub months: Option<&'static str>,
    pub year: Option<&'static str>,
    pub years: Option<&'static str>,
}

pub(crate) struct LocaleData {
    pub weekdays: [&'static str; 7],
    pub weekdays_short: [&'static str; 7],
    pub months: [&'static str; 12],
    pub months_format: Option<[&'static str; 12]>,
    pub months_short: [&'static str; 12],
    pub months_short_format: Option<[&'static str; 12]>,
    pub month_format_rule: MonthFormatRule,
    pub relative: RelativeStrings,
}

pub(crate) fn locale_data(locale: &str) -> &'static LocaleData {
    LOCALES
        .iter()
        .find(|(name, _data)| *name == locale)
        .or_else(|| LOCALES.first())
        .map(|(_name, data)| data)
        .expect("locale table is never empty")
}

fn day_before_month_slavic(format: &[char]) -> bool {
    (0..format.len()).any(|start| {
        if format[start] != 'D' {
            return false;
        }
        let mut index = start + 1;
        if matches!(format.get(index), Some('o' | 'D')) {
            index += 1;
        }
        let mut separators = 0;
        loop {
            match format.get(index) {
                Some(character) if character.is_whitespace() => {
                    index += 1;
                    separators += 1;
                }
                Some('[') => {
                    let Some(length) = format[index + 1..]
                        .iter()
                        .position(|character| *character == ']')
                    else {
                        break;
                    };
                    if format[index + 1..index + 1 + length].contains(&'[') {
                        break;
                    }
                    index += length + 2;
                    separators += 1;
                }
                _ => break,
            }
        }
        separators > 0 && format[index..].starts_with(&['M', 'M', 'M'])
    })
}

impl MonthFormatRule {
    pub(crate) fn uses_format_case(self, format: &[char]) -> bool {
        match self {
            Self::Never => false,
            Self::DayBeforeMonth => format
                .windows(6)
                .any(|window| window == ['D', ' ', 'M', 'M', 'M', 'M']),
            Self::DayBeforeMonthSlavic => day_before_month_slavic(format),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn month_case_rules_match_the_dayjs_regexes() {
        let polish = MonthFormatRule::DayBeforeMonth;
        assert!(polish.uses_format_case(&chars("D MMMM YYYY")));
        assert!(!polish.uses_format_case(&chars("MMMM D, YYYY")));
        let slavic = MonthFormatRule::DayBeforeMonthSlavic;
        assert!(slavic.uses_format_case(&chars("D MMMM YYYY")));
        assert!(slavic.uses_format_case(&chars("DD [of] MMM")));
        assert!(!slavic.uses_format_case(&chars("MMMM D, YYYY")));
        assert!(!slavic.uses_format_case(&chars("DMMMM")));
    }
}
