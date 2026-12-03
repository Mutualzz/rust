use std::collections::HashMap;

use keyring_core::{Entry, Error};

const SERVICE: &str = if cfg!(debug_assertions) {
    "mutualzz-dev"
} else {
    "mutualzz"
};
const ACCOUNT: &str = "default";
const LEGACY_SERVICE: &str = "mutualzz-desktop";
const LEGACY_ACCOUNT: &str = "session-token";
const KEYTAR_SECRET_SCHEMA: &str = "org.freedesktop.Secret.Generic";
const USES_KEYTAR_ATTRIBUTES: bool = cfg!(target_os = "linux");

fn target_name(service: &str) -> String {
    format!("{service}/{ACCOUNT}")
}

fn shared_entry(service: &str) -> Option<Entry> {
    if let Err(error) = keyring::Entry::store_status() {
        eprintln!("credential store unavailable: {error}");
        return None;
    }
    let target = target_name(service);
    let modifiers: HashMap<&str, &str> = if cfg!(windows) {
        HashMap::from([("target", target.as_str())])
    } else {
        HashMap::new()
    };
    Entry::new_with_modifiers(service, ACCOUNT, &modifiers)
        .inspect_err(|error| eprintln!("credential store unavailable: {error}"))
        .ok()
}

fn keytar_attributes(service: &str) -> HashMap<&str, &str> {
    HashMap::from([
        ("service", service),
        ("account", ACCOUNT),
        ("xdg:schema", KEYTAR_SECRET_SCHEMA),
    ])
}

fn keytar_items(service: &str) -> Vec<Entry> {
    if !USES_KEYTAR_ATTRIBUTES {
        return Vec::new();
    }
    Entry::search(&keytar_attributes(service)).unwrap_or_else(|error| {
        eprintln!("failed to search saved tokens: {error}");
        Vec::new()
    })
}

fn is_shared_item(item: &Entry) -> bool {
    item.get_attributes()
        .is_ok_and(|attributes| attributes.contains_key("username"))
}

fn read_shared(entry: &Entry) -> Option<String> {
    match entry.get_secret() {
        Ok(bytes) => String::from_utf8(bytes)
            .ok()
            .filter(|token| !token.is_empty()),
        Err(Error::NoEntry) => None,
        Err(error) => {
            eprintln!("failed to read saved token: {error}");
            None
        }
    }
}

fn write_shared(service: &str, entry: &Entry, token: &str) {
    let keytar_items = keytar_items(service);
    if let Some((first, duplicates)) = keytar_items.split_first() {
        if let Err(error) = first.set_secret(token.as_bytes()) {
            eprintln!("failed to save token: {error}");
            return;
        }
        for duplicate in duplicates {
            let _ = duplicate.delete_credential();
        }
        if !keytar_items.iter().any(is_shared_item) {
            let _ = entry.delete_credential();
        }
        return;
    }
    if let Err(error) = entry.set_secret(token.as_bytes()) {
        eprintln!("failed to save token: {error}");
        return;
    }
    if cfg!(windows) {
        let _ = entry.update_attributes(&HashMap::from([("username", ACCOUNT)]));
    }
    if USES_KEYTAR_ATTRIBUTES {
        let attributes = keytar_attributes(service);
        let _ = entry.update_attributes(&HashMap::from([
            ("account", attributes["account"]),
            ("xdg:schema", attributes["xdg:schema"]),
        ]));
    }
}

fn take_legacy_token() -> Option<String> {
    let legacy = keyring::Entry::new(LEGACY_SERVICE, LEGACY_ACCOUNT).ok()?;
    let token = legacy
        .get_password()
        .ok()
        .filter(|token| !token.is_empty())?;
    let _ = legacy.delete_credential();
    Some(token)
}

pub fn load() -> Option<String> {
    load_for(SERVICE)
}

pub fn save(token: &str) {
    save_for(SERVICE, token);
}

pub fn clear() {
    clear_for(SERVICE);
}

fn load_for(service: &str) -> Option<String> {
    let entry = shared_entry(service)?;
    if let Some(token) = keytar_items(service).iter().find_map(read_shared) {
        return Some(token);
    }
    if let Some(token) = read_shared(&entry) {
        if USES_KEYTAR_ATTRIBUTES {
            write_shared(service, &entry, &token);
        }
        return Some(token);
    }
    let token = take_legacy_token()?;
    write_shared(service, &entry, &token);
    Some(token)
}

fn save_for(service: &str, token: &str) {
    if let Some(entry) = shared_entry(service) {
        write_shared(service, &entry, token);
    }
}

fn clear_for(service: &str) {
    let Some(entry) = shared_entry(service) else {
        return;
    };
    for item in keytar_items(service) {
        let _ = item.delete_credential();
    }
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => {}
        Err(error) => eprintln!("failed to delete saved token: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_matches_keytar_service_slash_account() {
        let expected = if cfg!(debug_assertions) {
            "mutualzz-dev/default"
        } else {
            "mutualzz/default"
        };
        assert_eq!(target_name(SERVICE), expected);
    }

    #[test]
    fn linux_items_carry_keytar_schema_and_attributes() {
        let attributes = keytar_attributes("mutualzz");
        assert_eq!(attributes["service"], "mutualzz");
        assert_eq!(attributes["account"], "default");
        assert_eq!(attributes["xdg:schema"], "org.freedesktop.Secret.Generic");
    }
}
