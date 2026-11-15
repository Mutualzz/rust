use keyring::{Entry, Error};

const SERVICE: &str = "mutualzz-desktop";
const ACCOUNT: &str = "session-token";

fn entry() -> Option<Entry> {
    Entry::new(SERVICE, ACCOUNT)
        .inspect_err(|error| eprintln!("credential store unavailable: {error}"))
        .ok()
}

pub fn load() -> Option<String> {
    match entry()?.get_password() {
        Ok(token) if !token.is_empty() => Some(token),
        Ok(_) | Err(Error::NoEntry) => None,
        Err(error) => {
            eprintln!("failed to read saved token: {error}");
            None
        }
    }
}

pub fn save(token: &str) {
    let Some(entry) = entry() else {
        return;
    };
    if let Err(error) = entry.set_password(token) {
        eprintln!("failed to save token: {error}");
    }
}

pub fn clear() {
    let Some(entry) = entry() else {
        return;
    };
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => {}
        Err(error) => eprintln!("failed to delete saved token: {error}"),
    }
}
