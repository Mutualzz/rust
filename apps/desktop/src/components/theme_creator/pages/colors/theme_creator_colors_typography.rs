use gpui::{AnyElement, App};
use mutualzz_client::theme_creator::contrast::{ContrastTextColor, find_contrast_issue};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ApiThemeTypographyColors;

use super::super::super::ThemeCreatorPage;
use super::super::{ColorField, color_field, font_field, hint_lines, page_stack, text_sizes};
use crate::components::profile::editor::profile_inspector_field::profile_inspector_group;
use crate::stores::theme_creator_store;

struct TextColorField {
    id: &'static str,
    label_key: &'static str,
    hint_keys: &'static [&'static str],
    text_color: ContrastTextColor,
    slot: fn(&mut ApiThemeTypographyColors) -> &mut String,
}

const TEXT_COLOR_FIELDS: [TextColorField; 4] = [
    TextColorField {
        id: "theme-creator-text-primary",
        label_key: "settings:themeCreator.colors.primaryText",
        hint_keys: &[
            "settings:themeCreator.colors.primaryTextDescription",
            "settings:themeCreator.colors.primaryTextHint",
        ],
        text_color: ContrastTextColor::Primary,
        slot: |colors| &mut colors.primary,
    },
    TextColorField {
        id: "theme-creator-text-secondary",
        label_key: "settings:themeCreator.colors.secondaryText",
        hint_keys: &["settings:themeCreator.colors.secondaryTextDescription"],
        text_color: ContrastTextColor::Secondary,
        slot: |colors| &mut colors.secondary,
    },
    TextColorField {
        id: "theme-creator-text-accent",
        label_key: "settings:themeCreator.colors.accentText",
        hint_keys: &["settings:themeCreator.colors.accentTextDescription"],
        text_color: ContrastTextColor::Accent,
        slot: |colors| &mut colors.accent,
    },
    TextColorField {
        id: "theme-creator-text-muted",
        label_key: "settings:themeCreator.colors.mutedText",
        hint_keys: &["settings:themeCreator.colors.mutedTextDescription"],
        text_color: ContrastTextColor::Muted,
        slot: |colors| &mut colors.muted,
    },
];

pub(super) fn ratio_text(ratio: f64) -> String {
    format!("{ratio:.1}")
}

pub(super) fn target_text(target: f64) -> String {
    if target.fract() == 0.0 {
        format!("{target:.0}")
    } else {
        format!("{target}")
    }
}

fn contrast_warning(text_color: ContrastTextColor, cx: &App) -> Option<String> {
    let issue = find_contrast_issue(&theme_creator_store::read(cx).values, text_color)?;
    Some(t_args(
        "settings:themeCreator.contrast.low",
        &[
            ("ratio", &ratio_text(issue.ratio)),
            ("target", &target_text(issue.target)),
            ("surface", &t(issue.surface.label_key())),
        ],
    ))
}

impl ThemeCreatorPage {
    pub(in crate::components::theme_creator) fn colors_typography_page(
        &self,
        cx: &App,
    ) -> AnyElement {
        let values = theme_creator_store::read(cx).values.clone();
        let mut colors = values.typography.colors.clone();
        let fields = TEXT_COLOR_FIELDS
            .iter()
            .map(|field| {
                let slot = field.slot;
                color_field(
                    ColorField {
                        id: field.id,
                        label: t(field.label_key),
                        hint: hint_lines(field.hint_keys),
                        value: slot(&mut colors).clone(),
                        allow_gradient: false,
                        warning: contrast_warning(field.text_color, cx),
                    },
                    move |state, color| {
                        state.update_values(|values| *slot(&mut values.typography.colors) = color)
                    },
                    cx,
                )
            })
            .collect();
        page_stack(
            4.0,
            vec![
                font_field(
                    "theme-creator-font",
                    &self.rest,
                    self.account_id(cx),
                    &values,
                ),
                profile_inspector_group(t("settings:themeCreator.groups.text"), fields, cx),
                text_sizes(cx),
            ],
        )
    }
}
