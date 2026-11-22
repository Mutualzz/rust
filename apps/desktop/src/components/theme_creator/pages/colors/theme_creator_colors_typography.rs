use gpui::{AnyElement, Context, IntoElement, Window};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;

use super::super::super::ThemeCreatorModal;
use super::super::{
    ColorField, app_font_picker, color_field, description_with_hints, hint_line, page_column,
};
use crate::stores::theme_creator_store;

impl ThemeCreatorModal {
    pub(in crate::components::theme_creator) fn colors_typography_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = cx.theme().colors.info;
        let values = theme_creator_store::read(cx).values.clone();
        let colors = values.typography.colors.clone();
        let plain = |key: &str| Some(t(key).into_any_element());
        page_column(vec![
            app_font_picker(
                "theme-creator-typography-font",
                &self.rest,
                self.account_id(cx),
                &values,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-text-primary",
                    label_key: "settings:themeCreator.colors.primaryText",
                    description: Some(description_with_hints(
                        t("settings:themeCreator.colors.primaryTextDescription"),
                        vec![hint_line(
                            IconName::Info,
                            info,
                            t("settings:themeCreator.colors.primaryTextHint"),
                        )],
                    )),
                    required: true,
                    value: colors.primary.clone(),
                },
                |theme, color| theme.typography.colors.primary = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-text-secondary",
                    label_key: "settings:themeCreator.colors.secondaryText",
                    description: plain("settings:themeCreator.colors.secondaryTextDescription"),
                    required: true,
                    value: colors.secondary.clone(),
                },
                |theme, color| theme.typography.colors.secondary = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-text-accent",
                    label_key: "settings:themeCreator.colors.accentText",
                    description: plain("settings:themeCreator.colors.accentTextDescription"),
                    required: true,
                    value: colors.accent.clone(),
                },
                |theme, color| theme.typography.colors.accent = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-text-muted",
                    label_key: "settings:themeCreator.colors.mutedText",
                    description: plain("settings:themeCreator.colors.mutedTextDescription"),
                    required: true,
                    value: colors.muted.clone(),
                },
                |theme, color| theme.typography.colors.muted = color,
                window,
                cx,
            ),
        ])
    }
}
