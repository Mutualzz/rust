use std::cmp::Ordering;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ClientVersions {
    #[serde(rename = "desktopRust", default)]
    pub desktop_rust: MinimumVersion,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct MinimumVersion {
    pub minimum: Option<String>,
}

impl ClientVersions {
    pub fn requires_update(&self, current: &str) -> bool {
        self.desktop_rust
            .minimum
            .as_deref()
            .is_some_and(|minimum| is_newer_version(minimum, current))
    }
}

struct ParsedVersion {
    numbers: [u64; 3],
    pre_release: String,
}

fn parse_version(version: &str) -> ParsedVersion {
    let trimmed = version.trim();
    let trimmed = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    let (core, pre_release) = trimmed.split_once('-').unwrap_or((trimmed, ""));
    let mut numbers = [0; 3];
    for (number, part) in numbers.iter_mut().zip(core.split('.')) {
        let digits: String = part
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        *number = digits.parse().unwrap_or(0);
    }
    ParsedVersion {
        numbers,
        pre_release: pre_release.to_owned(),
    }
}

fn numeric_identifier(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn compare_pre_release(candidate: &str, current: &str) -> Ordering {
    let mut candidate_parts = candidate.split('.');
    let mut current_parts = current.split('.');
    loop {
        let ordering = match (candidate_parts.next(), current_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(candidate_part), Some(current_part)) => match (
                numeric_identifier(candidate_part),
                numeric_identifier(current_part),
            ) {
                (Some(candidate_number), Some(current_number)) => {
                    candidate_number.cmp(&current_number)
                }
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => candidate_part.cmp(current_part),
            },
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let candidate = parse_version(candidate);
    let current = parse_version(current);
    if candidate.numbers != current.numbers {
        return candidate.numbers > current.numbers;
    }
    match (
        candidate.pre_release.is_empty(),
        current.pre_release.is_empty(),
    ) {
        (false, true) => false,
        (true, false) => true,
        _ => compare_pre_release(&candidate.pre_release, &current.pre_release) == Ordering::Greater,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_like_electron() {
        assert!(is_newer_version("7.0.1", "7.0.0"));
        assert!(is_newer_version("7.10.0", "7.9.9"));
        assert!(is_newer_version("v8", "7.9.9"));
        assert!(is_newer_version("7.0.0", "7.0.0-beta.1"));
        assert!(is_newer_version("7.0.0-beta.2", "7.0.0-beta.1"));
        assert!(!is_newer_version("7.0.0-beta.1", "7.0.0"));
        assert!(!is_newer_version("7.0.0", "7.0.0"));
        assert!(!is_newer_version("6.38.0", "7.0.0"));
        assert!(is_newer_version("7.0.0-beta.10", "7.0.0-beta.9"));
        assert!(!is_newer_version("7.0.0-beta.9", "7.0.0-beta.10"));
        assert!(is_newer_version("7.0.0-beta", "7.0.0-alpha.5"));
        assert!(is_newer_version("7.0.0-beta.1", "7.0.0-beta"));
        assert!(is_newer_version("7.0.0-alpha", "7.0.0-1"));
    }

    #[test]
    fn only_a_newer_minimum_requires_an_update() {
        let versions = |minimum: serde_json::Value| -> ClientVersions {
            serde_json::from_value(serde_json::json!({
                "desktop": { "minimum": "99.0.0" },
                "desktopRust": { "minimum": minimum },
                "mobile": { "minimum": null }
            }))
            .unwrap()
        };
        assert!(versions("7.1.0".into()).requires_update("7.0.0"));
        assert!(!versions("7.0.0".into()).requires_update("7.0.0"));
        assert!(!versions(serde_json::Value::Null).requires_update("7.0.0"));
    }

    #[test]
    fn a_server_without_a_rust_minimum_never_requires_an_update() {
        let versions: ClientVersions = serde_json::from_value(serde_json::json!({
            "desktop": { "minimum": "99.0.0" },
            "mobile": { "minimum": null }
        }))
        .unwrap();
        assert!(!versions.requires_update("7.0.0"));
    }
}
