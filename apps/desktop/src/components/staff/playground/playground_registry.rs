#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaygroundGroup {
    Actions,
    Inputs,
    Selection,
    Feedback,
    DataDisplay,
    Layout,
    Overlays,
}

impl PlaygroundGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::Actions => "Actions",
            Self::Inputs => "Inputs",
            Self::Selection => "Selection",
            Self::Feedback => "Feedback",
            Self::DataDisplay => "Data display",
            Self::Layout => "Layout",
            Self::Overlays => "Overlays",
        }
    }
}

pub const PLAYGROUND_GROUPS: [PlaygroundGroup; 7] = [
    PlaygroundGroup::Actions,
    PlaygroundGroup::Inputs,
    PlaygroundGroup::Selection,
    PlaygroundGroup::Feedback,
    PlaygroundGroup::DataDisplay,
    PlaygroundGroup::Layout,
    PlaygroundGroup::Overlays,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaygroundEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub group: PlaygroundGroup,
}

const fn entry(id: &'static str, name: &'static str, group: PlaygroundGroup) -> PlaygroundEntry {
    PlaygroundEntry { id, name, group }
}

pub const PLAYGROUND_ENTRIES: [PlaygroundEntry; 27] = [
    entry("button", "Button", PlaygroundGroup::Actions),
    entry("icon-button", "IconButton", PlaygroundGroup::Actions),
    entry("button-group", "ButtonGroup", PlaygroundGroup::Actions),
    entry("input", "Input", PlaygroundGroup::Inputs),
    entry("input-number", "InputNumber", PlaygroundGroup::Inputs),
    entry("input-password", "InputPassword", PlaygroundGroup::Inputs),
    entry("textarea", "Textarea", PlaygroundGroup::Inputs),
    entry("select", "Select", PlaygroundGroup::Inputs),
    entry("input-color", "InputColor", PlaygroundGroup::Inputs),
    entry("checkbox", "Checkbox", PlaygroundGroup::Selection),
    entry("radio", "Radio", PlaygroundGroup::Selection),
    entry("switch", "Switch", PlaygroundGroup::Selection),
    entry("slider", "Slider", PlaygroundGroup::Selection),
    entry(
        "circular-progress",
        "CircularProgress",
        PlaygroundGroup::Feedback,
    ),
    entry(
        "linear-progress",
        "LinearProgress",
        PlaygroundGroup::Feedback,
    ),
    entry("skeleton", "Skeleton", PlaygroundGroup::Feedback),
    entry("typography", "Typography", PlaygroundGroup::DataDisplay),
    entry("avatar", "Avatar", PlaygroundGroup::DataDisplay),
    entry("divider", "Divider", PlaygroundGroup::DataDisplay),
    entry("link", "Link", PlaygroundGroup::DataDisplay),
    entry("paper", "Paper", PlaygroundGroup::DataDisplay),
    entry("list", "List", PlaygroundGroup::DataDisplay),
    entry("stack", "Stack", PlaygroundGroup::Layout),
    entry("tooltip", "Tooltip", PlaygroundGroup::Overlays),
    entry("popover", "Popover", PlaygroundGroup::Overlays),
    entry("modal", "Modal", PlaygroundGroup::Overlays),
    entry("drawer", "Drawer", PlaygroundGroup::Overlays),
];

pub fn find_playground_entry(id: Option<&str>) -> &'static PlaygroundEntry {
    PLAYGROUND_ENTRIES
        .iter()
        .find(|entry| Some(entry.id) == id)
        .unwrap_or(&PLAYGROUND_ENTRIES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_or_missing_ids_fall_back_to_the_first_entry() {
        assert_eq!(find_playground_entry(Some("slider")).name, "Slider");
        assert_eq!(find_playground_entry(Some("nope")).id, "button");
        assert_eq!(find_playground_entry(None).id, "button");
    }

    #[test]
    fn every_group_has_entries() {
        for group in PLAYGROUND_GROUPS {
            assert!(PLAYGROUND_ENTRIES.iter().any(|entry| entry.group == group));
        }
    }
}
