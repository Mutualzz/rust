use std::rc::Rc;

use gpui::{Context, Window, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui_core::Theme;

use crate::components::onboarding::{OnboardingView, StepContent};
use crate::components::theme_list::{ThemeList, ThemeListProps, system_theme};
use crate::components::user_settings::pages::app::app_appearance_settings::AppearanceAction;
use crate::stores::theme_store::build_custom_theme;

const LIST_MAX_HEIGHT: f32 = 360.0;

impl OnboardingView {
    pub(crate) fn look_step(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        let state = self.client_state.read(cx);
        let selected_id = state.current_theme_id.clone();
        let custom_themes: Vec<Theme> = state
            .custom_themes
            .iter()
            .filter(|theme| theme.author_id.is_some() && theme.space_id.is_none())
            .map(build_custom_theme)
            .collect();
        let chat = self.chat.clone();
        let list = ThemeList(ThemeListProps {
            id: "onboarding-themes",
            width,
            max_height: Some(LIST_MAX_HEIGHT),
            selected_id,
            none_label: t("settings:appearance.syncWithSystem"),
            none_theme: system_theme(window),
            custom_themes,
            removed_theme_ids: Vec::new(),
            saved_themes: Vec::new(),
            custom_label: t("settings:appearance.yourThemes"),
            custom_empty_label: None,
            on_select: Rc::new(move |theme_id, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    chat.handle_appearance_action(
                        AppearanceAction::SelectTheme(theme_id),
                        window,
                        cx,
                    );
                });
            }),
            on_delete: None,
        });
        StepContent {
            description: None,
            content: Some(list.into_any_element()),
            can_save: true,
        }
    }
}
