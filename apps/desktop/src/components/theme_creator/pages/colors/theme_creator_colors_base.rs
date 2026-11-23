use gpui::{AnyElement, App};
use mutualzz_i18n::t;

use super::super::{ColorField, color_field, hint_lines, page_stack};
use crate::components::profile::editor::profile_inspector_field::profile_inspector_group;
use crate::stores::theme_creator_store;

pub(in crate::components::theme_creator) fn colors_base_page(cx: &App) -> AnyElement {
    let values = theme_creator_store::read(cx).values.clone();
    let common = values.colors.common.clone().unwrap_or_else(|| {
        mutualzz_client::theme_creator::base_theme(true)
            .colors
            .common
            .expect("base theme has common colors")
    });
    page_stack(
        4.0,
        vec![
            profile_inspector_group(
                t("settings:themeCreator.groups.surfaces"),
                vec![
                    color_field(
                        ColorField {
                            id: "theme-creator-background",
                            label: t("settings:themeCreator.colors.background"),
                            hint: t("settings:themeCreator.colors.backgroundDescription"),
                            value: values.colors.background.clone(),
                            allow_gradient: true,
                            warning: None,
                        },
                        |state, color| state.set_background(color),
                        cx,
                    ),
                    color_field(
                        ColorField {
                            id: "theme-creator-surface",
                            label: t("settings:themeCreator.colors.surface"),
                            hint: hint_lines(&[
                                "settings:themeCreator.colors.surfaceDescription",
                                "settings:themeCreator.colors.surfaceInfo",
                                "settings:themeCreator.colors.surfaceEmbossedHint",
                            ]),
                            value: values.colors.surface.clone(),
                            allow_gradient: true,
                            warning: None,
                        },
                        |state, color| state.update_values(|values| values.colors.surface = color),
                        cx,
                    ),
                ],
                cx,
            ),
            profile_inspector_group(
                t("settings:themeCreator.groups.common"),
                vec![
                    color_field(
                        ColorField {
                            id: "theme-creator-common-black",
                            label: t("settings:themeCreator.colors.black"),
                            hint: t("settings:themeCreator.colors.blackDescription"),
                            value: common.black.clone(),
                            allow_gradient: false,
                            warning: None,
                        },
                        |state, color| {
                            state.update_values(|values| {
                                if let Some(common) = values.colors.common.as_mut() {
                                    common.black = color;
                                }
                            })
                        },
                        cx,
                    ),
                    color_field(
                        ColorField {
                            id: "theme-creator-common-white",
                            label: t("settings:themeCreator.colors.white"),
                            hint: t("settings:themeCreator.colors.whiteDescription"),
                            value: common.white.clone(),
                            allow_gradient: false,
                            warning: None,
                        },
                        |state, color| {
                            state.update_values(|values| {
                                if let Some(common) = values.colors.common.as_mut() {
                                    common.white = color;
                                }
                            })
                        },
                        cx,
                    ),
                ],
                cx,
            ),
        ],
    )
}
