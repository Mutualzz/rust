use serde_json::Value;

use super::js::is_truthy;
use super::types::Parameters;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Profile {
    ConstrainedBaseline,
    Baseline,
    Main,
    ConstrainedHigh,
    High,
    PredictiveHigh444,
}

const LEVEL_1_B: u8 = 0;
const LEVEL_1: u8 = 10;
const LEVEL_1_1: u8 = 11;
const LEVEL_3_1: u8 = 31;
const VALID_LEVELS: [u8; 15] = [10, 12, 13, 20, 21, 22, 30, 31, 32, 40, 41, 42, 50, 51, 52];
const CONSTRAINT_SET_3_FLAG: i32 = 0x10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProfileLevelId {
    profile: Profile,
    level: u8,
}

const DEFAULT_PROFILE_LEVEL_ID: ProfileLevelId = ProfileLevelId {
    profile: Profile::ConstrainedBaseline,
    level: LEVEL_3_1,
};

struct BitPattern {
    mask: i32,
    masked_value: i32,
}

impl BitPattern {
    fn new(pattern: &str) -> Self {
        Self {
            mask: !byte_mask_string('x', pattern),
            masked_value: byte_mask_string('1', pattern),
        }
    }

    fn is_match(&self, value: i32) -> bool {
        self.masked_value == (value & self.mask)
    }
}

fn byte_mask_string(target: char, pattern: &str) -> i32 {
    pattern
        .chars()
        .take(8)
        .enumerate()
        .fold(0, |mask, (index, character)| {
            mask | (i32::from(character == target) << (7 - index))
        })
}

fn profile_patterns() -> [(i32, BitPattern, Profile); 9] {
    [
        (
            0x42,
            BitPattern::new("x1xx0000"),
            Profile::ConstrainedBaseline,
        ),
        (
            0x4d,
            BitPattern::new("1xxx0000"),
            Profile::ConstrainedBaseline,
        ),
        (
            0x58,
            BitPattern::new("11xx0000"),
            Profile::ConstrainedBaseline,
        ),
        (0x42, BitPattern::new("x0xx0000"), Profile::Baseline),
        (0x58, BitPattern::new("10xx0000"), Profile::Baseline),
        (0x4d, BitPattern::new("0x0x0000"), Profile::Main),
        (0x64, BitPattern::new("00000000"), Profile::High),
        (0x64, BitPattern::new("00001100"), Profile::ConstrainedHigh),
        (
            0xf4,
            BitPattern::new("00000000"),
            Profile::PredictiveHigh444,
        ),
    ]
}

fn parse_int_hex(text: &str) -> Option<i64> {
    let trimmed = text.trim_start();
    let (negative, unsigned) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let digits = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
        .unwrap_or(unsigned);
    let hex_digits: String = digits.chars().take_while(char::is_ascii_hexdigit).collect();
    if hex_digits.is_empty() {
        return None;
    }
    let value = i64::from_str_radix(&hex_digits, 16).ok()?;
    Some(if negative { -value } else { value })
}

fn parse_profile_level_id(text: &str) -> Option<ProfileLevelId> {
    if text.encode_utf16().count() != 6 {
        return None;
    }
    let numeric = parse_int_hex(text)?;
    if numeric == 0 {
        return None;
    }
    let numeric = numeric as i32;
    let level_idc = numeric & 0xff;
    let profile_iop = (numeric >> 8) & 0xff;
    let profile_idc = (numeric >> 16) & 0xff;
    let level_byte = u8::try_from(level_idc).ok()?;
    let level = if level_byte == LEVEL_1_1 {
        if profile_iop & CONSTRAINT_SET_3_FLAG != 0 {
            LEVEL_1_B
        } else {
            LEVEL_1_1
        }
    } else if VALID_LEVELS.contains(&level_byte) {
        level_byte
    } else {
        return None;
    };
    profile_patterns()
        .into_iter()
        .find(|(pattern_idc, pattern_iop, _)| {
            profile_idc == *pattern_idc && pattern_iop.is_match(profile_iop)
        })
        .map(|(_, _, profile)| ProfileLevelId { profile, level })
}

fn profile_level_id_to_string(profile_level_id: ProfileLevelId) -> Option<String> {
    if profile_level_id.level == LEVEL_1_B {
        return match profile_level_id.profile {
            Profile::ConstrainedBaseline => Some("42f00b".to_owned()),
            Profile::Baseline => Some("42100b".to_owned()),
            Profile::Main => Some("4d100b".to_owned()),
            _ => None,
        };
    }
    let profile_idc_iop = match profile_level_id.profile {
        Profile::ConstrainedBaseline => "42e0",
        Profile::Baseline => "4200",
        Profile::Main => "4d00",
        Profile::ConstrainedHigh => "640c",
        Profile::High => "6400",
        Profile::PredictiveHigh444 => "f400",
    };
    Some(format!("{profile_idc_iop}{:02x}", profile_level_id.level))
}

fn parse_sdp_profile_level_id(params: &Parameters) -> Option<ProfileLevelId> {
    let profile_level_id = params.get("profile-level-id");
    if !is_truthy(profile_level_id) {
        return Some(DEFAULT_PROFILE_LEVEL_ID);
    }
    match profile_level_id {
        Some(Value::String(text)) => parse_profile_level_id(text),
        _ => None,
    }
}

pub(crate) fn is_same_profile(first: &Parameters, second: &Parameters) -> bool {
    let first_profile = parse_sdp_profile_level_id(first);
    let second_profile = parse_sdp_profile_level_id(second);
    match (first_profile, second_profile) {
        (Some(first_value), Some(second_value)) => first_value.profile == second_value.profile,
        _ => false,
    }
}

fn is_level_asymmetry_allowed(params: &Parameters) -> bool {
    match params.get("level-asymmetry-allowed") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() == Some(1.0),
        Some(Value::String(text)) => text == "1",
        _ => false,
    }
}

fn is_less_level(first: u8, second: u8) -> bool {
    if first == LEVEL_1_B {
        return second != LEVEL_1 && second != LEVEL_1_B;
    }
    if second == LEVEL_1_B {
        return first != LEVEL_1;
    }
    first < second
}

fn min_level(first: u8, second: u8) -> u8 {
    if is_less_level(first, second) {
        first
    } else {
        second
    }
}

pub(crate) fn generate_profile_level_id_string_for_answer(
    local_supported_params: &Parameters,
    remote_offered_params: &Parameters,
) -> Result<Option<String>, String> {
    if !is_truthy(local_supported_params.get("profile-level-id"))
        && !is_truthy(remote_offered_params.get("profile-level-id"))
    {
        return Ok(None);
    }
    let local_profile_level_id = parse_sdp_profile_level_id(local_supported_params)
        .ok_or_else(|| "invalid local_profile_level_id".to_owned())?;
    let remote_profile_level_id = parse_sdp_profile_level_id(remote_offered_params)
        .ok_or_else(|| "invalid remote_profile_level_id".to_owned())?;
    if local_profile_level_id.profile != remote_profile_level_id.profile {
        return Err("H264 Profile mismatch".to_owned());
    }
    let level_asymmetry_allowed = is_level_asymmetry_allowed(local_supported_params)
        && is_level_asymmetry_allowed(remote_offered_params);
    let local_level = local_profile_level_id.level;
    let answer_level = if level_asymmetry_allowed {
        local_level
    } else {
        min_level(local_level, remote_profile_level_id.level)
    };
    Ok(profile_level_id_to_string(ProfileLevelId {
        profile: local_profile_level_id.profile,
        level: answer_level,
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn params(value: Value) -> Parameters {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn parses_known_profiles() {
        assert_eq!(
            parse_profile_level_id("42e01f"),
            Some(ProfileLevelId {
                profile: Profile::ConstrainedBaseline,
                level: 31
            })
        );
        assert_eq!(
            parse_profile_level_id("42001f").map(|parsed| parsed.profile),
            Some(Profile::Baseline)
        );
        assert_eq!(
            parse_profile_level_id("4d0032").map(|parsed| parsed.profile),
            Some(Profile::Main)
        );
        assert_eq!(
            parse_profile_level_id("640c1f").map(|parsed| parsed.profile),
            Some(Profile::ConstrainedHigh)
        );
        assert_eq!(
            parse_profile_level_id("42f00b").map(|parsed| parsed.level),
            Some(LEVEL_1_B)
        );
        assert_eq!(parse_profile_level_id("000000"), None);
        assert_eq!(parse_profile_level_id("42e0ff"), None);
        assert_eq!(parse_profile_level_id("42e01"), None);
    }

    #[test]
    fn generates_answer_levels() {
        let local = params(json!({"profile-level-id": "42e01f", "level-asymmetry-allowed": 1}));
        let remote = params(json!({"profile-level-id": "42e015"}));
        assert_eq!(
            generate_profile_level_id_string_for_answer(&local, &remote),
            Ok(Some("42e015".to_owned()))
        );
        let remote_asymmetric =
            params(json!({"profile-level-id": "42e015", "level-asymmetry-allowed": "1"}));
        assert_eq!(
            generate_profile_level_id_string_for_answer(&local, &remote_asymmetric),
            Ok(Some("42e01f".to_owned()))
        );
        assert_eq!(
            generate_profile_level_id_string_for_answer(&Parameters::new(), &Parameters::new()),
            Ok(None)
        );
        let main = params(json!({"profile-level-id": "4d001f"}));
        assert!(generate_profile_level_id_string_for_answer(&local, &main).is_err());
        assert!(is_same_profile(
            &Parameters::new(),
            &params(json!({"profile-level-id": "42e01f"}))
        ));
        assert!(!is_same_profile(&local, &main));
    }
}
