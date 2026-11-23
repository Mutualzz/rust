use gpui::{AnyElement, App};
use mutualzz_client::theme_creator::contrast::find_worst_contrast_issue;
use mutualzz_i18n::{t, t_args};

use super::super::super::ThemeCreatorPage;
use super::super::{ColorField, color_field, font_field, hint_lines, page_stack, text_sizes};
use super::theme_creator_colors_typography::{ratio_text, target_text};
use crate::components::profile::editor::profile_inspector_field::profile_inspector_group;
use crate::stores::theme_creator_store;

impl ThemeCreatorPage {
    pub(in crate::components::theme_creator) fn colors_adaptive_page(
        &self,
        cx: &App,
    ) -> AnyElement {
        let state = theme_creator_store::read(cx);
        let values = state.values.clone();
        let base_color_warning = find_worst_contrast_issue(&state.adapted_values()).map(|issue| {
            t_args(
                "settings:themeCreator.contrast.adaptiveLow",
                &[
                    ("textColor", &t(issue.text_color.short_label_key())),
                    ("ratio", &ratio_text(issue.ratio)),
                    ("target", &target_text(issue.target)),
                ],
            )
        });
        page_stack(
            4.0,
            vec![
                font_field(
                    "theme-creator-font",
                    &self.rest,
                    self.account_id(cx),
                    &values,
                ),
                profile_inspector_group(
                    t("settings:themeCreator.categories.colors"),
                    vec![
                        color_field(
                            ColorField {
                                id: "theme-creator-base-color",
                                label: t("settings:themeCreator.colors.baseColor"),
                                hint: t("settings:themeCreator.colors.baseColorDescription"),
                                value: values.colors.background.clone(),
                                allow_gradient: true,
                                warning: base_color_warning,
                            },
                            |state, color| state.set_background(color),
                            cx,
                        ),
                        color_field(
                            ColorField {
                                id: "theme-creator-adaptive-primary",
                                label: t("settings:themeCreator.colors.primary"),
                                hint: hint_lines(&[
                                    "settings:themeCreator.colors.primaryDescription",
                                    "settings:themeCreator.colors.primaryIconsHint",
                                ]),
                                value: values.colors.primary.clone(),
                                allow_gradient: false,
                                warning: None,
                            },
                            |state, color| {
                                state.update_values(|values| values.colors.primary = color)
                            },
                            cx,
                        ),
                        color_field(
                            ColorField {
                                id: "theme-creator-base-text",
                                label: t("settings:themeCreator.colors.baseText"),
                                hint: hint_lines(&[
                                    "settings:themeCreator.colors.primaryTextDescription",
                                    "settings:themeCreator.colors.primaryTextHint",
                                ]),
                                value: values.typography.colors.primary.clone(),
                                allow_gradient: false,
                                warning: None,
                            },
                            |state, color| {
                                state.update_values(|values| {
                                    values.typography.colors.primary = color
                                })
                            },
                            cx,
                        ),
                    ],
                    cx,
                ),
                text_sizes(cx),
            ],
        )
    }
}
