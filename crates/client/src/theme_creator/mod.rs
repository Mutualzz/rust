mod base_themes;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use mutualzz_protocol::ApiTheme;
use serde::{Deserialize, Serialize};

use crate::fonts::{DEFAULT_FONT_FAMILY, extract_primary_font_family};
use crate::theme_adaptation::{apply_adaptive_theme_values, is_dark_color, is_gradient_color};

const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCreatorCategory {
    General,
    Colors,
}

impl ThemeCreatorCategory {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "settings:themeCreator.categories.general",
            Self::Colors => "settings:themeCreator.categories.colors",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCreatorPage {
    Details,
    Base,
    Feedback,
    Typography,
    Adaptive,
}

impl ThemeCreatorPage {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Details => "settings:themeCreator.pages.details",
            Self::Base => "settings:themeCreator.pages.base",
            Self::Feedback => "settings:themeCreator.pages.feedback",
            Self::Typography => "settings:themeCreator.pages.typography",
            Self::Adaptive => "settings:themeCreator.pages.adaptive",
        }
    }
}

pub fn creator_pages(adaptive: bool) -> [(ThemeCreatorCategory, &'static [ThemeCreatorPage]); 2] {
    let colors: &'static [ThemeCreatorPage] = if adaptive {
        &[ThemeCreatorPage::Adaptive]
    } else {
        &[
            ThemeCreatorPage::Base,
            ThemeCreatorPage::Feedback,
            ThemeCreatorPage::Typography,
        ]
    };
    [
        (ThemeCreatorCategory::General, &[ThemeCreatorPage::Details]),
        (ThemeCreatorCategory::Colors, colors),
    ]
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
    serialized.typography.levels = None;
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
        "typography": {
            "fontFamily": serialized.typography.font_family,
            "colors": serialized.typography.colors,
        },
        "backgroundImage": serialized.background_image,
        "wallpaper": serialized.wallpaper,
    })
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
    pub current_category: ThemeCreatorCategory,
    pub current_page: ThemeCreatorPage,
    pub values: ApiTheme,
    pub in_preview: bool,
    pub theme_before_preview: Option<String>,
    pub filters: Vec<ThemeCreatorFilter>,
    pub loaded_type: ThemeCreatorLoadedType,
    pub errors: HashMap<String, String>,
    pub user_interacted: bool,
    pub space_id: Option<String>,
    pub pending_background: Option<PendingBackground>,
    pub clear_background_image: bool,
    prefers_dark: bool,
}

impl ThemeCreatorState {
    pub fn new(prefers_dark: bool) -> Self {
        Self {
            current_category: ThemeCreatorCategory::General,
            current_page: ThemeCreatorPage::Details,
            values: blank_theme(prefers_dark),
            in_preview: false,
            theme_before_preview: None,
            filters: Vec::new(),
            loaded_type: ThemeCreatorLoadedType::Default,
            errors: HashMap::new(),
            user_interacted: false,
            space_id: None,
            pending_background: None,
            clear_background_image: false,
            prefers_dark,
        }
    }

    pub fn name_empty(&self) -> bool {
        self.values.name.trim().is_empty()
    }

    pub fn set_page(&mut self, category: ThemeCreatorCategory, page: ThemeCreatorPage) {
        self.current_category = category;
        self.current_page = page;
    }

    pub fn set_values(&mut self, values: ApiTheme) {
        self.values = serialize_theme(&values);
        self.user_interacted = true;
        if self.loaded_type == ThemeCreatorLoadedType::Default {
            self.loaded_type = ThemeCreatorLoadedType::Custom;
        }
        self.errors.clear();
    }

    pub fn update_values(&mut self, update: impl FnOnce(&mut ApiTheme)) {
        let mut values = self.values.clone();
        update(&mut values);
        self.set_values(values);
    }

    pub fn set_adaptive(&mut self, adaptive: bool) {
        self.update_values(|values| values.adaptive = adaptive);
        self.set_page(ThemeCreatorCategory::General, ThemeCreatorPage::Details);
    }

    pub fn reset_to_base_theme(&mut self) {
        self.values = blank_theme(self.prefers_dark);
        self.loaded_type = ThemeCreatorLoadedType::Default;
        self.user_interacted = false;
        self.errors.clear();
        self.set_page(ThemeCreatorCategory::General, ThemeCreatorPage::Details);
        self.clear_pending_background();
    }

    pub fn load_values(&mut self, theme: &ApiTheme) {
        self.clear_pending_background();
        if self.loaded_type == ThemeCreatorLoadedType::Default {
            let mut values = serialize_theme(theme);
            values.id = String::new();
            values.name = String::new();
            values.description = Some(String::new());
            self.values = values;
            self.user_interacted = false;
            return;
        }
        self.values = serialize_theme(theme);
        self.user_interacted = true;
    }

    pub fn reset_values(&mut self) {
        self.reset_to_base_theme();
        self.theme_before_preview = None;
        self.in_preview = false;
    }

    pub fn reset(&mut self) {
        self.reset_values();
        self.filters.clear();
        self.loaded_type = ThemeCreatorLoadedType::Default;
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
            serialize_theme(&apply_adaptive_theme_values(
                &self.values,
                self.prefers_dark,
            ))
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
            serialize_theme(&apply_adaptive_theme_values(
                &self.values,
                self.prefers_dark,
            ))
        } else {
            serialize_theme(&self.values)
        }
    }

    pub fn start_preview(&mut self, current_theme_id: Option<String>) {
        if self.in_preview {
            return;
        }
        if self.theme_before_preview.is_none() {
            self.theme_before_preview = current_theme_id;
        }
        self.in_preview = true;
    }

    pub fn stop_preview(&mut self) -> Option<String> {
        if !self.in_preview {
            return None;
        }
        self.in_preview = false;
        self.theme_before_preview.take()
    }

    pub fn previews_app_theme(&self) -> bool {
        self.in_preview && self.space_id.is_none()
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
}
