use gpui::{AnyElement, App};
use mutualzz_i18n::t;
use mutualzz_protocol::ApiThemeColors;

use super::super::{ColorField, color_field, hint_lines, page_stack};
use crate::components::profile::editor::profile_inspector_field::profile_inspector_group;
use crate::stores::theme_creator_store;

type ColorSlot = fn(&mut ApiThemeColors) -> &mut String;

const STATUS_COLORS: [(&str, &str, &str, ColorSlot); 4] = [
    (
        "theme-creator-success",
        "settings:themeCreator.colors.success",
        "settings:themeCreator.colors.successDescription",
        |colors| &mut colors.success,
    ),
    (
        "theme-creator-danger",
        "settings:themeCreator.colors.danger",
        "settings:themeCreator.colors.dangerDescription",
        |colors| &mut colors.danger,
    ),
    (
        "theme-creator-warning",
        "settings:themeCreator.colors.warning",
        "settings:themeCreator.colors.warningDescription",
        |colors| &mut colors.warning,
    ),
    (
        "theme-creator-info",
        "settings:themeCreator.colors.info",
        "settings:themeCreator.colors.infoDescription",
        |colors| &mut colors.info,
    ),
];

pub(in crate::components::theme_creator) fn colors_feedback_page(cx: &App) -> AnyElement {
    let mut colors = theme_creator_store::read(cx).values.colors.clone();
    let status_fields = STATUS_COLORS
        .into_iter()
        .map(|(id, label_key, hint_key, slot)| {
            color_field(
                ColorField {
                    id,
                    label: t(label_key),
                    hint: t(hint_key),
                    value: slot(&mut colors).clone(),
                    allow_gradient: false,
                    warning: None,
                },
                move |state, color| state.update_values(|values| *slot(&mut values.colors) = color),
                cx,
            )
        })
        .collect();
    page_stack(
        4.0,
        vec![
            profile_inspector_group(
                t("settings:themeCreator.groups.brand"),
                vec![
                    color_field(
                        ColorField {
                            id: "theme-creator-primary",
                            label: t("settings:themeCreator.colors.primary"),
                            hint: hint_lines(&[
                                "settings:themeCreator.colors.primaryDescription",
                                "settings:themeCreator.colors.primaryIconsHint",
                            ]),
                            value: colors.primary.clone(),
                            allow_gradient: false,
                            warning: None,
                        },
                        |state, color| state.update_values(|values| values.colors.primary = color),
                        cx,
                    ),
                    color_field(
                        ColorField {
                            id: "theme-creator-neutral",
                            label: t("settings:themeCreator.colors.neutral"),
                            hint: t("settings:themeCreator.colors.neutralDescription"),
                            value: colors.neutral.clone(),
                            allow_gradient: false,
                            warning: None,
                        },
                        |state, color| state.update_values(|values| values.colors.neutral = color),
                        cx,
                    ),
                ],
                cx,
            ),
            profile_inspector_group(t("settings:themeCreator.groups.status"), status_fields, cx),
        ],
    )
}
