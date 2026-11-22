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

pub fn shared_target_name() -> String {
    format!("{SERVICE}/{ACCOUNT}")
}

fn shared_entry() -> Option<Entry> {
    if let Err(error) = keyring::Entry::store_status() {
        eprintln!("credential store unavailable: {error}");
        return None;
    }
    let target = shared_target_name();
    let modifiers: HashMap<&str, &str> = if cfg!(windows) {
        HashMap::from([("target", target.as_str())])
    } else {
        HashMap::new()
    };
    Entry::new_with_modifiers(SERVICE, ACCOUNT, &modifiers)
        .inspect_err(|error| eprintln!("credential store unavailable: {error}"))
        .ok()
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

fn write_shared(entry: &Entry, token: &str) {
    if let Err(error) = entry.set_secret(token.as_bytes()) {
        eprintln!("failed to save token: {error}");
        return;
    }
    if cfg!(windows) {
        let _ = entry.update_attributes(&HashMap::from([("username", ACCOUNT)]));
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
    let entry = shared_entry()?;
    if let Some(token) = read_shared(&entry) {
        return Some(token);
    }
    let token = take_legacy_token()?;
    write_shared(&entry, &token);
    Some(token)
}

pub fn save(token: &str) {
    if let Some(entry) = shared_entry() {
        write_shared(&entry, token);
    }
}

pub fn clear() {
    let Some(entry) = shared_entry() else {
        return;
    };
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
        assert_eq!(shared_target_name(), expected);
    }
}
