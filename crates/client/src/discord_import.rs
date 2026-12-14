use std::collections::{HashMap, HashSet};

use serde::Deserialize;

pub const CHANNEL_TYPE_VOICE: u8 = 1;
pub const CHANNEL_TYPE_CATEGORY: u8 = 2;
pub const CHANNEL_TYPE_FORUM: u8 = 7;
pub const DEFAULT_MAX_EXPRESSIONS: usize = 100;
pub const SPACE_NAME_MAX_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewChannel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub channel_type: Option<u8>,
    pub topic: Option<String>,
    pub nsfw: bool,
    pub is_private: bool,
    pub parent_id: Option<String>,
}

impl PreviewChannel {
    pub fn is_category(&self) -> bool {
        self.channel_type == Some(CHANNEL_TYPE_CATEGORY)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PreviewImage {
    pub id: String,
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewGuild {
    pub name: String,
    pub icon_url: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PreviewRole {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviousImport {
    pub space_id: String,
    pub last_imported_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub guild: PreviewGuild,
    pub channels: Vec<PreviewChannel>,
    pub roles: Vec<PreviewRole>,
    pub emojis: Vec<PreviewImage>,
    pub stickers: Vec<PreviewImage>,
    #[serde(default)]
    pub max_expressions: Option<usize>,
    #[serde(default)]
    pub skipped_channel_count: usize,
    #[serde(default)]
    pub skipped_sticker_count: usize,
    #[serde(default)]
    pub previous_imports: Vec<PreviousImport>,
}

impl ImportPreview {
    pub fn space_expression_limit(&self) -> usize {
        self.max_expressions.unwrap_or(DEFAULT_MAX_EXPRESSIONS)
    }

    pub fn expression_limit(&self, existing_expression_count: Option<usize>) -> usize {
        let space_limit = self.space_expression_limit();
        existing_expression_count.map_or(space_limit, |existing_count| {
            space_limit.saturating_sub(existing_count)
        })
    }

    pub fn previous_import(&self, space_id: &str) -> Option<&PreviousImport> {
        self.previous_imports
            .iter()
            .find(|previous_import| previous_import.space_id == space_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionKind {
    Channels,
    Roles,
    Emojis,
    Stickers,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportSelection {
    pub channels: HashSet<String>,
    pub roles: HashSet<String>,
    pub emojis: HashSet<String>,
    pub stickers: HashSet<String>,
}

impl ImportSelection {
    pub fn everything(preview: &ImportPreview) -> Self {
        Self {
            channels: preview
                .channels
                .iter()
                .map(|channel| channel.id.clone())
                .collect(),
            roles: preview.roles.iter().map(|role| role.id.clone()).collect(),
            emojis: preview
                .emojis
                .iter()
                .map(|emoji| emoji.id.clone())
                .collect(),
            stickers: preview
                .stickers
                .iter()
                .map(|sticker| sticker.id.clone())
                .collect(),
        }
    }

    pub fn set_mut(&mut self, kind: SelectionKind) -> &mut HashSet<String> {
        match kind {
            SelectionKind::Channels => &mut self.channels,
            SelectionKind::Roles => &mut self.roles,
            SelectionKind::Emojis => &mut self.emojis,
            SelectionKind::Stickers => &mut self.stickers,
        }
    }

    pub fn set(&self, kind: SelectionKind) -> &HashSet<String> {
        match kind {
            SelectionKind::Channels => &self.channels,
            SelectionKind::Roles => &self.roles,
            SelectionKind::Emojis => &self.emojis,
            SelectionKind::Stickers => &self.stickers,
        }
    }

    pub fn toggle(&mut self, kind: SelectionKind, id: &str) {
        let set = self.set_mut(kind);
        if !set.remove(id) {
            set.insert(id.to_owned());
        }
    }

    pub fn toggle_channel(&mut self, preview: &ImportPreview, channel: &PreviewChannel) {
        let include = !self.channels.contains(&channel.id);
        let mut ids = vec![channel.id.clone()];
        if channel.is_category() {
            ids.extend(
                preview
                    .channels
                    .iter()
                    .filter(|child| child.parent_id.as_deref() == Some(channel.id.as_str()))
                    .map(|child| child.id.clone()),
            );
        }
        for id in ids {
            if include {
                self.channels.insert(id);
            } else {
                self.channels.remove(&id);
            }
        }
    }

    pub fn expression_count(&self) -> usize {
        self.emojis.len() + self.stickers.len()
    }

    pub fn has_anything(&self) -> bool {
        !self.channels.is_empty() || !self.roles.is_empty() || self.expression_count() > 0
    }
}

pub fn category_partial(
    preview: &ImportPreview,
    selection: &ImportSelection,
    category: &PreviewChannel,
) -> bool {
    if !category.is_category() {
        return false;
    }
    let children: Vec<&PreviewChannel> = preview
        .channels
        .iter()
        .filter(|child| child.parent_id.as_deref() == Some(category.id.as_str()))
        .collect();
    let any = children
        .iter()
        .any(|child| selection.channels.contains(&child.id));
    let all = children
        .iter()
        .all(|child| selection.channels.contains(&child.id));
    any != all
}

pub fn selected_channel_count(preview: &ImportPreview, selection: &ImportSelection) -> usize {
    preview
        .channels
        .iter()
        .filter(|channel| !channel.is_category() && selection.channels.contains(&channel.id))
        .count()
}

pub fn total_channel_count(preview: &ImportPreview) -> usize {
    preview
        .channels
        .iter()
        .filter(|channel| !channel.is_category())
        .count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportStage {
    Fetching,
    Emojis,
    Space,
    Roles,
    Channels,
    Finishing,
}

pub const IMPORT_STAGES: [(ImportStage, f64); 6] = [
    (ImportStage::Fetching, 5.0),
    (ImportStage::Emojis, 35.0),
    (ImportStage::Space, 5.0),
    (ImportStage::Roles, 15.0),
    (ImportStage::Channels, 30.0),
    (ImportStage::Finishing, 10.0),
];

impl ImportStage {
    pub fn label_key_for(self, existing_space: bool) -> &'static str {
        if existing_space && self == Self::Space {
            return "settings:discordImport.stages.preparingSpace";
        }
        self.label_key()
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Fetching => "settings:discordImport.stages.fetching",
            Self::Emojis => "settings:discordImport.stages.emojis",
            Self::Space => "settings:discordImport.stages.space",
            Self::Roles => "settings:discordImport.stages.roles",
            Self::Channels => "settings:discordImport.stages.channels",
            Self::Finishing => "settings:discordImport.stages.finishing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct StageProgress {
    pub completed: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportProgressPayload {
    pub stage: ImportStage,
    pub completed: u64,
    pub total: u64,
}

pub type ImportProgress = HashMap<ImportStage, StageProgress>;

pub fn stage_done(progress: Option<&StageProgress>) -> bool {
    progress.is_some_and(|progress| progress.completed >= progress.total)
}

pub fn active_stage(progress: &ImportProgress) -> Option<ImportStage> {
    IMPORT_STAGES
        .iter()
        .map(|(stage, _weight)| *stage)
        .find(|stage| !stage_done(progress.get(stage)))
}

pub fn overall_percent(progress: &ImportProgress) -> u64 {
    let total_weight: f64 = IMPORT_STAGES.iter().map(|(_stage, weight)| weight).sum();
    let earned: f64 = IMPORT_STAGES
        .iter()
        .map(|(stage, weight)| match progress.get(stage) {
            None => 0.0,
            Some(stage_progress) if stage_progress.total == 0 => *weight,
            Some(stage_progress) => {
                weight * stage_progress.completed as f64 / stage_progress.total as f64
            }
        })
        .sum();
    ((earned / total_weight * 100.0 + 0.5).floor() as u64).min(100)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResultSpace {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub space: ImportResultSpace,
    pub invite_code: Option<String>,
    #[serde(default)]
    pub skipped_expression_count: usize,
}

pub fn default_space_name(guild_name: &str) -> String {
    let units: Vec<u16> = guild_name
        .encode_utf16()
        .take(SPACE_NAME_MAX_LENGTH)
        .collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, channel_type: u8, parent: Option<&str>) -> PreviewChannel {
        PreviewChannel {
            id: id.to_owned(),
            name: id.to_owned(),
            channel_type: Some(channel_type),
            topic: None,
            nsfw: false,
            is_private: false,
            parent_id: parent.map(str::to_owned),
        }
    }

    fn preview() -> ImportPreview {
        ImportPreview {
            guild: PreviewGuild {
                name: "Guild".to_owned(),
                icon_url: None,
                description: None,
            },
            channels: vec![
                channel("category", CHANNEL_TYPE_CATEGORY, None),
                channel("general", 0, Some("category")),
                channel("voice", CHANNEL_TYPE_VOICE, Some("category")),
                channel("loose", 0, None),
            ],
            roles: Vec::new(),
            emojis: Vec::new(),
            stickers: Vec::new(),
            max_expressions: None,
            skipped_channel_count: 0,
            skipped_sticker_count: 0,
            previous_imports: vec![PreviousImport {
                space_id: "space".to_owned(),
                last_imported_at: "2026-12-03T10:00:00.000Z".to_owned(),
            }],
        }
    }

    #[test]
    fn existing_spaces_only_get_the_room_they_have_left() {
        let preview = preview();
        assert_eq!(preview.expression_limit(None), 100);
        assert_eq!(preview.expression_limit(Some(30)), 70);
        assert_eq!(preview.expression_limit(Some(120)), 0);
    }

    #[test]
    fn previous_imports_are_found_by_space() {
        let preview = preview();
        assert!(preview.previous_import("space").is_some());
        assert!(preview.previous_import("other").is_none());
    }

    #[test]
    fn existing_spaces_show_preparing_instead_of_creating() {
        assert_eq!(
            ImportStage::Space.label_key_for(true),
            "settings:discordImport.stages.preparingSpace"
        );
        assert_eq!(
            ImportStage::Space.label_key_for(false),
            "settings:discordImport.stages.space"
        );
        assert_eq!(
            ImportStage::Roles.label_key_for(true),
            "settings:discordImport.stages.roles"
        );
    }

    #[test]
    fn toggling_a_category_toggles_its_children() {
        let preview = preview();
        let mut selection = ImportSelection::everything(&preview);
        selection.toggle_channel(&preview, &preview.channels[0]);
        assert_eq!(selection.channels.len(), 1);
        assert!(selection.channels.contains("loose"));
        selection.toggle_channel(&preview, &preview.channels[1]);
        assert!(category_partial(&preview, &selection, &preview.channels[0]));
        assert_eq!(selected_channel_count(&preview, &selection), 2);
        assert_eq!(total_channel_count(&preview), 3);
    }

    #[test]
    fn overall_percent_weights_stages_like_electron() {
        let mut progress = ImportProgress::new();
        assert_eq!(overall_percent(&progress), 0);
        assert_eq!(active_stage(&progress), Some(ImportStage::Fetching));
        progress.insert(
            ImportStage::Fetching,
            StageProgress {
                completed: 1,
                total: 1,
            },
        );
        progress.insert(
            ImportStage::Emojis,
            StageProgress {
                completed: 0,
                total: 0,
            },
        );
        progress.insert(
            ImportStage::Space,
            StageProgress {
                completed: 1,
                total: 2,
            },
        );
        assert_eq!(overall_percent(&progress), 43);
        assert_eq!(active_stage(&progress), Some(ImportStage::Space));
    }

    #[test]
    fn default_space_name_is_capped_at_100_units() {
        assert_eq!(default_space_name(&"a".repeat(150)).len(), 100);
        assert_eq!(default_space_name("Guild"), "Guild");
    }
}
