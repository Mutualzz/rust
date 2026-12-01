use std::rc::Rc;

use gpui::{AnyElement, Context, FontWeight, SharedString, Task, Window, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::onboarding::{OnboardingView, StepContent};
use crate::components::space::space_icon::space_icon;
use crate::components::user_settings::pages::user::discord_import_settings::{
    DiscordImportData, discord_import_settings,
};
use crate::components::user_settings::settings_field::{settings_action_row, settings_section};

const SPACE_ICON_SIZE: f32 = 36.0;

impl OnboardingView {
    pub(crate) fn spaces_step(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        let content = if self.importing {
            self.import_content(window, cx)
        } else {
            self.space_choices(cx)
        };
        StepContent {
            description: None,
            content: Some(content),
            can_save: true,
        }
    }

    fn import_content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let import_chat = self.chat.clone();
        let data = DiscordImportData {
            state: self.client_state.clone(),
            rest: self.rest.clone(),
            run_import: Rc::new(move |fields, on_progress, cx| {
                import_chat
                    .update(cx, |chat, cx| {
                        chat.run_discord_import(fields, on_progress, cx)
                    })
                    .unwrap_or_else(|_| Task::ready(Err(String::new())))
            }),
            open_space: None,
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(discord_import_settings(data, window, cx))
            .child(
                div().flex().flex_row().child(
                    Button::new(
                        "onboarding-close-import",
                        t("settings:onboarding.steps.spaces.closeImport"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(|view, _event, _window, cx| {
                        view.importing = false;
                        cx.notify();
                    })),
                ),
            )
            .into_any_element()
    }

    fn space_choices(&self, cx: &mut Context<Self>) -> AnyElement {
        let spaces: Vec<(String, String, Option<String>)> = self
            .client_state
            .read(cx)
            .positioned_spaces()
            .into_iter()
            .map(|space| {
                (
                    space.id.clone(),
                    space.name.clone(),
                    self.rest.space_icon_url(space),
                )
            })
            .collect();
        let space_rows: Vec<AnyElement> = spaces
            .into_iter()
            .map(|(space_id, name, icon_url)| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(3.0))
                    .child(space_icon(
                        SharedString::from(format!("onboarding-space-{space_id}")),
                        &name,
                        icon_url,
                        false,
                        SPACE_ICON_SIZE,
                        cx,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .into_any_element()
            })
            .collect();
        let create_chat = self.chat.clone();
        let import_view = cx.weak_entity();
        let actions = vec![
            settings_action_row(
                "onboarding-create-space",
                &t("auth:onboarding.createSpace.title"),
                Some(&t("settings:onboarding.steps.spaces.createHint")),
                &t("settings:onboarding.steps.spaces.create"),
                move |window, cx| {
                    let _ = create_chat.update(cx, |chat, cx| {
                        chat.open_space_create_modal(window, cx);
                    });
                },
                cx,
            )
            .into_any_element(),
            settings_action_row(
                "onboarding-import-space",
                &t("settings:discordImport.importFromDiscord"),
                Some(&t("settings:onboarding.steps.spaces.importHint")),
                &t("settings:onboarding.steps.spaces.import"),
                move |_window, cx| {
                    let _ = import_view.update(cx, |view, cx| view.show_import(cx));
                },
                cx,
            )
            .into_any_element(),
        ];
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(5.0))
            .when(!space_rows.is_empty(), |column| {
                column.child(settings_section(
                    &t("settings:onboarding.steps.spaces.yourSpaces"),
                    space_rows,
                    cx,
                ))
            })
            .child(settings_section("", actions, cx))
            .into_any_element()
    }
}
