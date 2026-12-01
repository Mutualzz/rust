use std::sync::LazyLock;

use regex::Regex;

pub static TIMESTAMP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<t:(-?[0-9]{1,13})(?::([tTdDfFR]))?>").expect("valid regex"));

const MAX_TIMESTAMP_SECONDS: i64 = 8_640_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampStyle {
    ShortTime,
    MediumTime,
    ShortDate,
    LongDate,
    LongDateTime,
    FullDateTime,
    Relative,
}

impl TimestampStyle {
    pub fn from_letter(letter: &str) -> Option<Self> {
        Some(match letter {
            "t" => Self::ShortTime,
            "T" => Self::MediumTime,
            "d" => Self::ShortDate,
            "D" => Self::LongDate,
            "f" => Self::LongDateTime,
            "F" => Self::FullDateTime,
            "R" => Self::Relative,
            _ => return None,
        })
    }

    pub fn letter(self) -> &'static str {
        match self {
            Self::ShortTime => "t",
            Self::MediumTime => "T",
            Self::ShortDate => "d",
            Self::LongDate => "D",
            Self::LongDateTime => "f",
            Self::FullDateTime => "F",
            Self::Relative => "R",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedTimestamp {
    pub seconds: i64,
    pub style: TimestampStyle,
}

impl ParsedTimestamp {
    pub fn raw(self) -> String {
        format!("<t:{}:{}>", self.seconds, self.style.letter())
    }
}

pub fn parse_timestamp(raw: &str) -> Option<ParsedTimestamp> {
    let captures = TIMESTAMP_RE.captures(raw)?;
    if captures.get(0)?.range() != (0..raw.len()) {
        return None;
    }
    let seconds: i64 = captures.get(1)?.as_str().parse().ok()?;
    if seconds.abs() > MAX_TIMESTAMP_SECONDS {
        return None;
    }
    let style = match captures.get(2) {
        Some(letter) => TimestampStyle::from_letter(letter.as_str())?,
        None => TimestampStyle::LongDateTime,
    };
    Some(ParsedTimestamp { seconds, style })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_styles_and_rejects_out_of_range_values() {
        assert_eq!(
            parse_timestamp("<t:1700000000>"),
            Some(ParsedTimestamp {
                seconds: 1_700_000_000,
                style: TimestampStyle::LongDateTime
            })
        );
        assert_eq!(
            parse_timestamp("<t:-5:R>").map(|timestamp| timestamp.style),
            Some(TimestampStyle::Relative)
        );
        assert_eq!(parse_timestamp("<t:9999999999999>"), None);
        assert_eq!(parse_timestamp("<t:1:x>"), None);
        assert_eq!(parse_timestamp("a <t:1>"), None);
    }
}
