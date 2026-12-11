use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

pub fn current_platform() -> Platform {
    if cfg!(target_os = "macos") {
        Platform::Mac
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShortcutId {
    QuickSwitcher,
    ShowShortcuts,
    ToggleMemberList,
    OpenSettings,
    NextUnreadChannel,
    PreviousUnreadChannel,
    ToggleMute,
    ToggleDeafen,
    DisconnectVoice,
}

impl ShortcutId {
    pub const ALL: [ShortcutId; 9] = [
        ShortcutId::QuickSwitcher,
        ShortcutId::ShowShortcuts,
        ShortcutId::ToggleMemberList,
        ShortcutId::OpenSettings,
        ShortcutId::NextUnreadChannel,
        ShortcutId::PreviousUnreadChannel,
        ShortcutId::ToggleMute,
        ShortcutId::ToggleDeafen,
        ShortcutId::DisconnectVoice,
    ];

    pub fn storage_key(self) -> &'static str {
        match self {
            ShortcutId::QuickSwitcher => "quickSwitcher",
            ShortcutId::ShowShortcuts => "showShortcuts",
            ShortcutId::ToggleMemberList => "toggleMemberList",
            ShortcutId::OpenSettings => "openSettings",
            ShortcutId::NextUnreadChannel => "nextUnreadChannel",
            ShortcutId::PreviousUnreadChannel => "previousUnreadChannel",
            ShortcutId::ToggleMute => "toggleMute",
            ShortcutId::ToggleDeafen => "toggleDeafen",
            ShortcutId::DisconnectVoice => "disconnectVoice",
        }
    }

    pub fn default_hotkey(self) -> &'static str {
        match self {
            ShortcutId::QuickSwitcher => "Mod+K",
            ShortcutId::ShowShortcuts => "Mod+/",
            ShortcutId::ToggleMemberList => "Mod+Alt+M",
            ShortcutId::OpenSettings => "Mod+Comma",
            ShortcutId::NextUnreadChannel => "Alt+ArrowDown",
            ShortcutId::PreviousUnreadChannel => "Alt+ArrowUp",
            ShortcutId::ToggleMute => "Mod+Shift+M",
            ShortcutId::ToggleDeafen => "Mod+Shift+D",
            ShortcutId::DisconnectVoice => "",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            ShortcutId::QuickSwitcher => "settings:keybinds.shortcuts.quickSwitcher",
            ShortcutId::ShowShortcuts => "settings:keybinds.shortcuts.showShortcuts",
            ShortcutId::ToggleMemberList => "settings:keybinds.shortcuts.toggleMemberList",
            ShortcutId::OpenSettings => "settings:keybinds.shortcuts.openSettings",
            ShortcutId::NextUnreadChannel => "settings:keybinds.shortcuts.nextUnreadChannel",
            ShortcutId::PreviousUnreadChannel => {
                "settings:keybinds.shortcuts.previousUnreadChannel"
            }
            ShortcutId::ToggleMute => "settings:keybinds.shortcuts.toggleMute",
            ShortcutId::ToggleDeafen => "settings:keybinds.shortcuts.toggleDeafen",
            ShortcutId::DisconnectVoice => "settings:keybinds.shortcuts.disconnectVoice",
        }
    }

    pub fn ignores_inputs(self) -> bool {
        matches!(
            self,
            ShortcutId::ToggleMemberList | ShortcutId::OpenSettings
        )
    }

    pub fn is_global(self) -> bool {
        GLOBAL_SHORTCUT_IDS.contains(&self)
    }
}

pub const GLOBAL_SHORTCUT_IDS: [ShortcutId; 2] = [ShortcutId::ToggleMute, ShortcutId::ToggleDeafen];

pub fn global_accelerator(hotkey: &str, platform: Platform) -> Option<String> {
    if hotkey.trim().is_empty() {
        return None;
    }
    let parsed = parse_hotkey(hotkey, platform);
    let mut parts: Vec<&str> = Vec::new();
    if parsed.ctrl {
        parts.push("Control");
    }
    if parsed.alt {
        parts.push("Alt");
    }
    if parsed.shift {
        parts.push("Shift");
    }
    if parsed.meta {
        parts.push("Super");
    }
    parts.push(&parsed.key);
    Some(parts.join("+"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedHotkey {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modifier {
    Control,
    Shift,
    Alt,
    Meta,
    Mod,
}

fn modifier_alias(part: &str) -> Option<Modifier> {
    match part {
        "Control" | "Ctrl" | "control" | "ctrl" => Some(Modifier::Control),
        "Shift" | "shift" => Some(Modifier::Shift),
        "Alt" | "Option" | "alt" | "option" => Some(Modifier::Alt),
        "Command" | "Cmd" | "Meta" | "command" | "cmd" | "meta" | "OS" | "os" | "Win" | "win" => {
            Some(Modifier::Meta)
        }
        "CommandOrControl" | "Mod" | "commandorcontrol" | "mod" => Some(Modifier::Mod),
        _ => None,
    }
}

pub fn is_modifier_key(key: &str) -> bool {
    modifier_alias(key).is_some() || modifier_alias(&key.to_lowercase()).is_some()
}

fn key_alias(key: &str) -> Option<&'static str> {
    Some(match key {
        "Esc" | "esc" | "escape" => "Escape",
        "Return" | "return" | "enter" => "Enter",
        " " | "space" | "Spacebar" | "spacebar" => "Space",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "Del" | "del" | "delete" => "Delete",
        "Up" | "up" | "arrowup" => "ArrowUp",
        "Down" | "down" | "arrowdown" => "ArrowDown",
        "Left" | "left" | "arrowleft" => "ArrowLeft",
        "Right" | "right" | "arrowright" => "ArrowRight",
        "home" => "Home",
        "end" => "End",
        "pageup" | "PgUp" | "pgup" => "PageUp",
        "pagedown" | "PgDn" | "pgdn" => "PageDown",
        _ => return None,
    })
}

pub fn normalize_key_name(key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    if let Some(alias) = key_alias(key) {
        return alias.to_owned();
    }
    let mut characters = key.chars();
    if let (Some(single), None) = (characters.next(), characters.next())
        && single.is_alphabetic()
    {
        let upper: String = single.to_uppercase().collect();
        return if upper.chars().count() == 1 {
            upper
        } else {
            key.to_owned()
        };
    }
    let upper = key.to_uppercase();
    if let Some(number) = upper.strip_prefix('F')
        && number
            .parse::<u8>()
            .is_ok_and(|number| (1..=12).contains(&number))
        && !number.starts_with('0')
    {
        return upper;
    }
    key.to_owned()
}

fn resolve_modifier(modifier: Modifier, platform: Platform) -> Modifier {
    match (modifier, platform) {
        (Modifier::Mod, Platform::Mac) => Modifier::Meta,
        (Modifier::Mod, _) => Modifier::Control,
        (other, _) => other,
    }
}

pub fn parse_hotkey(hotkey: &str, platform: Platform) -> ParsedHotkey {
    let parts: Vec<&str> = hotkey.split('+').collect();
    let mut parsed = ParsedHotkey::default();
    for (index, part) in parts.iter().enumerate() {
        let part = part.trim();
        if index == parts.len() - 1 {
            parsed.key = normalize_key_name(part);
            continue;
        }
        let alias = modifier_alias(part).or_else(|| modifier_alias(&part.to_lowercase()));
        match alias.map(|alias| resolve_modifier(alias, platform)) {
            Some(Modifier::Control) => parsed.ctrl = true,
            Some(Modifier::Shift) => parsed.shift = true,
            Some(Modifier::Alt) => parsed.alt = true,
            Some(Modifier::Meta) => parsed.meta = true,
            Some(Modifier::Mod) | None => {}
        }
    }
    if parsed.key.is_empty()
        && let Some(last) = parts.last()
    {
        parsed.key = normalize_key_name(last.trim());
    }
    parsed
}

fn normalized_from_parsed(parsed: &ParsedHotkey, platform: Platform) -> String {
    let can_use_mod = match platform {
        Platform::Mac => parsed.meta && !parsed.ctrl,
        _ => parsed.ctrl && !parsed.meta,
    };
    let mut parts: Vec<&str> = Vec::new();
    if can_use_mod {
        parts.push("Mod");
        if parsed.alt {
            parts.push("Alt");
        }
        if parsed.shift {
            parts.push("Shift");
        }
    } else {
        if parsed.ctrl {
            parts.push("Control");
        }
        if parsed.alt {
            parts.push("Alt");
        }
        if parsed.shift {
            parts.push("Shift");
        }
        if parsed.meta {
            parts.push("Meta");
        }
    }
    let key = normalize_key_name(&parsed.key);
    let mut joined = parts.join("+");
    if !joined.is_empty() {
        joined.push('+');
    }
    joined.push_str(&key);
    joined
}

pub fn normalize_hotkey(hotkey: &str, platform: Platform) -> String {
    normalized_from_parsed(&parse_hotkey(hotkey, platform), platform)
}

pub fn normalize_keyboard_shortcut(value: &str, platform: Platform) -> String {
    if value.trim().is_empty() {
        return String::new();
    }
    normalize_hotkey(value, platform)
}

pub type ShortcutOverrides = BTreeMap<String, String>;

pub fn merge_keyboard_shortcuts(overrides: &ShortcutOverrides) -> Vec<(ShortcutId, String)> {
    ShortcutId::ALL
        .iter()
        .map(|id| {
            let value = overrides
                .get(id.storage_key())
                .cloned()
                .unwrap_or_else(|| id.default_hotkey().to_owned());
            (*id, value)
        })
        .collect()
}

pub fn shortcut_for(overrides: &ShortcutOverrides, id: ShortcutId) -> String {
    overrides
        .get(id.storage_key())
        .cloned()
        .unwrap_or_else(|| id.default_hotkey().to_owned())
}

pub fn is_keyboard_shortcut_customized(id: ShortcutId, overrides: &ShortcutOverrides) -> bool {
    shortcut_for(overrides, id) != id.default_hotkey()
}

pub fn find_keyboard_shortcut_conflict(
    id: ShortcutId,
    hotkey: &str,
    overrides: &ShortcutOverrides,
    platform: Platform,
) -> Option<ShortcutId> {
    if hotkey.trim().is_empty() {
        return None;
    }
    let normalized = normalize_keyboard_shortcut(hotkey, platform);
    merge_keyboard_shortcuts(overrides)
        .into_iter()
        .filter(|(other_id, other)| *other_id != id && !other.trim().is_empty())
        .find(|(_other_id, other)| normalize_keyboard_shortcut(other, platform) == normalized)
        .map(|(other_id, _other)| other_id)
}

pub fn prune_keyboard_shortcut_overrides(
    overrides: &ShortcutOverrides,
    platform: Platform,
) -> ShortcutOverrides {
    ShortcutId::ALL
        .iter()
        .filter_map(|id| {
            let value = overrides.get(id.storage_key())?;
            let is_default = !value.is_empty()
                && normalize_keyboard_shortcut(value, platform)
                    == normalize_keyboard_shortcut(id.default_hotkey(), platform);
            (!is_default).then(|| (id.storage_key().to_owned(), value.clone()))
        })
        .collect()
}

pub fn set_keyboard_shortcut(
    overrides: &ShortcutOverrides,
    id: ShortcutId,
    hotkey: &str,
    platform: Platform,
) -> ShortcutOverrides {
    let mut next = overrides.clone();
    next.insert(
        id.storage_key().to_owned(),
        if hotkey.trim().is_empty() {
            String::new()
        } else {
            normalize_keyboard_shortcut(hotkey, platform)
        },
    );
    prune_keyboard_shortcut_overrides(&next, platform)
}

pub fn reset_keyboard_shortcut(
    overrides: &ShortcutOverrides,
    id: ShortcutId,
    platform: Platform,
) -> ShortcutOverrides {
    let mut next = overrides.clone();
    next.remove(id.storage_key());
    prune_keyboard_shortcut_overrides(&next, platform)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemShortcutWarning {
    KeyboardLayout,
    Reserved,
}

impl SystemShortcutWarning {
    pub fn message(self) -> &'static str {
        match self {
            SystemShortcutWarning::KeyboardLayout => {
                "Windows may use Alt+Shift to switch keyboard layout, so this might not work."
            }
            SystemShortcutWarning::Reserved => {
                "Your operating system may use this shortcut, so this might not work."
            }
        }
    }
}

fn reserved_system_shortcuts(platform: Platform) -> &'static [&'static str] {
    match platform {
        Platform::Windows => &[
            "Alt+Tab",
            "Alt+F4",
            "Alt+Space",
            "Alt+Escape",
            "Control+Escape",
            "Control+Shift+Escape",
            "Control+Alt+Delete",
        ],
        Platform::Mac => &[
            "Meta+Space",
            "Control+Space",
            "Meta+Tab",
            "Meta+Q",
            "Meta+H",
            "Meta+M",
            "Control+ArrowLeft",
            "Control+ArrowRight",
            "Control+ArrowUp",
            "Control+ArrowDown",
        ],
        Platform::Linux => &["Alt+Tab", "Alt+F4", "Control+Alt+Delete", "Meta+Space"],
    }
}

pub fn system_shortcut_warning(hotkey: &str, platform: Platform) -> Option<SystemShortcutWarning> {
    if hotkey.trim().is_empty() {
        return None;
    }
    let normalized = normalize_hotkey(hotkey, platform);
    if reserved_system_shortcuts(platform)
        .iter()
        .any(|reserved| normalize_hotkey(reserved, platform) == normalized)
    {
        return Some(SystemShortcutWarning::Reserved);
    }
    if platform == Platform::Mac {
        return None;
    }
    let parsed = parse_hotkey(hotkey, platform);
    if parsed.meta {
        return Some(SystemShortcutWarning::Reserved);
    }
    if parsed.alt && parsed.shift && !parsed.ctrl {
        return Some(SystemShortcutWarning::KeyboardLayout);
    }
    None
}

fn key_display_symbol(key: &str) -> Option<&'static str> {
    Some(match key {
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Enter" => "↵",
        "Escape" => "Esc",
        "Backspace" => "⌫",
        "Delete" => "⌦",
        "Tab" => "⇥",
        "Space" => "␣",
        _ => return None,
    })
}

fn modifier_display(segment: &str, platform: Platform) -> Option<&'static str> {
    let modifier = modifier_alias(segment).or_else(|| modifier_alias(&segment.to_lowercase()))?;
    Some(match platform {
        Platform::Mac => match modifier {
            Modifier::Control => "⌃",
            Modifier::Alt => "⌥",
            Modifier::Shift => "⇧",
            Modifier::Meta | Modifier::Mod => "⌘",
        },
        Platform::Windows | Platform::Linux => match modifier {
            Modifier::Control | Modifier::Mod => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Meta if platform == Platform::Windows => "Win",
            Modifier::Meta => "Super",
        },
    })
}

pub fn format_for_display(hotkey: &str, platform: Platform) -> String {
    let separator = if platform == Platform::Mac { " " } else { "+" };
    let normalized = normalize_hotkey(hotkey, platform);
    let segments: Vec<&str> = if normalized.ends_with("++") || normalized == "+" {
        let mut segments: Vec<&str> = normalized
            .trim_end_matches('+')
            .split('+')
            .filter(|segment| !segment.is_empty())
            .collect();
        segments.push("+");
        segments
    } else {
        normalized.split('+').collect()
    };
    segments
        .into_iter()
        .map(|segment| {
            if is_modifier_key(segment) {
                modifier_display(segment, platform)
                    .unwrap_or(segment)
                    .to_owned()
            } else {
                key_display_symbol(segment).unwrap_or(segment).to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(separator)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyPress {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

fn punctuation_for_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Semicolon" => ";",
        "Minus" => "-",
        "Equal" => "=",
        "Backquote" => "`",
        "Backslash" => "\\",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        _ => return None,
    })
}

pub fn matches_key_press(press: &KeyPress, hotkey: &str, platform: Platform) -> bool {
    let parsed = parse_hotkey(hotkey, platform);
    if press.ctrl != parsed.ctrl
        || press.shift != parsed.shift
        || press.alt != parsed.alt
        || press.meta != parsed.meta
    {
        return false;
    }
    let event_key = normalize_key_name(&press.key);
    let hotkey_key = punctuation_for_name(&parsed.key)
        .map(str::to_owned)
        .unwrap_or(parsed.key);
    if event_key.chars().count() == 1 && hotkey_key.chars().count() == 1 {
        return event_key.to_uppercase() == hotkey_key.to_uppercase();
    }
    event_key == hotkey_key
}

pub fn chord_from_key_press(press: &KeyPress, platform: Platform) -> Option<String> {
    let key = normalize_key_name(&press.key);
    if key.is_empty() || is_modifier_key(&key) {
        return None;
    }
    Some(normalized_from_parsed(
        &ParsedHotkey {
            key,
            ctrl: press.ctrl,
            shift: press.shift,
            alt: press.alt,
            meta: press.meta,
        },
        platform,
    ))
}

pub fn physical_key_press(press: &KeyPress, code: Option<&str>) -> Option<KeyPress> {
    let base_key = punctuation_for_name(code?)?;
    Some(KeyPress {
        key: base_key.to_owned(),
        ..press.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, ctrl: bool, shift: bool, alt: bool) -> KeyPress {
        KeyPress {
            key: key.to_owned(),
            ctrl,
            shift,
            alt,
            meta: false,
        }
    }

    #[test]
    fn normalizes_like_tanstack_hotkeys() {
        assert_eq!(normalize_hotkey("ctrl+a", Platform::Windows), "Mod+A");
        assert_eq!(
            normalize_hotkey("shift+meta+e", Platform::Mac),
            "Mod+Shift+E"
        );
        assert_eq!(normalize_hotkey("esc", Platform::Windows), "Escape");
        assert_eq!(
            normalize_hotkey("Alt+Shift+Control+Meta+x", Platform::Windows),
            "Control+Alt+Shift+Meta+X"
        );
        assert_eq!(normalize_hotkey("Mod+Alt+m", Platform::Linux), "Mod+Alt+M");
    }

    #[test]
    fn matches_key_presses_and_records_chords() {
        assert!(matches_key_press(
            &press("k", true, false, false),
            "Mod+K",
            Platform::Windows
        ));
        assert!(!matches_key_press(
            &press("k", true, true, false),
            "Mod+K",
            Platform::Windows
        ));
        assert!(matches_key_press(
            &press("down", false, false, true),
            "Alt+ArrowDown",
            Platform::Windows
        ));
        assert!(matches_key_press(
            &press(",", true, false, false),
            "Mod+Comma",
            Platform::Windows
        ));
        assert!(matches_key_press(
            &press("/", true, false, false),
            "Mod+/",
            Platform::Windows
        ));
        assert_eq!(
            chord_from_key_press(&press("j", true, true, false), Platform::Windows).as_deref(),
            Some("Mod+Shift+J")
        );
        assert_eq!(
            chord_from_key_press(&press("shift", false, true, false), Platform::Windows),
            None
        );
    }

    #[test]
    fn overrides_prune_defaults_and_detect_conflicts() {
        let platform = Platform::Windows;
        let overrides = set_keyboard_shortcut(
            &ShortcutOverrides::new(),
            ShortcutId::QuickSwitcher,
            "ctrl+k",
            platform,
        );
        assert!(overrides.is_empty());
        let overrides =
            set_keyboard_shortcut(&overrides, ShortcutId::DisconnectVoice, "", platform);
        assert!(overrides.is_empty() || overrides.get("disconnectVoice") == Some(&String::new()));
        let overrides = set_keyboard_shortcut(&overrides, ShortcutId::OpenSettings, "", platform);
        assert_eq!(overrides.get("openSettings"), Some(&String::new()));
        assert!(is_keyboard_shortcut_customized(
            ShortcutId::OpenSettings,
            &overrides
        ));
        assert_eq!(
            find_keyboard_shortcut_conflict(
                ShortcutId::OpenSettings,
                "Ctrl+K",
                &overrides,
                platform
            ),
            Some(ShortcutId::QuickSwitcher)
        );
        let overrides = reset_keyboard_shortcut(&overrides, ShortcutId::OpenSettings, platform);
        assert!(!is_keyboard_shortcut_customized(
            ShortcutId::OpenSettings,
            &overrides
        ));
    }

    #[test]
    fn warns_about_system_shortcuts_and_formats_for_display() {
        assert_eq!(
            system_shortcut_warning("Alt+F4", Platform::Windows),
            Some(SystemShortcutWarning::Reserved)
        );
        assert_eq!(
            system_shortcut_warning("Alt+Shift+K", Platform::Windows),
            Some(SystemShortcutWarning::KeyboardLayout)
        );
        assert_eq!(system_shortcut_warning("Mod+K", Platform::Windows), None);
        assert_eq!(format_for_display("Mod+K", Platform::Windows), "Ctrl+K");
        assert_eq!(
            format_for_display("Alt+ArrowDown", Platform::Windows),
            "Alt+↓"
        );
        assert_eq!(format_for_display("Mod+Shift+M", Platform::Mac), "⌘ ⇧ M");
        assert_eq!(format_for_display("Escape", Platform::Windows), "Esc");
    }

    #[test]
    fn global_shortcuts_are_mute_and_deafen_with_os_accelerators() {
        assert!(ShortcutId::ToggleMute.is_global());
        assert!(ShortcutId::ToggleDeafen.is_global());
        assert!(!ShortcutId::DisconnectVoice.is_global());
        assert_eq!(
            global_accelerator("Mod+Shift+M", Platform::Windows).as_deref(),
            Some("Control+Shift+M")
        );
        assert_eq!(
            global_accelerator("Mod+Shift+D", Platform::Mac).as_deref(),
            Some("Shift+Super+D")
        );
        assert_eq!(
            global_accelerator("Alt+ArrowDown", Platform::Windows).as_deref(),
            Some("Alt+ArrowDown")
        );
        assert_eq!(global_accelerator("", Platform::Windows), None);
    }

    #[test]
    fn physical_punctuation_keys_record_their_unshifted_key() {
        let shifted_backslash = press("|", false, true, false);
        let physical = physical_key_press(&shifted_backslash, Some("Backslash"))
            .expect("Backslash is a punctuation code");
        assert_eq!(
            chord_from_key_press(&physical, Platform::Windows).as_deref(),
            Some("Shift+\\")
        );
        assert!(matches_key_press(&physical, "Shift+\\", Platform::Windows));
        assert_eq!(physical_key_press(&shifted_backslash, Some("KeyA")), None);
        assert_eq!(physical_key_press(&shifted_backslash, None), None);
    }
}
