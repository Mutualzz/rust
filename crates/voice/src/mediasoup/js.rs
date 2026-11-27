use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::sdp_transform::string_of;

static MIME_TYPE_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(audio|video)/(.+)").expect("valid mime type regex"));

pub(crate) fn mime_type_parts(mime_type: &str) -> Option<(String, String)> {
    let captures = MIME_TYPE_REGEX.captures(mime_type)?;
    Some((captures[1].to_owned(), captures[2].to_owned()))
}

pub(crate) fn is_rtx_mime_type(mime_type: &str) -> bool {
    let lowered = mime_type.to_lowercase();
    lowered.len() > "/rtx".len() && lowered.ends_with("/rtx") && !lowered.contains('\n')
}

pub(crate) fn is_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|float| float != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

pub(crate) fn defined(value: Option<&Value>) -> Option<&Value> {
    value.filter(|inner| !inner.is_null())
}

pub(crate) fn strict_equals(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (defined(left), defined(right)) {
        (None, None) => true,
        (Some(Value::Number(left_number)), Some(Value::Number(right_number))) => {
            left_number.as_f64() == right_number.as_f64()
        }
        (Some(left_value), Some(right_value)) => left_value == right_value,
        _ => false,
    }
}

pub(crate) fn number_equals(value: Option<&Value>, number: f64) -> bool {
    matches!(value, Some(Value::Number(inner)) if inner.as_f64() == Some(number))
}

pub(crate) fn template_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "undefined".to_owned(),
        other => string_of(other),
    }
}

pub(crate) fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(flag)) => f64::from(u8::from(*flag)),
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => string_to_number(text),
        Some(Value::Array(_) | Value::Object(_)) => f64::NAN,
    }
}

pub(crate) fn string_to_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    if trimmed
        .chars()
        .any(|character| character.is_ascii_alphabetic() && character != 'e' && character != 'E')
    {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

pub(crate) fn as_u8(value: Option<&Value>) -> Option<u8> {
    value
        .and_then(Value::as_u64)
        .and_then(|number| u8::try_from(number).ok())
}

pub(crate) fn as_u32(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_u64)
        .and_then(|number| u32::try_from(number).ok())
}
