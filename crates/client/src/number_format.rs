struct NumberStyle {
    group: &'static str,
    decimal: &'static str,
    min_grouping: usize,
    minus: &'static str,
    percent: &'static str,
}

const NBSP: &str = "\u{a0}";
const NARROW_NBSP: &str = "\u{202f}";

fn number_style(locale: &str) -> NumberStyle {
    let style = |group, decimal, min_grouping, minus, percent| NumberStyle {
        group,
        decimal,
        min_grouping,
        minus,
        percent,
    };
    match locale {
        "de" | "nl" | "pt-BR" => style(
            ".",
            ",",
            1,
            "-",
            if locale == "de" { "{}\u{a0}%" } else { "{}%" },
        ),
        "es" => style(".", ",", 2, "-", "{}\u{a0}%"),
        "it" => style(".", ",", 2, "-", "{}%"),
        "tr" => style(".", ",", 1, "-", "%{}"),
        "fr" => style(NARROW_NBSP, ",", 1, "-", "{}\u{a0}%"),
        "pl" => style(NBSP, ",", 2, "-", "{}%"),
        "ru" => style(NBSP, ",", 1, "-", "{}\u{a0}%"),
        "sv" => style(NBSP, ",", 1, "\u{2212}", "{}\u{a0}%"),
        "uk" => style(NBSP, ",", 1, "-", "{}%"),
        "ar" => style(",", ".", 1, "\u{200e}-", "{}\u{200e}%\u{200e}"),
        _ => style(",", ".", 1, "-", "{}%"),
    }
}

fn group_digits(digits: &str, style: &NumberStyle) -> String {
    if digits.len() < 4 || digits.len() < 3 + style.min_grouping {
        return digits.to_owned();
    }
    let mut grouped = String::new();
    let lead = digits.len() % 3;
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (index + 3 - lead).is_multiple_of(3) {
            grouped.push_str(style.group);
        }
        grouped.push(digit);
    }
    grouped
}

fn format_with(value: f64, fraction_digits: u32, style: &NumberStyle) -> String {
    let scale = 10f64.powi(fraction_digits as i32);
    let scaled = (value.abs() * scale).round();
    let whole = (scaled / scale).trunc() as u64;
    let fraction = (scaled - whole as f64 * scale).round() as u64;
    let mut text = group_digits(&whole.to_string(), style);
    if fraction > 0 {
        text.push_str(style.decimal);
        text.push_str(
            format!("{fraction:0width$}", width = fraction_digits as usize).trim_end_matches('0'),
        );
    }
    if value < 0.0 && scaled > 0.0 {
        format!("{}{text}", style.minus)
    } else {
        text
    }
}

pub fn format_number(value: f64, locale: &str) -> String {
    format_with(value, 1, &number_style(locale))
}

pub fn format_percent(fraction: f64, locale: &str) -> String {
    let style = number_style(locale);
    style
        .percent
        .replace("{}", &format_with(fraction * 100.0, 0, &style))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_intl_number_format() {
        let cases = [
            ("en", ["1,234.5", "12,345", "-3"]),
            ("de", ["1.234,5", "12.345", "-3"]),
            ("es", ["1234,5", "12.345", "-3"]),
            ("fr", ["1\u{202f}234,5", "12\u{202f}345", "-3"]),
            ("it", ["1234,5", "12.345", "-3"]),
            ("ja", ["1,234.5", "12,345", "-3"]),
            ("nl", ["1.234,5", "12.345", "-3"]),
            ("pl", ["1234,5", "12\u{a0}345", "-3"]),
            ("pt-BR", ["1.234,5", "12.345", "-3"]),
            ("ru", ["1\u{a0}234,5", "12\u{a0}345", "-3"]),
            ("sv", ["1\u{a0}234,5", "12\u{a0}345", "\u{2212}3"]),
            ("tr", ["1.234,5", "12.345", "-3"]),
            ("uk", ["1\u{a0}234,5", "12\u{a0}345", "-3"]),
            ("ar", ["1,234.5", "12,345", "\u{200e}-3"]),
        ];
        for (locale, [decimal, grouped, negative]) in cases {
            assert_eq!(format_number(1234.5, locale), decimal, "{locale}");
            assert_eq!(format_number(12345.0, locale), grouped, "{locale}");
            assert_eq!(format_number(-3.0, locale), negative, "{locale}");
        }
        assert_eq!(format_number(0.0, "en"), "0");
        assert_eq!(format_number(1234567.0, "en"), "1,234,567");
    }

    #[test]
    fn percents_match_intl_number_format() {
        assert_eq!(format_percent(0.25, "en"), "25%");
        assert_eq!(format_percent(0.25, "de"), "25\u{a0}%");
        assert_eq!(format_percent(0.25, "tr"), "%25");
        assert_eq!(format_percent(0.25, "ar"), "25\u{200e}%\u{200e}");
        assert_eq!(format_percent(0.666, "en"), "67%");
    }
}
