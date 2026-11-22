use gpui::{AnyElement, Context, IntoElement, Window};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;
use mutualzz_ui::ActiveTheme;

use super::super::super::ThemeCreatorModal;
use super::super::{ColorField, color_field, description_with_hints, hint_line, page_column};
use crate::stores::theme_creator_store;

impl ThemeCreatorModal {
    pub(in crate::components::theme_creator) fn colors_feedback_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = cx.theme().colors.info;
        let values = theme_creator_store::read(cx).values.colors.clone();
        let plain = |key: &str| Some(t(key).into_any_element());
        page_column(vec![
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-primary",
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
                    value: values.primary.clone(),
                },
                |theme, color| theme.colors.primary = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-neutral",
                    label_key: "settings:themeCreator.colors.neutral",
                    description: plain("settings:themeCreator.colors.neutralDescription"),
                    required: true,
                    value: values.neutral.clone(),
                },
                |theme, color| theme.colors.neutral = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-success",
                    label_key: "settings:themeCreator.colors.success",
                    description: plain("settings:themeCreator.colors.successDescription"),
                    required: true,
                    value: values.success.clone(),
                },
                |theme, color| theme.colors.success = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-danger",
                    label_key: "settings:themeCreator.colors.danger",
                    description: plain("settings:themeCreator.colors.dangerDescription"),
                    required: false,
                    value: values.danger.clone(),
                },
                |theme, color| theme.colors.danger = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-warning",
                    label_key: "settings:themeCreator.colors.warning",
                    description: plain("settings:themeCreator.colors.warningDescription"),
                    required: false,
                    value: values.warning.clone(),
                },
                |theme, color| theme.colors.warning = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-info",
                    label_key: "settings:themeCreator.colors.info",
                    description: plain("settings:themeCreator.colors.infoDescription"),
                    required: false,
                    value: values.info.clone(),
                },
                |theme, color| theme.colors.info = color,
                window,
                cx,
            ),
        ])
    }
}
