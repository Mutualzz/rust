use gpui_phosphor::IconName;

use crate::components::settings::SettingsAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsSubcategory {
    pub id: &'static str,
    pub title_key: &'static str,
    pub description_key: Option<&'static str>,
}

impl SettingsSubcategory {
    pub fn new(id: &'static str, title_key: &'static str) -> Self {
        Self {
            id,
            title_key,
            description_key: None,
        }
    }

    pub fn description(mut self, description_key: &'static str) -> Self {
        self.description_key = Some(description_key);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsPage {
    pub id: &'static str,
    pub title_key: &'static str,
    pub description_key: Option<&'static str>,
    pub icon: IconName,
    pub icon_turns: f32,
    pub full_width: bool,
    pub stacked: bool,
    pub subcategories: Vec<SettingsSubcategory>,
}

impl SettingsPage {
    pub fn new(id: &'static str, title_key: &'static str, icon: IconName) -> Self {
        Self {
            id,
            title_key,
            description_key: None,
            icon,
            icon_turns: 0.0,
            full_width: false,
            stacked: false,
            subcategories: Vec::new(),
        }
    }

    pub fn description(mut self, description_key: &'static str) -> Self {
        self.description_key = Some(description_key);
        self
    }

    pub fn icon_turns(mut self, turns: f32) -> Self {
        self.icon_turns = turns;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    pub fn subcategories(mut self, subcategories: Vec<SettingsSubcategory>) -> Self {
        self.subcategories = subcategories;
        self
    }

    pub fn is_stacked(&self) -> bool {
        self.stacked && self.subcategories.len() > 1
    }

    pub fn unfolds(&self) -> bool {
        self.subcategories.len() > 1
    }

    pub fn find_subcategory(&self, subcategory_id: Option<&str>) -> Option<SettingsSubcategory> {
        self.subcategories
            .iter()
            .find(|subcategory| Some(subcategory.id) == subcategory_id)
            .or_else(|| self.subcategories.first())
            .copied()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsCategory {
    pub id: &'static str,
    pub title_key: Option<&'static str>,
    pub pages: Vec<SettingsPage>,
}

impl SettingsCategory {
    pub fn new(
        id: &'static str,
        title_key: Option<&'static str>,
        pages: Vec<SettingsPage>,
    ) -> Self {
        Self {
            id,
            title_key,
            pages,
        }
    }
}

pub fn without_empty_categories(categories: Vec<SettingsCategory>) -> Vec<SettingsCategory> {
    categories
        .into_iter()
        .filter(|category| !category.pages.is_empty())
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsLocation {
    pub page: SettingsPage,
    pub subcategory: Option<SettingsSubcategory>,
}

impl SettingsLocation {
    pub fn address(&self) -> String {
        match &self.subcategory {
            Some(subcategory) => format!("{}/{}", self.page.id, subcategory.id),
            None => self.page.id.to_owned(),
        }
    }

    pub fn scroll_area(&self) -> String {
        if self.page.is_stacked() {
            self.page.id.to_owned()
        } else {
            self.address()
        }
    }

    pub fn rendered(&self) -> Vec<SettingsLocation> {
        if !self.page.is_stacked() {
            return vec![self.clone()];
        }
        self.page
            .subcategories
            .iter()
            .map(|subcategory| SettingsLocation {
                page: self.page.clone(),
                subcategory: Some(*subcategory),
            })
            .collect()
    }
}

pub type SettingsAliases = &'static [(&'static str, &'static str)];

pub fn resolve_settings_location(
    categories: &[SettingsCategory],
    address: &str,
    aliases: SettingsAliases,
) -> Option<SettingsLocation> {
    let address = aliases
        .iter()
        .find(|(alias, _target)| *alias == address)
        .map_or(address, |(_alias, target)| *target);
    let (page_id, subcategory_id) = match address.split_once('/') {
        Some((page_id, subcategory_id)) => (page_id, Some(subcategory_id)),
        None => (address, None),
    };
    let mut pages = categories.iter().flat_map(|category| &category.pages);
    if let Some(page) = pages.clone().find(|page| page.id == page_id) {
        return Some(SettingsLocation {
            subcategory: page.find_subcategory(subcategory_id),
            page: page.clone(),
        });
    }
    let page = pages.next()?;
    Some(SettingsLocation {
        subcategory: page.find_subcategory(None),
        page: page.clone(),
    })
}

#[derive(Clone)]
pub struct SettingsDraft {
    pub saving: bool,
    pub can_save: bool,
    pub on_save: SettingsAction,
    pub on_reset: SettingsAction,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn categories() -> Vec<SettingsCategory> {
        without_empty_categories(vec![
            SettingsCategory::new("empty", None, Vec::new()),
            SettingsCategory::new(
                "first",
                None,
                vec![SettingsPage::new("plain", "plain", IconName::X)],
            ),
            SettingsCategory::new(
                "second",
                None,
                vec![
                    SettingsPage::new("stacked", "stacked", IconName::X)
                        .stacked()
                        .subcategories(vec![
                            SettingsSubcategory::new("one", "one"),
                            SettingsSubcategory::new("two", "two"),
                        ]),
                ],
            ),
        ])
    }

    fn address(address: &str) -> String {
        resolve_settings_location(&categories(), address, &[("old", "stacked/two")])
            .expect("a visible page")
            .address()
    }

    #[test]
    fn addresses_resolve_to_visible_pages() {
        assert_eq!(address("plain"), "plain");
        assert_eq!(address("stacked"), "stacked/one");
        assert_eq!(address("stacked/two"), "stacked/two");
        assert_eq!(address("stacked/missing"), "stacked/one");
        assert_eq!(address("old"), "stacked/two");
        assert_eq!(address("missing"), "plain");
        assert_eq!(address(""), "plain");
        assert!(resolve_settings_location(&[], "plain", &[]).is_none());
    }

    #[test]
    fn stacked_pages_render_every_subcategory_in_one_scroll_area() {
        let location =
            resolve_settings_location(&categories(), "stacked/two", &[]).expect("a visible page");
        assert_eq!(location.scroll_area(), "stacked");
        let rendered: Vec<String> = location
            .rendered()
            .iter()
            .map(SettingsLocation::address)
            .collect();
        assert_eq!(rendered, vec!["stacked/one", "stacked/two"]);
    }
}
