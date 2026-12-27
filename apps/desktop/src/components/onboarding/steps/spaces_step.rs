use std::rc::Rc;

use gpui::{AnyElement, Context, FontWeight, SharedString, Task, Window, div, prelude::*};
use mutualzz_client::discovery::{
    DiscoverableSpacesPage, ONBOARDING_DISCOVERY_LIMIT, ONBOARDING_DISCOVERY_QUERY_KEY,
    suggested_spaces,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::rest_message;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::onboarding::suggested_space_row::{
    SuggestedSpaceRowProps, suggested_space_row,
};
use crate::components::onboarding::{OnboardingView, StepContent};
use crate::components::space::space_icon::space_icon;
use crate::components::staff::spawn_staff_request;
use crate::components::toast;
use crate::components::user_settings::pages::user::discord_import_settings::{
    DiscordImportData, discord_import_settings,
};
use crate::components::user_settings::settings_field::{settings_action_row, settings_section};
use crate::stores::app_store::AppStore;
use crate::stores::query_client;

const SPACE_ICON_SIZE: f32 = 36.0;

impl OnboardingView {
    pub(crate) fn spaces_step(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        self.ensure_discovery_spaces(cx);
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

    fn ensure_discovery_spaces(&mut self, cx: &mut Context<Self>) {
        if self.discovery_requested {
            return;
        }
        self.discovery_requested = true;
        let rest = self.rest.clone();
        query_client::ensure(
            &QueryKey::new([ONBOARDING_DISCOVERY_QUERY_KEY]),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move {
                    rest.popular_discovery_spaces(ONBOARDING_DISCOVERY_LIMIT)
                        .await
                }
            },
            cx,
        );
    }

    fn join_suggested_space(&mut self, space_id: String, cx: &mut Context<Self>) {
        if self.joined_spaces.contains(&space_id) || !self.joining_spaces.insert(space_id.clone()) {
            return;
        }
        cx.notify();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        spawn_staff_request(
            async move { rest.join_discoverable_space(&request_space_id).await },
            move |view: &mut Self, result, cx| {
                view.joining_spaces.remove(&space_id);
                match result {
                    Ok(()) => {
                        view.joined_spaces.insert(space_id.clone());
                        cx.update_global::<AppStore, _>(|store, _cx| {
                            store.set_onboarding_space(Some(space_id))
                        });
                    }
                    Err(error) => toast::show_error(rest_message(&error), cx),
                }
                cx.notify();
            },
            cx,
        );
    }

    fn suggested_space_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let key = QueryKey::new([ONBOARDING_DISCOVERY_QUERY_KEY]);
        let Some(page) = query_client::data::<DiscoverableSpacesPage>(&key, cx).cloned() else {
            return Vec::new();
        };
        let state = self.client_state.read(cx);
        let suggested: Vec<_> = suggested_spaces(&page, |space_id| {
            state.spaces.iter().any(|space| space.id == space_id)
        })
        .into_iter()
        .cloned()
        .collect();
        suggested
            .iter()
            .map(|discoverable| {
                let space_id = discoverable.space.id.clone();
                let disabled = self.joining_spaces.contains(&space_id)
                    || self.joined_spaces.contains(&space_id);
                let join_view = cx.weak_entity();
                suggested_space_row(
                    SuggestedSpaceRowProps {
                        space: discoverable,
                        icon_url: self.rest.space_icon_url(&discoverable.space),
                        disabled,
                    },
                    move |_window, cx| {
                        let space_id = space_id.clone();
                        let _ = join_view
                            .update(cx, |view, cx| view.join_suggested_space(space_id, cx));
                    },
                    cx,
                )
            })
            .collect()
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
        let suggested_rows = self.suggested_space_rows(cx);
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
            .when(!suggested_rows.is_empty(), |column| {
                column.child(settings_section(
                    &t("settings:onboarding.steps.spaces.popular"),
                    suggested_rows,
                    cx,
                ))
            })
            .into_any_element()
    }
}
