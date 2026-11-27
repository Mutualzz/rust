mod grammar;

use regex::Regex;
use serde_json::{Map, Number, Value};

use grammar::{Format, Rule, rules};

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
const OUTER_ORDER: [char; 13] = [
    'v', 'o', 's', 'i', 'u', 'e', 'p', 'c', 'b', 't', 'r', 'z', 'a',
];
const INNER_ORDER: [char; 4] = ['i', 'c', 'b', 'a'];

fn js_number_string(number: f64) -> String {
    if number.is_nan() {
        "NaN".to_owned()
    } else if number.is_infinite() {
        if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned()
    } else if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{number:.0}")
    } else {
        number.to_string()
    }
}

fn js_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() <= MAX_SAFE_INTEGER {
        Value::Number(Number::from(number as i64))
    } else {
        Number::from_f64(number).map_or(Value::Null, Value::Number)
    }
}

pub(crate) fn to_int_if_int(text: &str) -> Value {
    let number = js_number(text);
    if js_number_string(number) == text {
        number_value(number)
    } else {
        Value::String(text.to_owned())
    }
}

fn attach_properties(
    captures: Option<regex::Captures<'_>>,
    location: &mut Map<String, Value>,
    rule: &Rule,
) {
    let Some(captures) = captures else {
        return;
    };
    if rule.names.is_empty() {
        if let (Some(name), Some(first)) = (rule.name, captures.get(1)) {
            location.insert(name.to_owned(), to_int_if_int(first.as_str()));
        }
        return;
    }
    for (index, name) in rule.names.iter().enumerate() {
        if let Some(group) = captures.get(index + 1) {
            location.insert((*name).to_owned(), to_int_if_int(group.as_str()));
        }
    }
}

fn parse_reg(rule: &Rule, location: &mut Map<String, Value>, content: &str) {
    let captures = rule.reg.captures(content);
    if let Some(push) = rule.push {
        let mut element = Map::new();
        attach_properties(captures, &mut element, rule);
        let list = location
            .entry(push.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if !list.is_array() {
            *list = Value::Array(Vec::new());
        }
        if let Value::Array(list) = list {
            list.push(Value::Object(element));
        }
        return;
    }
    if let (Some(name), false) = (rule.name, rule.names.is_empty()) {
        let target = location
            .entry(name.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !target.is_object() {
            *target = Value::Object(Map::new());
        }
        if let Value::Object(target) = target {
            attach_properties(captures, target, rule);
        }
        return;
    }
    attach_properties(captures, location, rule);
}

pub fn parse(sdp: &str) -> Value {
    let mut session = Map::new();
    let mut media: Vec<Map<String, Value>> = Vec::new();
    for line in sdp.split(['\r', '\n']) {
        let mut characters = line.chars();
        let (Some(line_type), Some('=')) = (characters.next(), characters.next()) else {
            continue;
        };
        if !line_type.is_ascii_lowercase() {
            continue;
        }
        let content = &line[2..];
        if line_type == 'm' {
            let mut media_line = Map::new();
            media_line.insert("rtp".to_owned(), Value::Array(Vec::new()));
            media_line.insert("fmtp".to_owned(), Value::Array(Vec::new()));
            media.push(media_line);
        }
        let location = match media.last_mut() {
            Some(media_line) => media_line,
            None => &mut session,
        };
        if let Some(rule) = rules(line_type)
            .iter()
            .find(|rule| rule.reg.is_match(content))
        {
            parse_reg(rule, location, content);
        }
    }
    session.insert(
        "media".to_owned(),
        Value::Array(media.into_iter().map(Value::Object).collect()),
    );
    Value::Object(session)
}

pub fn parse_params(text: &str) -> Map<String, Value> {
    let separator = Regex::new(r";\s?").expect("valid params separator");
    let mut params = Map::new();
    for expression in separator.split(text) {
        match expression.split_once('=') {
            Some((key, value)) if !value.is_empty() => {
                params.insert(key.to_owned(), to_int_if_int(value));
            }
            _ if expression.len() > 1 => {
                params.insert(expression.to_owned(), Value::Null);
            }
            _ => {}
        }
    }
    params
}

pub(crate) fn string_of(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => js_number_string(number.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => string_of(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

fn number_of(value: Option<&Value>) -> String {
    let number = match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(flag)) => f64::from(u8::from(*flag)),
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => js_number(text),
        Some(_) => f64::NAN,
    };
    js_number_string(number)
}

fn format_line(format: &str, arguments: &[Option<&Value>]) -> String {
    let mut output = String::with_capacity(format.len());
    let mut index = 0;
    let mut characters = format.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '%' {
            output.push(character);
            continue;
        }
        let Some(&specifier) = characters.peek() else {
            output.push(character);
            continue;
        };
        if !matches!(specifier, 's' | 'd' | 'v' | '%') {
            output.push(character);
            continue;
        }
        characters.next();
        if index >= arguments.len() {
            output.push('%');
            output.push(specifier);
            continue;
        }
        let argument = arguments[index];
        index += 1;
        match specifier {
            '%' => output.push('%'),
            's' => output.push_str(&string_of(argument)),
            'd' => output.push_str(&number_of(argument)),
            _ => {}
        }
    }
    output
}

fn make_line(line_type: char, rule: &Rule, location: &Map<String, Value>) -> String {
    let named = rule.name.and_then(|name| location.get(name));
    let format = match &rule.format {
        Format::Fixed(format) => (*format).to_owned(),
        Format::Dynamic(build) => {
            let target = if rule.push.is_some() {
                Value::Object(location.clone())
            } else {
                named.cloned().unwrap_or(Value::Null)
            };
            build(&target)
        }
    };
    let arguments: Vec<Option<&Value>> = if rule.names.is_empty() {
        vec![named]
    } else {
        rule.names
            .iter()
            .map(|name| match rule.name {
                Some(_) => named.and_then(|object| object.get(*name)),
                None => location.get(*name),
            })
            .collect()
    };
    let mut line = format!("{line_type}=");
    line.push_str(&format_line(&format, &arguments));
    line
}

fn push_lines(lines: &mut Vec<String>, line_type: char, location: &Map<String, Value>) {
    for rule in rules(line_type) {
        if let Some(name) = rule.name
            && location.get(name).is_some_and(|value| !value.is_null())
        {
            lines.push(make_line(line_type, rule, location));
        } else if let Some(push) = rule.push
            && let Some(Value::Array(elements)) = location.get(push)
        {
            for element in elements {
                if let Value::Object(element) = element {
                    lines.push(make_line(line_type, rule, element));
                }
            }
        }
    }
}

pub fn write(session: &Value) -> String {
    let mut session = match session {
        Value::Object(session) => session.clone(),
        _ => Map::new(),
    };
    if session.get("version").is_none_or(Value::is_null) {
        session.insert("version".to_owned(), Value::from(0));
    }
    if session.get("name").is_none_or(Value::is_null) {
        session.insert("name".to_owned(), Value::from(" "));
    }
    let media: Vec<Map<String, Value>> = match session.get("media") {
        Some(Value::Array(media)) => media
            .iter()
            .filter_map(|media_line| media_line.as_object().cloned())
            .map(|mut media_line| {
                if media_line.get("payloads").is_none_or(Value::is_null) {
                    media_line.insert("payloads".to_owned(), Value::from(""));
                }
                media_line
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut lines = Vec::new();
    for line_type in OUTER_ORDER {
        push_lines(&mut lines, line_type, &session);
    }
    for media_line in &media {
        if let Some(rule) = rules('m').first() {
            lines.push(make_line('m', rule, media_line));
        }
        for line_type in INNER_ORDER {
            push_lines(&mut lines, line_type, media_line);
        }
    }
    let mut sdp = lines.join("\r\n");
    sdp.push_str("\r\n");
    sdp
}

#[cfg(test)]
mod tests;
