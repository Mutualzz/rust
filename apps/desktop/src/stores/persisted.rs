use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

const STORE_DIRECTORY: &str = "mutualzz-desktop";

fn store_path(file_name: &str) -> Option<PathBuf> {
    dirs::data_dir().map(|directory| directory.join(STORE_DIRECTORY).join(file_name))
}

pub fn load<Store: DeserializeOwned + Default>(file_name: &str) -> Store {
    store_path(file_name)
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

pub fn save<Store: Serialize>(file_name: &str, store: &Store) {
    let Some(path) = store_path(file_name) else {
        return;
    };
    let result = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| {
            serde_json::to_string(store)
                .map_err(std::io::Error::other)
                .and_then(|contents| {
                    let temporary = path.with_extension("json.tmp");
                    fs::write(&temporary, contents)?;
                    fs::rename(&temporary, &path)
                })
        });
    if let Err(error) = result {
        eprintln!("failed to save {file_name}: {error:#}");
    }
}
