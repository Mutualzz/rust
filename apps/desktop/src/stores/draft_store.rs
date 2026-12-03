use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use gpui::{App, Global};
use mutualzz_client::avatar::CanvasPath;
use mutualzz_client::generate_snowflake;
use mutualzz_client::theme_creator::ThemeDrafts;
use mutualzz_protocol::ApiTheme;
use serde::{Deserialize, Serialize};

use super::persisted;

pub const STORE_FILE: &str = "draft_store.json";
const ATTACHMENT_DIRECTORY: &str = "mutualzz-desktop/draft_attachments";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftAttachment {
    pub path: PathBuf,
    pub name: String,
    pub spoiler: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MessageDraft {
    pub content: String,
    pub sticker_ids: Vec<String>,
    pub attachments: Vec<DraftAttachment>,
}

fn message_draft_key(account_id: &str, channel_id: &str) -> String {
    format!("{account_id}:{channel_id}")
}

fn attachment_directory(account_id: &str, channel_id: &str) -> Option<PathBuf> {
    dirs::data_dir().map(|directory| {
        directory
            .join(ATTACHMENT_DIRECTORY)
            .join(format!("{account_id}_{channel_id}"))
    })
}

fn store_attachments(
    directory: &Path,
    attachments: Vec<DraftAttachment>,
) -> std::io::Result<Vec<DraftAttachment>> {
    fs::create_dir_all(directory)?;
    let mut stored = Vec::new();
    for attachment in attachments {
        let path = if attachment.path.starts_with(directory) {
            attachment.path.clone()
        } else {
            let target = directory.join(format!("{}-{}", generate_snowflake(), attachment.name));
            fs::copy(&attachment.path, &target)?;
            target
        };
        stored.push(DraftAttachment { path, ..attachment });
    }
    for entry in fs::read_dir(directory)?.flatten() {
        let path = entry.path();
        if !stored.iter().any(|attachment| attachment.path == path) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(stored)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AvatarDraft {
    pub id: String,
    pub image: String,
    pub paths: Vec<CanvasPath>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftStore {
    pub avatars: Vec<AvatarDraft>,
    pub messages: BTreeMap<String, MessageDraft>,
    pub themes: ThemeDrafts,
}

impl Global for DraftStore {}

impl DraftStore {
    pub fn save_avatar_draft(&mut self, image: String, paths: Vec<CanvasPath>) -> String {
        let id = generate_snowflake();
        self.avatars.push(AvatarDraft {
            id: id.clone(),
            image,
            paths,
        });
        persisted::save(STORE_FILE, self);
        id
    }

    pub fn delete_avatar_draft(&mut self, id: &str) {
        let before = self.avatars.len();
        self.avatars.retain(|draft| draft.id != id);
        if self.avatars.len() == before {
            eprintln!("Avatar draft does not exist");
            return;
        }
        persisted::save(STORE_FILE, self);
    }

    pub fn avatar_draft(&self, id: &str) -> Option<&AvatarDraft> {
        self.avatars.iter().find(|draft| draft.id == id)
    }

    pub fn save_message_draft(&mut self, account_id: &str, channel_id: &str, draft: MessageDraft) {
        let key = message_draft_key(account_id, channel_id);
        let directory = attachment_directory(account_id, channel_id);
        if draft.content.trim().is_empty()
            && draft.sticker_ids.is_empty()
            && draft.attachments.is_empty()
        {
            if self.messages.remove(&key).is_some() {
                persisted::save(STORE_FILE, self);
            }
            return;
        }
        let mut draft = draft;
        if let Some(directory) = directory.filter(|_| !draft.attachments.is_empty()) {
            match store_attachments(&directory, std::mem::take(&mut draft.attachments)) {
                Ok(stored) => draft.attachments = stored,
                Err(error) => eprintln!("failed to save draft attachments: {error:#}"),
            }
        }
        if self.messages.get(&key) == Some(&draft) {
            return;
        }
        self.messages.insert(key, draft);
        persisted::save(STORE_FILE, self);
    }

    pub fn message_draft(&self, account_id: &str, channel_id: &str) -> Option<&MessageDraft> {
        self.messages
            .get(&message_draft_key(account_id, channel_id))
    }

    pub fn theme_draft_exists(&self, theme: &ApiTheme) -> bool {
        self.themes.exists(theme)
    }

    pub fn save_theme_draft(&mut self, theme: &ApiTheme) {
        if !self.themes.save(theme, generate_snowflake()) {
            eprintln!("Theme draft already exists");
            return;
        }
        persisted::save(STORE_FILE, self);
    }

    pub fn update_theme_draft(&mut self, theme: &ApiTheme) {
        if !self.themes.update(theme) {
            eprintln!("Theme draft does not exist");
            return;
        }
        persisted::save(STORE_FILE, self);
    }

    pub fn delete_theme_draft(&mut self, theme: &ApiTheme) {
        if !self.themes.delete(theme) {
            eprintln!("Theme draft does not exist");
            return;
        }
        persisted::save(STORE_FILE, self);
    }

    pub fn clear(&mut self) {
        self.avatars.clear();
        self.themes.themes.clear();
        persisted::save(STORE_FILE, self);
    }
}

fn prune_draft_attachments(store: &DraftStore) {
    let Some(root) = dirs::data_dir().map(|directory| directory.join(ATTACHMENT_DIRECTORY)) else {
        return;
    };
    let Ok(entries) = fs::read_dir(&root) else {
        return;
    };
    let referenced: Vec<&Path> = store
        .messages
        .values()
        .flat_map(|draft| draft.attachments.iter())
        .map(|attachment| attachment.path.as_path())
        .collect();
    for directory in entries.flatten().map(|entry| entry.path()) {
        let Ok(files) = fs::read_dir(&directory) else {
            continue;
        };
        for file in files.flatten().map(|entry| entry.path()) {
            if !referenced.contains(&file.as_path()) {
                let _ = fs::remove_file(file);
            }
        }
        let _ = fs::remove_dir(&directory);
    }
}

pub fn init(cx: &mut App) {
    let store = persisted::load::<DraftStore>(STORE_FILE);
    prune_draft_attachments(&store);
    cx.set_global(store);
}
