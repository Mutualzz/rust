mod base_themes;
pub mod contrast;
pub mod preview_data;
pub mod typography_groups;
pub mod wallpaper;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use mutualzz_protocol::ApiTheme;
use serde::{Deserialize, Serialize};

use crate::fonts::{DEFAULT_FONT_FAMILY, extract_primary_font_family};
use crate::theme_adaptation::{apply_adaptive_theme_values, is_dark_color, is_gradient_color};
use typography_groups::{TypographyGroup, read_text_scale, scaled_levels};
use wallpaper::{WallpaperKey, wallpaper_value, with_wallpaper_value, without_wallpaper_value};

const HISTORY_LIMIT: usize = 100;
const HISTORY_COALESCE: Duration = Duration::from_millis(400);

const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCreatorPage {
    Library,
    Details,
    Base,
    Wallpaper,
    Feedback,
    Typography,
    Adaptive,
}

impl ThemeCreatorPage {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Library => "settings:themeCreator.pages.library",
            Self::Wallpaper => "settings:themeCreator.pages.wallpaper",
            Self::Details => "settings:themeCreator.pages.details",
            Self::Base => "settings:themeCreator.pages.base",
            Self::Feedback => "settings:themeCreator.pages.feedback",
            Self::Typography => "settings:themeCreator.pages.typography",
            Self::Adaptive => "settings:themeCreator.pages.adaptive",
        }
    }
}

pub fn rail_pages(adaptive: bool) -> &'static [ThemeCreatorPage] {
    if adaptive {
        &[
            ThemeCreatorPage::Library,
            ThemeCreatorPage::Details,
            ThemeCreatorPage::Adaptive,
            ThemeCreatorPage::Wallpaper,
        ]
    } else {
        &[
            ThemeCreatorPage::Library,
            ThemeCreatorPage::Details,
            ThemeCreatorPage::Base,
            ThemeCreatorPage::Wallpaper,
            ThemeCreatorPage::Feedback,
            ThemeCreatorPage::Typography,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCreatorLoadedType {
    Default,
    Draft,
    Custom,
}

impl ThemeCreatorLoadedType {
    pub const ALL: [Self; 3] = [Self::Default, Self::Draft, Self::Custom];

    pub fn value(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Draft => "draft",
            Self::Custom => "custom",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Default => "settings:themeCreator.loadedTypes.default",
            Self::Draft => "settings:themeCreator.loadedTypes.draft",
            Self::Custom => "settings:themeCreator.loadedTypes.custom",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|loaded_type| loaded_type.value() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCreatorFilter {
    Light,
    Dark,
    Adaptive,
    Normal,
    Gradient,
}

impl ThemeCreatorFilter {
    pub const ALL: [Self; 5] = [
        Self::Light,
        Self::Dark,
        Self::Adaptive,
        Self::Normal,
        Self::Gradient,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Light => "settings:themeCreator.filters.light",
            Self::Dark => "settings:themeCreator.filters.dark",
            Self::Adaptive => "settings:themeCreator.filters.adaptive",
            Self::Normal => "settings:themeCreator.filters.normal",
            Self::Gradient => "settings:themeCreator.filters.gradient",
        }
    }

    fn matches(self, theme: &ApiTheme) -> bool {
        match self {
            Self::Light => theme.kind == "light",
            Self::Dark => theme.kind == "dark",
            Self::Normal => theme.style == "normal",
            Self::Gradient => theme.style == "gradient",
            Self::Adaptive => theme.adaptive,
        }
    }
}

pub fn base_theme(prefers_dark: bool) -> ApiTheme {
    let json = if prefers_dark {
        base_themes::BASE_DARK_THEME_JSON
    } else {
        base_themes::BASE_LIGHT_THEME_JSON
    };
    serde_json::from_str(json).expect("generated base theme JSON is valid")
}

pub fn serialize_theme(theme: &ApiTheme) -> ApiTheme {
    let mut serialized = theme.clone();
    serialized.typography.font_family = Some(
        serialized
            .typography
            .font_family
            .as_deref()
            .and_then(extract_primary_font_family)
            .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned()),
    );
    serialized
}

fn blank_theme(prefers_dark: bool) -> ApiTheme {
    let mut theme = serialize_theme(&base_theme(prefers_dark));
    theme.id = String::new();
    theme.name = String::new();
    theme.description = Some(String::new());
    theme
}

pub fn theme_payload(theme: &ApiTheme) -> serde_json::Value {
    let serialized = serialize_theme(theme);
    serde_json::json!({
        "name": serialized.name,
        "description": serialized.description,
        "adaptive": serialized.adaptive,
        "type": serialized.kind,
        "style": serialized.style,
        "colors": serialized.colors,
        "typography": typography_payload(&serialized),
        "backgroundImage": serialized.background_image,
        "wallpaper": serialized.wallpaper,
    })
}

fn typography_payload(theme: &ApiTheme) -> serde_json::Value {
    let mut typography = serde_json::json!({
        "fontFamily": theme.typography.font_family,
        "colors": theme.typography.colors,
    });
    if let Some(levels) = &theme.typography.levels {
        typography["levels"] = serde_json::json!(levels);
    }
    typography
}

pub fn filter_themes<'themes>(
    themes: impl IntoIterator<Item = &'themes ApiTheme>,
    filters: &[ThemeCreatorFilter],
) -> Vec<&'themes ApiTheme> {
    themes
        .into_iter()
        .filter(|theme| filters.is_empty() || filters.iter().any(|filter| filter.matches(theme)))
        .collect()
}

pub fn sort_themes(mut themes: Vec<&ApiTheme>) -> Vec<&ApiTheme> {
    themes.sort_by(|left, right| {
        let priority = |theme: &ApiTheme| BASE_THEME_IDS.iter().position(|id| *id == theme.id);
        match (priority(left), priority(right)) {
            (Some(left_priority), Some(right_priority)) => left_priority.cmp(&right_priority),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
        }
    });
    themes
}

pub fn with_background(theme: &ApiTheme, color: String) -> ApiTheme {
    let mut next = theme.clone();
    next.kind = if is_dark_color(&color) {
        "dark"
    } else {
        "light"
    }
    .to_owned();
    next.style = if is_gradient_color(&color) {
        "gradient"
    } else {
        "normal"
    }
    .to_owned();
    next.colors.background = color;
    next
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingBackground {
    pub path: PathBuf,
}

const BACKGROUND_TYPES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
];

pub fn background_content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    BACKGROUND_TYPES
        .iter()
        .find(|(known, _content_type)| *known == extension)
        .map(|(_known, content_type)| *content_type)
}

pub fn background_file(path: &std::path::Path) -> anyhow::Result<crate::AvatarFile> {
    let content_type = background_content_type(path)
        .ok_or_else(|| anyhow::anyhow!("unsupported background image type"))?;
    Ok(crate::AvatarFile {
        bytes: std::fs::read(path)?,
        filename: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("background")
            .to_owned(),
        content_type: content_type.to_owned(),
    })
}

#[derive(Debug, Clone)]
pub struct ThemeCreatorState {
    pub current_page: ThemeCreatorPage,
    pub values: ApiTheme,
    pub filters: Vec<ThemeCreatorFilter>,
    pub loaded_type: ThemeCreatorLoadedType,
    pub errors: HashMap<String, String>,
    pub user_interacted: bool,
    pub space_id: Option<String>,
    pub pending_background: Option<PendingBackground>,
    pub clear_background_image: bool,
    pub panel_open: bool,
    baseline: ApiTheme,
    past: Vec<ApiTheme>,
    future: Vec<ApiTheme>,
    last_change_at: Option<Instant>,
    prefers_dark: bool,
}

impl ThemeCreatorState {
    pub fn new(prefers_dark: bool) -> Self {
        let values = blank_theme(prefers_dark);
        Self {
            current_page: ThemeCreatorPage::Details,
            baseline: values.clone(),
            values,
            filters: Vec::new(),
            loaded_type: ThemeCreatorLoadedType::Default,
            errors: HashMap::new(),
            user_interacted: false,
            space_id: None,
            pending_background: None,
            clear_background_image: false,
            panel_open: false,
            past: Vec::new(),
            future: Vec::new(),
            last_change_at: None,
            prefers_dark,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.values != self.baseline
            || self.pending_background.is_some()
            || self.clear_background_image
    }

    pub fn mark_saved(&mut self) {
        self.baseline = self.values.clone();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn toggle_page(&mut self, page: ThemeCreatorPage) {
        if self.panel_open && self.current_page == page {
            self.panel_open = false;
            return;
        }
        self.current_page = page;
        self.panel_open = true;
    }

    pub fn close_panel(&mut self) {
        self.panel_open = false;
    }

    pub fn name_empty(&self) -> bool {
        self.values.name.trim().is_empty()
    }

    pub fn set_values(&mut self, values: ApiTheme) {
        self.set_values_at(values, Instant::now());
    }

    fn set_values_at(&mut self, values: ApiTheme, now: Instant) {
        self.record_history(now);
        self.values = serialize_theme(&values);
        self.user_interacted = true;
        if self.loaded_type == ThemeCreatorLoadedType::Default {
            self.loaded_type = ThemeCreatorLoadedType::Custom;
        }
        self.errors.clear();
    }

    fn record_history(&mut self, now: Instant) {
        let coalesces = self
            .last_change_at
            .is_some_and(|last_change| now.duration_since(last_change) < HISTORY_COALESCE);
        if !coalesces {
            self.past.push(self.values.clone());
            if self.past.len() > HISTORY_LIMIT {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.last_change_at = Some(now);
    }

    pub fn undo(&mut self) {
        let Some(previous) = self.past.pop() else {
            return;
        };
        let current = std::mem::replace(&mut self.values, previous);
        self.future.insert(0, current);
        self.after_history_step();
    }

    pub fn redo(&mut self) {
        if self.future.is_empty() {
            return;
        }
        let next = self.future.remove(0);
        let current = std::mem::replace(&mut self.values, next);
        self.past.push(current);
        self.after_history_step();
    }

    fn after_history_step(&mut self) {
        self.last_change_at = None;
        self.errors.clear();
    }

    pub fn clear_history(&mut self) {
        self.past.clear();
        self.future.clear();
        self.last_change_at = None;
    }

    pub fn update_values(&mut self, update: impl FnOnce(&mut ApiTheme)) {
        let mut values = self.values.clone();
        update(&mut values);
        self.set_values(values);
    }

    pub fn set_background(&mut self, color: String) {
        self.set_values(with_background(&self.values, color));
    }

    pub fn wallpaper_value(&self, key: WallpaperKey) -> Option<u8> {
        wallpaper_value(self.values.wallpaper.as_ref(), key)
    }

    pub fn set_wallpaper_value(&mut self, key: WallpaperKey, value: u8) {
        let wallpaper = with_wallpaper_value(self.values.wallpaper.as_ref(), key, value);
        self.update_values(|values| values.wallpaper = Some(wallpaper));
    }

    pub fn reset_wallpaper_value(&mut self, key: WallpaperKey) {
        let wallpaper = without_wallpaper_value(self.values.wallpaper.as_ref(), key);
        self.update_values(|values| values.wallpaper = wallpaper);
    }

    pub fn text_scale(&self, group: TypographyGroup) -> u32 {
        read_text_scale(self.values.typography.levels.as_ref(), group)
    }

    pub fn set_text_scale(&mut self, group: TypographyGroup, scale_percent: u32) {
        let levels = scaled_levels(self.values.typography.levels.as_ref(), group, scale_percent);
        self.update_values(|values| values.typography.levels = Some(levels));
    }

    pub fn set_space_id(&mut self, space_id: Option<String>) {
        if self.space_id == space_id {
            return;
        }
        self.space_id = space_id;
        self.reset_to_base_theme();
    }

    pub fn open_theme(&mut self, theme: &ApiTheme, source: ThemeCreatorLoadedType) {
        self.loaded_type = source;
        self.load_values(theme);
    }

    pub fn adapted_values(&self) -> ApiTheme {
        apply_adaptive_theme_values(&self.values)
    }

    pub fn reset_to_base_theme(&mut self) {
        self.clear_history();
        self.values = blank_theme(self.prefers_dark);
        self.loaded_type = ThemeCreatorLoadedType::Default;
        self.user_interacted = false;
        self.errors.clear();
        self.current_page = ThemeCreatorPage::Details;
        self.clear_pending_background();
        self.mark_saved();
    }

    pub fn load_values(&mut self, theme: &ApiTheme) {
        self.clear_pending_background();
        self.clear_history();
        if self.loaded_type == ThemeCreatorLoadedType::Default {
            let mut values = serialize_theme(theme);
            values.id = String::new();
            values.name = String::new();
            values.description = Some(String::new());
            self.values = values;
            self.user_interacted = false;
        } else {
            self.values = serialize_theme(theme);
            self.user_interacted = true;
        }
        self.mark_saved();
    }

    pub fn toggle_filter(&mut self, filter: ThemeCreatorFilter) {
        match self.filters.iter().position(|existing| *existing == filter) {
            Some(index) => {
                self.filters.remove(index);
            }
            None => self.filters.push(filter),
        }
    }

    pub fn set_pending_background(&mut self, path: Option<PathBuf>) {
        self.pending_background = path.map(|path| PendingBackground { path });
        self.clear_background_image = false;
        self.user_interacted = true;
    }

    pub fn mark_clear_background_image(&mut self) {
        self.pending_background = None;
        self.clear_background_image = true;
        self.user_interacted = true;
    }

    pub fn clear_pending_background(&mut self) {
        self.pending_background = None;
        self.clear_background_image = false;
    }

    pub fn owned_by(&self, account_id: Option<&str>) -> bool {
        if self.values.id.is_empty() {
            return false;
        }
        let authored = account_id.is_some() && self.values.author_id.as_deref() == account_id;
        let space_owned = self.space_id.is_some() && self.values.space_id == self.space_id;
        authored || space_owned
    }

    pub fn preview_values(&self) -> ApiTheme {
        let mut values = if self.values.adaptive {
            serialize_theme(&apply_adaptive_theme_values(&self.values))
        } else {
            self.values.clone()
        };
        if self.clear_background_image {
            values.background_image = None;
        }
        values
    }

    pub fn save_values(&self) -> ApiTheme {
        if self.values.adaptive {
            serialize_theme(&apply_adaptive_theme_values(&self.values))
        } else {
            serialize_theme(&self.values)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeDrafts {
    #[serde(default)]
    pub themes: BTreeMap<String, ApiTheme>,
}

impl ThemeDrafts {
    fn find_by_name(&self, name: &str) -> Option<&String> {
        self.themes
            .iter()
            .find(|(_id, draft)| draft.name == name)
            .map(|(id, _draft)| id)
    }

    pub fn exists(&self, theme: &ApiTheme) -> bool {
        self.find_by_name(&theme.name).is_some()
    }

    pub fn save(&mut self, theme: &ApiTheme, id: String) -> bool {
        if self.exists(theme) {
            return false;
        }
        let mut draft = theme.clone();
        draft.id = id.clone();
        self.themes.insert(id, draft);
        true
    }

    pub fn update(&mut self, theme: &ApiTheme) -> bool {
        let Some(id) = self.find_by_name(&theme.name).cloned() else {
            return false;
        };
        let mut draft = theme.clone();
        draft.id = id.clone();
        self.themes.insert(id, draft);
        true
    }

    pub fn delete(&mut self, theme: &ApiTheme) -> bool {
        let Some(id) = self.find_by_name(&theme.name).cloned() else {
            return false;
        };
        self.themes.remove(&id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, id: &str, kind: &str, style: &str, adaptive: bool) -> ApiTheme {
        let mut theme = base_theme(true);
        theme.id = id.to_owned();
        theme.name = name.to_owned();
        theme.kind = kind.to_owned();
        theme.style = style.to_owned();
        theme.adaptive = adaptive;
        theme
    }

    #[test]
    fn creator_starts_from_the_preferred_base_theme_with_blank_details() {
        let state = ThemeCreatorState::new(true);
        let base = base_theme(true);
        assert_eq!(state.values.id, "");
        assert_eq!(state.values.name, "");
        assert_eq!(state.values.colors, base.colors);
        assert_eq!(
            state.values.typography.font_family.as_deref(),
            Some("Rubik")
        );
        assert!(state.name_empty());
        assert_eq!(state.loaded_type, ThemeCreatorLoadedType::Default);
    }

    #[test]
    fn editing_marks_interaction_and_leaves_default_mode() {
        let mut state = ThemeCreatorState::new(false);
        state.errors.insert("name".to_owned(), "bad".to_owned());
        state.update_values(|values| values.name = "Mine".to_owned());
        assert!(state.user_interacted);
        assert_eq!(state.loaded_type, ThemeCreatorLoadedType::Custom);
        assert!(state.errors.is_empty());
    }

    #[test]
    fn loading_in_default_mode_copies_colors_but_clears_identity() {
        let mut state = ThemeCreatorState::new(true);
        let source = named("Ocean", "7", "dark", "normal", false);
        state.load_values(&source);
        assert_eq!(state.values.id, "");
        assert_eq!(state.values.name, "");
        assert!(!state.user_interacted);
        state.loaded_type = ThemeCreatorLoadedType::Custom;
        state.load_values(&source);
        assert_eq!(state.values.id, "7");
        assert!(state.user_interacted);
    }

    #[test]
    fn background_sets_type_and_style_like_electron() {
        let base = base_theme(true);
        let light = with_background(&base, "#f5f0e6".to_owned());
        assert_eq!(
            (light.kind.as_str(), light.style.as_str()),
            ("light", "normal")
        );
        let gradient =
            with_background(&base, "linear-gradient(90deg, #000000, #ffffff)".to_owned());
        assert_eq!(
            (gradient.kind.as_str(), gradient.style.as_str()),
            ("dark", "gradient")
        );
    }

    #[test]
    fn filters_match_any_and_sort_puts_base_themes_first() {
        let themes = vec![
            named("Zeta", "3", "dark", "gradient", false),
            named("Light", "baseLight", "light", "normal", false),
            named("alpha", "4", "light", "normal", true),
            named("Dark", "baseDark", "dark", "normal", false),
        ];
        let sorted: Vec<&str> = sort_themes(filter_themes(&themes, &[]))
            .into_iter()
            .map(|theme| theme.id.as_str())
            .collect();
        assert_eq!(sorted, ["baseDark", "baseLight", "4", "3"]);
        let filtered: Vec<&str> = filter_themes(
            &themes,
            &[ThemeCreatorFilter::Gradient, ThemeCreatorFilter::Adaptive],
        )
        .into_iter()
        .map(|theme| theme.id.as_str())
        .collect();
        assert_eq!(filtered, ["3", "4"]);
    }

    #[test]
    fn drafts_are_keyed_by_name() {
        let mut drafts = ThemeDrafts::default();
        let theme = named("Draft", "", "dark", "normal", false);
        assert!(drafts.save(&theme, "100".to_owned()));
        assert!(!drafts.save(&theme, "101".to_owned()));
        assert!(drafts.exists(&theme));
        let mut edited = theme.clone();
        edited.colors.primary = "#123456".to_owned();
        assert!(drafts.update(&edited));
        assert_eq!(drafts.themes["100"].colors.primary, "#123456");
        assert_eq!(drafts.themes["100"].id, "100");
        assert!(drafts.delete(&theme));
        assert!(drafts.themes.is_empty());
    }

    #[test]
    fn ownership_needs_an_id_and_the_author_or_space() {
        let mut state = ThemeCreatorState::new(true);
        state.values.author_id = Some("1".to_owned());
        assert!(!state.owned_by(Some("1")));
        state.values.id = "9".to_owned();
        assert!(state.owned_by(Some("1")));
        assert!(!state.owned_by(Some("2")));
        state.space_id = Some("5".to_owned());
        state.values.space_id = Some("5".to_owned());
        assert!(state.owned_by(Some("2")));
    }

    #[test]
    fn payload_only_carries_validated_fields() {
        let payload = theme_payload(&named("Mine", "8", "dark", "normal", false));
        let keys: Vec<&str> = payload
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert!(!keys.contains(&"id"));
        assert_eq!(payload["typography"]["fontFamily"], "Rubik");
        assert_eq!(payload["wallpaper"], serde_json::Value::Null);
    }

    fn renamed(state: &mut ThemeCreatorState, name: &str, now: Instant) {
        let mut values = state.values.clone();
        values.name = name.to_owned();
        state.set_values_at(values, now);
    }

    #[test]
    fn changes_within_the_coalesce_window_undo_as_one_step() {
        let mut state = ThemeCreatorState::new(true);
        let start = Instant::now();
        renamed(&mut state, "A", start);
        renamed(&mut state, "AB", start + Duration::from_millis(100));
        renamed(&mut state, "ABC", start + Duration::from_millis(300));
        renamed(&mut state, "Later", start + Duration::from_millis(900));
        state.undo();
        assert_eq!(state.values.name, "ABC");
        state.undo();
        assert_eq!(state.values.name, "");
        assert!(!state.can_undo());
        state.redo();
        state.redo();
        assert_eq!(state.values.name, "Later");
        assert!(!state.can_redo());
    }

    #[test]
    fn a_new_edit_clears_redo_and_history_is_capped() {
        let mut state = ThemeCreatorState::new(true);
        let start = Instant::now();
        for step in 0..(HISTORY_LIMIT + 20) {
            renamed(
                &mut state,
                &step.to_string(),
                start + Duration::from_secs(step as u64),
            );
        }
        assert_eq!(state.past.len(), HISTORY_LIMIT);
        state.undo();
        assert!(state.can_redo());
        renamed(&mut state, "fresh", start + Duration::from_secs(10_000));
        assert!(!state.can_redo());
    }

    #[test]
    fn loading_or_resetting_clears_history_and_marks_the_baseline() {
        let mut state = ThemeCreatorState::new(true);
        state.update_values(|values| values.name = "Edited".to_owned());
        assert!(state.is_dirty());
        state.open_theme(
            &named("Ocean", "7", "dark", "normal", false),
            ThemeCreatorLoadedType::Custom,
        );
        assert!(!state.can_undo());
        assert!(!state.is_dirty());
        state.set_pending_background(Some(PathBuf::from("wall.png")));
        assert!(state.is_dirty());
        state.reset_to_base_theme();
        assert!(!state.is_dirty());
        assert_eq!(state.values.id, "");
    }

    #[test]
    fn rail_pages_toggle_the_side_panel() {
        let mut state = ThemeCreatorState::new(true);
        assert!(!state.panel_open);
        state.toggle_page(ThemeCreatorPage::Wallpaper);
        assert!(state.panel_open);
        assert_eq!(state.current_page, ThemeCreatorPage::Wallpaper);
        state.toggle_page(ThemeCreatorPage::Library);
        assert!(state.panel_open);
        state.toggle_page(ThemeCreatorPage::Library);
        assert!(!state.panel_open);
        assert!(rail_pages(true).contains(&ThemeCreatorPage::Wallpaper));
        assert!(!rail_pages(true).contains(&ThemeCreatorPage::Base));
    }

    #[test]
    fn switching_space_context_starts_from_the_base_theme() {
        let mut state = ThemeCreatorState::new(true);
        state.open_theme(
            &named("Space", "9", "dark", "normal", false),
            ThemeCreatorLoadedType::Custom,
        );
        state.set_space_id(None);
        assert_eq!(state.values.id, "9");
        state.set_space_id(Some("5".to_owned()));
        assert_eq!(state.values.id, "");
        assert_eq!(state.space_id.as_deref(), Some("5"));
    }

    #[test]
    fn wallpaper_and_text_scale_edits_are_undoable_and_saved() {
        let mut state = ThemeCreatorState::new(true);
        state.set_wallpaper_value(WallpaperKey::Blur, 12);
        assert_eq!(state.wallpaper_value(WallpaperKey::Blur), Some(12));
        state.reset_wallpaper_value(WallpaperKey::Blur);
        assert_eq!(state.values.wallpaper, None);
        state.clear_history();
        state.set_text_scale(TypographyGroup::Body, 110);
        assert_eq!(state.text_scale(TypographyGroup::Body), 110);
        let payload = theme_payload(&state.values);
        assert_eq!(payload["typography"]["levels"]["body-md"]["fontSize"], 18.0);
        state.undo();
        assert_eq!(state.text_scale(TypographyGroup::Body), 100);
        assert!(
            theme_payload(&state.values)["typography"]
                .get("levels")
                .is_none()
        );
    }
}
