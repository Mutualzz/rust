use gpui::{AnyElement, Context, IntoElement, Window};
use gpui_phosphor::IconName;
use mutualzz_client::theme_creator::with_background;
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;

use super::super::super::ThemeCreatorModal;
use super::super::{
    ColorField, app_font_picker, color_field, description_with_hints, hint_line, page_column,
};
use crate::stores::theme_creator_store;

impl ThemeCreatorModal {
    pub(in crate::components::theme_creator) fn colors_adaptive_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = cx.theme().colors.info;
        let values = theme_creator_store::read(cx).values.clone();
        page_column(vec![
            app_font_picker(
                "theme-creator-adaptive-font",
                &self.rest,
                self.account_id(cx),
                &values,
            ),
            color_field(
                ColorField {
                    allow_gradient: true,
                    id: "theme-creator-base-color",
                    label_key: "settings:themeCreator.colors.baseColor",
                    description: Some(
                        t("settings:themeCreator.colors.baseColorDescription").into_any_element(),
                    ),
                    required: true,
                    value: values.colors.background.clone(),
                },
                |theme, color| *theme = with_background(theme, color),
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-adaptive-primary",
                    label_key: "settings:themeCreator.colors.primary",
                    description: Some(description_with_hints(
                        t("settings:themeCreator.colors.primaryDescription"),
                        vec![hint_line(
                            IconName::Info,
                            info,
                            t("settings:themeCreator.colors.primaryIconsHint"),
                        )],
                    )),
                    required: true,
                    value: values.colors.primary.clone(),
                },
                |theme, color| theme.colors.primary = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-base-text",
                    label_key: "settings:themeCreator.colors.baseText",
                    description: Some(description_with_hints(
                        t("settings:themeCreator.colors.primaryTextDescription"),
                        vec![hint_line(
                            IconName::Info,
                            info,
                            t("settings:themeCreator.colors.primaryTextHint"),
                        )],
                    )),
                    required: true,
                    value: values.typography.colors.primary.clone(),
                },
                |theme, color| theme.typography.colors.primary = color,
                window,
                cx,
            ),
        ])
    }
}
