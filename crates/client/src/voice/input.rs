use serde::{Deserialize, Serialize};

pub const DEFAULT_PUSH_TO_TALK_KEY: &str = "Space";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceInputMode {
    #[default]
    VoiceActivity,
    PushToTalk,
}

pub fn format_key_code(code: &str) -> String {
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.to_owned();
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit.to_owned();
    }
    if let Some(numpad) = code.strip_prefix("Numpad") {
        return format!("Numpad {numpad}");
    }
    code.to_owned()
}

pub fn key_code_for_key(key: &str) -> Option<String> {
    let named = match key {
        "space" => "Space",
        "enter" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "escape" => "Escape",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "insert" => "Insert",
        "delete" => "Delete",
        "menu" => "ContextMenu",
        "`" => "Backquote",
        "-" => "Minus",
        "=" => "Equal",
        "[" => "BracketLeft",
        "]" => "BracketRight",
        "\\" => "Backslash",
        ";" => "Semicolon",
        "'" => "Quote",
        "," => "Comma",
        "." => "Period",
        "/" => "Slash",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    if let Some(number) = key.strip_prefix('f')
        && let Ok(function_key) = number.parse::<u8>()
        && (1..=24).contains(&function_key)
    {
        return Some(format!("F{function_key}"));
    }
    let mut characters = key.chars();
    let character = characters.next()?;
    if characters.next().is_some() {
        return None;
    }
    if character.is_ascii_alphabetic() {
        return Some(format!("Key{}", character.to_ascii_uppercase()));
    }
    if character.is_ascii_digit() {
        return Some(format!("Digit{character}"));
    }
    None
}

#[derive(Debug, Clone, Copy, Default)]
pub struct HeldModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

pub fn modifier_key_pressed(code: &str, held: HeldModifiers) -> Option<bool> {
    match code {
        "ShiftLeft" | "ShiftRight" => Some(held.shift),
        "ControlLeft" | "ControlRight" => Some(held.control),
        "AltLeft" | "AltRight" => Some(held.alt),
        "MetaLeft" | "MetaRight" => Some(held.meta),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_codes_read_their_held_flag() {
        let shift_held = HeldModifiers {
            shift: true,
            ..HeldModifiers::default()
        };
        assert_eq!(modifier_key_pressed("ShiftLeft", shift_held), Some(true));
        assert_eq!(modifier_key_pressed("ShiftRight", shift_held), Some(true));
        assert_eq!(modifier_key_pressed("ControlLeft", shift_held), Some(false));
        assert_eq!(modifier_key_pressed("MetaRight", shift_held), Some(false));
        assert_eq!(modifier_key_pressed("CapsLock", shift_held), None);
        assert_eq!(modifier_key_pressed("KeyA", shift_held), None);
    }

    #[test]
    fn gpui_keys_map_to_keyboard_event_codes() {
        assert_eq!(key_code_for_key("space").as_deref(), Some("Space"));
        assert_eq!(key_code_for_key("v").as_deref(), Some("KeyV"));
        assert_eq!(key_code_for_key("7").as_deref(), Some("Digit7"));
        assert_eq!(key_code_for_key("f13").as_deref(), Some("F13"));
        assert_eq!(key_code_for_key("up").as_deref(), Some("ArrowUp"));
        assert_eq!(key_code_for_key("`").as_deref(), Some("Backquote"));
        assert_eq!(key_code_for_key("f25"), None);
        assert_eq!(key_code_for_key("ä"), None);
    }

    #[test]
    fn key_codes_format_like_electron() {
        assert_eq!(format_key_code("Space"), "Space");
        assert_eq!(format_key_code("KeyV"), "V");
        assert_eq!(format_key_code("Digit4"), "4");
        assert_eq!(format_key_code("Numpad1"), "Numpad 1");
        assert_eq!(format_key_code("F13"), "F13");
    }

    #[test]
    fn input_mode_serializes_like_electron() {
        assert_eq!(
            serde_json::to_string(&VoiceInputMode::PushToTalk)
                .ok()
                .as_deref(),
            Some("\"push_to_talk\"")
        );
        assert_eq!(
            serde_json::from_str::<VoiceInputMode>("\"voice_activity\"").ok(),
            Some(VoiceInputMode::VoiceActivity)
        );
    }
}
