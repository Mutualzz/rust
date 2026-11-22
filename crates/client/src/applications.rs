use serde::Deserialize;

pub const MAX_APPLICATIONS_PER_USER: usize = 25;
pub const APPLICATION_NAME_MAX_LENGTH: usize = 32;
pub const APPLICATION_DESCRIPTION_MAX_LENGTH: usize = 400;
pub const APPLICATION_NAME_MIN_LENGTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Application {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub fn application_name_valid(name: &str) -> bool {
    name.trim().chars().count() >= APPLICATION_NAME_MIN_LENGTH
}

pub fn application_dirty(application: &Application, name: &str, description: &str) -> bool {
    name != application.name
        || description.trim() != application.description.as_deref().unwrap_or_default()
}

pub fn description_patch(description: &str) -> Option<String> {
    let trimmed = description.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn application(description: Option<&str>) -> Application {
        Application {
            id: "1".to_owned(),
            name: "Game".to_owned(),
            icon: None,
            description: description.map(str::to_owned),
        }
    }

    #[test]
    fn dirty_compares_name_exactly_and_description_trimmed() {
        let saved = application(Some("Hello"));
        assert!(!application_dirty(&saved, "Game", " Hello "));
        assert!(application_dirty(&saved, "Game ", "Hello"));
        assert!(application_dirty(&saved, "Game", "Bye"));
        assert!(!application_dirty(&application(None), "Game", "  "));
    }

    #[test]
    fn names_need_two_characters_after_trimming() {
        assert!(!application_name_valid(" a "));
        assert!(application_name_valid("ab"));
    }

    #[test]
    fn blank_description_is_sent_as_null() {
        assert_eq!(description_patch("  "), None);
        assert_eq!(description_patch(" hi "), Some("hi".to_owned()));
    }
}
