use std::collections::BTreeMap;
use std::sync::LazyLock;

use mutualzz_protocol::ApiTypographyLevel;

use super::base_themes::BASE_TYPOGRAPHY_LEVELS_JSON;

pub const TEXT_SCALE_MIN: u32 = 80;
pub const TEXT_SCALE_MAX: u32 = 130;
pub const TEXT_SCALE_STEP: u32 = 5;
pub const TEXT_SCALE_DEFAULT: u32 = 100;

pub static BASE_TYPOGRAPHY_LEVELS: LazyLock<BTreeMap<String, ApiTypographyLevel>> =
    LazyLock::new(|| {
        serde_json::from_str(BASE_TYPOGRAPHY_LEVELS_JSON)
            .expect("generated base typography levels JSON is valid")
    });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypographyGroup {
    Body,
    Label,
    Title,
    Heading,
    Display,
}

impl TypographyGroup {
    pub const ORDER: [Self; 5] = [
        Self::Body,
        Self::Label,
        Self::Title,
        Self::Heading,
        Self::Display,
    ];

    pub fn levels(self) -> &'static [&'static str] {
        match self {
            Self::Body => &["body-xs", "body-sm", "body-md", "body-lg"],
            Self::Label => &["label-xs", "label-sm"],
            Self::Title => &["title-sm", "title-md", "title-lg"],
            Self::Heading => &["h1", "h2", "h3", "h4", "h5", "h6"],
            Self::Display => &["display-xs", "display-sm", "display-md", "display-lg"],
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Body => "settings:themeCreator.textSizes.body",
            Self::Label => "settings:themeCreator.textSizes.label",
            Self::Title => "settings:themeCreator.textSizes.title",
            Self::Heading => "settings:themeCreator.textSizes.heading",
            Self::Display => "settings:themeCreator.textSizes.display",
        }
    }

    pub fn description_key(self) -> &'static str {
        match self {
            Self::Body => "settings:themeCreator.textSizes.bodyDescription",
            Self::Label => "settings:themeCreator.textSizes.labelDescription",
            Self::Title => "settings:themeCreator.textSizes.titleDescription",
            Self::Heading => "settings:themeCreator.textSizes.headingDescription",
            Self::Display => "settings:themeCreator.textSizes.displayDescription",
        }
    }

    fn largest_level(self) -> &'static str {
        self.levels()
            .iter()
            .copied()
            .max_by(|first, second| base_font_size(first).total_cmp(&base_font_size(second)))
            .expect("every group has levels")
    }
}

pub fn base_font_size(level: &str) -> f64 {
    BASE_TYPOGRAPHY_LEVELS
        .get(level)
        .and_then(|style| style.font_size)
        .expect("every typography level has a base font size")
}

pub fn read_text_scale(
    levels: Option<&BTreeMap<String, ApiTypographyLevel>>,
    group: TypographyGroup,
) -> u32 {
    let reference_level = group.largest_level();
    let base_size = base_font_size(reference_level);
    let current_size = levels
        .and_then(|levels| levels.get(reference_level))
        .and_then(|style| style.font_size)
        .unwrap_or(base_size);
    let step = f64::from(TEXT_SCALE_STEP);
    ((current_size / base_size * 100.0 / step).round() * step) as u32
}

pub fn scaled_levels(
    levels: Option<&BTreeMap<String, ApiTypographyLevel>>,
    group: TypographyGroup,
    scale_percent: u32,
) -> BTreeMap<String, ApiTypographyLevel> {
    let mut next = levels.cloned().unwrap_or_default();
    for level in group.levels() {
        let base = &BASE_TYPOGRAPHY_LEVELS[*level];
        let existing = next.get(*level);
        let merged = ApiTypographyLevel {
            font_size: Some((base_font_size(level) * f64::from(scale_percent) / 100.0).round()),
            line_height: existing
                .and_then(|style| style.line_height.clone())
                .or_else(|| base.line_height.clone()),
            font_weight: existing
                .and_then(|style| style.font_weight.clone())
                .or_else(|| base.font_weight.clone()),
            letter_spacing: existing
                .and_then(|style| style.letter_spacing.clone())
                .or_else(|| base.letter_spacing.clone()),
        };
        next.insert((*level).to_owned(), merged);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_level_has_a_base_size() {
        for group in TypographyGroup::ORDER {
            for level in group.levels() {
                assert!(base_font_size(level) > 0.0, "{level}");
            }
        }
    }

    #[test]
    fn untouched_levels_read_as_one_hundred_percent() {
        for group in TypographyGroup::ORDER {
            assert_eq!(read_text_scale(None, group), TEXT_SCALE_DEFAULT);
        }
    }

    #[test]
    fn scaling_reads_back_and_returns_to_base_without_drift() {
        let larger = scaled_levels(None, TypographyGroup::Heading, 120);
        assert_eq!(
            read_text_scale(Some(&larger), TypographyGroup::Heading),
            120
        );
        let smaller = scaled_levels(Some(&larger), TypographyGroup::Heading, 85);
        let restored = scaled_levels(Some(&smaller), TypographyGroup::Heading, 100);
        for level in TypographyGroup::Heading.levels() {
            assert_eq!(restored[*level].font_size, Some(base_font_size(level)));
        }
        assert!(!restored.contains_key("body-md"));
    }

    #[test]
    fn scaling_keeps_the_other_level_properties() {
        let scaled = scaled_levels(None, TypographyGroup::Body, 110);
        let body_md = &scaled["body-md"];
        assert_eq!(
            body_md.line_height,
            BASE_TYPOGRAPHY_LEVELS["body-md"].line_height
        );
        assert_eq!(body_md.font_size, Some(18.0));
    }
}
