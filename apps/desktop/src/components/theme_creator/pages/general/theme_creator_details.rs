use gpui::{AnyElement, Context, SharedString, Window};
use mutualzz_i18n::t;

use super::super::super::ThemeCreatorModal;
use super::super::page_column;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::stores::theme_creator_store;

impl ThemeCreatorModal {
    pub(in crate::components::theme_creator) fn details_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let errors = theme_creator_store::read(cx).errors.clone();
        let field_error = |path: &str| errors.get(path).cloned().map(SharedString::from);
        page_column(vec![
            input_with_label(
                InputWithLabelProps {
                    id: "theme-creator-name".into(),
                    label: t("settings:themeCreator.details.themeName").into(),
                    description: Some(
                        t("settings:themeCreator.details.themeNameDescription").into(),
                    ),
                    required: true,
                    api_error: field_error("name"),
                    disabled: false,
                    end_decorator: None,
                },
                &self.name_input,
                window,
                cx,
            ),
            input_with_label(
                InputWithLabelProps {
                    id: "theme-creator-description".into(),
                    label: t("settings:themeCreator.details.themeDescription").into(),
                    description: Some(
                        t("settings:themeCreator.details.themeDescriptionHint").into(),
                    ),
                    required: false,
                    api_error: field_error("description"),
                    disabled: false,
                    end_decorator: None,
                },
                &self.description_input,
                window,
                cx,
            ),
        ])
    }
}
