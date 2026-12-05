use gpui::{AnyElement, App, Context, Entity, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::theme_creator::{ThemeCreatorLoadedType, theme_payload};
use mutualzz_i18n::t;
use mutualzz_protocol::ApiTheme;
use mutualzz_ui::{Button, ButtonProps, IconButton, IconButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue};

use super::{ThemeCreatorEvent, ThemeCreatorPage};
use crate::components::font_picker::font_modals;
use crate::components::theme_library::use_theme_library::{
    add_saved, remove_saved, run_library_action, store_theme,
};
use crate::components::{icon_button, tooltip};
use crate::stores::theme_creator_store;

impl ThemeCreatorPage {
    fn begin_library_action(&mut self, key: &'static str, cx: &mut Context<Self>) -> bool {
        if self.library_pending.is_some() {
            return false;
        }
        self.library_pending = Some(key);
        cx.notify();
        true
    }

    fn finish_library_action(page: &gpui::WeakEntity<Self>, cx: &mut App) {
        let _ = page.update(cx, |page, cx| {
            page.library_pending = None;
            cx.notify();
        });
    }

    fn toggle_visibility(&mut self, theme: ApiTheme, cx: &mut Context<Self>) {
        if !self.begin_library_action("visibility", cx) {
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = theme.space_id.clone();
        let theme_id = theme.id.clone();
        let publishing = !theme.is_public();
        let page = cx.weak_entity();
        run_library_action(
            async move {
                if publishing {
                    rest.publish_theme(&theme_id, space_id.as_deref()).await
                } else {
                    rest.unpublish_theme(&theme_id, space_id.as_deref()).await
                }
            },
            move |updated, cx| {
                store_theme(&client_state, updated, cx);
                crate::components::toast::show_success(
                    if publishing {
                        t("settings:themeCreator.library.published")
                    } else {
                        t("settings:themeCreator.library.unpublished")
                    },
                    cx,
                );
            },
            move |cx| Self::finish_library_action(&page, cx),
            cx,
        );
    }

    fn toggle_saved(&mut self, theme_id: String, saved: bool, cx: &mut Context<Self>) {
        if !self.begin_library_action("save", cx) {
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let page = cx.weak_entity();
        let request_id = theme_id.clone();
        run_library_action(
            async move {
                if saved {
                    rest.unsave_theme(&request_id).await?;
                    Ok(None)
                } else {
                    Ok(Some(rest.save_theme(&request_id).await?))
                }
            },
            move |theme: Option<ApiTheme>, cx| match theme {
                Some(theme) => add_saved(&client_state, theme, cx),
                None => remove_saved(&client_state, &theme_id, cx),
            },
            move |cx| Self::finish_library_action(&page, cx),
            cx,
        );
    }

    fn remix_library_theme(&mut self, theme_id: String, cx: &mut Context<Self>) {
        if !self.begin_library_action("remix", cx) {
            return;
        }
        let state = theme_creator_store::read(cx);
        let space_id = state.space_id.clone();
        let edited = state
            .is_dirty()
            .then(|| theme_payload(&state.save_values()));
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let page = cx.weak_entity();
        run_library_action(
            async move {
                let remix = rest.remix_theme(&theme_id, space_id.as_deref()).await?;
                match edited {
                    Some(payload) => {
                        rest.update_theme(space_id.as_deref(), &remix.id, &payload)
                            .await
                    }
                    None => Ok(remix),
                }
            },
            move |remix, cx| {
                store_theme(&client_state, remix.clone(), cx);
                theme_creator_store::update(cx, |state| {
                    state.open_theme(&remix, ThemeCreatorLoadedType::Custom)
                });
                crate::components::toast::show_success(
                    t("settings:themeCreator.library.remixed"),
                    cx,
                );
            },
            move |cx| Self::finish_library_action(&page, cx),
            cx,
        );
    }

    fn use_library_theme(&mut self, theme_id: String, saved: bool, cx: &mut Context<Self>) {
        if !self.begin_library_action("use", cx) {
            return;
        }
        let space_id = theme_creator_store::read(cx).space_id.clone();
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let page = cx.weak_entity();
        let selected_id = theme_id.clone();
        run_library_action(
            async move {
                match space_id {
                    Some(space_id) => {
                        let space = rest.set_space_theme(&space_id, Some(&theme_id)).await?;
                        let original = rest.library_theme(&theme_id).await?;
                        Ok((Some(space), Some(original)))
                    }
                    None if saved => Ok((None, None)),
                    None => Ok((None, Some(rest.save_theme(&theme_id).await?))),
                }
            },
            move |(space, theme), cx| {
                let for_space = space.is_some();
                client_state.update(cx, |state, cx| {
                    if let Some(theme) = theme {
                        if for_space {
                            state.add_custom_theme(theme);
                        } else {
                            state.add_saved_theme(theme);
                        }
                    }
                    if let Some(space) = space {
                        state.update_space(space);
                    }
                    cx.notify();
                });
                if !for_space {
                    let _ = page.update(cx, |_page, cx| {
                        cx.emit(ThemeCreatorEvent::SelectUserTheme(selected_id));
                    });
                }
            },
            {
                let page = cx.weak_entity();
                move |cx| Self::finish_library_action(&page, cx)
            },
            cx,
        );
    }
}

fn small_button(color: Color, pending: bool) -> ButtonProps {
    ButtonProps {
        color: color.into(),
        size: SizeValue::Size(Size::Sm),
        loading: pending,
        ..ButtonProps::default()
    }
}

pub fn theme_creator_library_actions(page: &Entity<ThemeCreatorPage>, cx: &App) -> Vec<AnyElement> {
    let page_state = page.read(cx);
    let creator = theme_creator_store::read(cx);
    let values = &creator.values;
    let pending = page_state.library_pending;
    let client_state = page_state.client_state.read(cx);
    let owned = page_state.owned_by_user(cx);
    let stored_theme = (!values.id.is_empty())
        .then(|| {
            client_state
                .custom_themes
                .iter()
                .find(|theme| theme.id == values.id)
        })
        .flatten();

    if owned && let Some(stored_theme) = stored_theme {
        let is_public = stored_theme.is_public();
        let theme = stored_theme.clone();
        let visibility_page = page.clone();
        return vec![
            Button::new(
                "theme-creator-visibility",
                if is_public {
                    t("settings:themeCreator.actions.unpublishCommunity")
                } else {
                    t("settings:themeCreator.actions.publishCommunity")
                },
                ButtonProps {
                    disabled: creator.is_dirty() || stored_theme.is_removed(),
                    ..small_button(Color::Neutral, pending == Some("visibility"))
                },
            )
            .on_click(move |_event, _window, cx| {
                let theme = theme.clone();
                visibility_page.update(cx, |page, cx| page.toggle_visibility(theme, cx));
            })
            .into_any_element(),
        ];
    }

    if creator.loaded_type != ThemeCreatorLoadedType::Library || values.id.is_empty() {
        return Vec::new();
    }

    let theme_id = values.id.clone();
    let theme_name = values.name.clone();
    let space_id = creator.space_id.clone();
    let is_saved = client_state.is_theme_saved(&theme_id);
    let in_use = match &space_id {
        Some(space_id) => client_state.space_theme_id(space_id) == Some(theme_id.as_str()),
        None => client_state.current_theme_id.as_deref() == Some(theme_id.as_str()),
    };
    let rest = page_state.rest.clone();

    let report_label = t("common:report.action");
    let report_id = theme_id.clone();
    let report = mutualzz_ui::Tooltip::new(
        "theme-creator-report-tooltip",
        tooltip::props(report_label.clone()),
    )
    .child(
        IconButton::new(
            "theme-creator-report",
            Icon::new(IconName::Flag).weight(Weight::Fill),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(report_label)
        .on_click(move |_event, _window, cx| {
            font_modals::open_report(
                "theme",
                report_id.clone(),
                theme_name.clone(),
                rest.clone(),
                cx,
            );
        }),
    )
    .into_any_element();

    let mut actions = vec![report];
    if space_id.is_none() {
        let save_page = page.clone();
        let save_id = theme_id.clone();
        actions.push(
            Button::new(
                "theme-creator-save",
                if is_saved {
                    t("settings:themeCreator.actions.unsave")
                } else {
                    t("settings:themeCreator.actions.save")
                },
                small_button(Color::Neutral, pending == Some("save")),
            )
            .on_click(move |_event, _window, cx| {
                let theme_id = save_id.clone();
                save_page.update(cx, |page, cx| page.toggle_saved(theme_id, is_saved, cx));
            })
            .into_any_element(),
        );
    }
    let remix_page = page.clone();
    let remix_id = theme_id.clone();
    actions.push(
        Button::new(
            "theme-creator-remix",
            t("settings:themeCreator.actions.remix"),
            small_button(Color::Neutral, pending == Some("remix")),
        )
        .on_click(move |_event, _window, cx| {
            let theme_id = remix_id.clone();
            remix_page.update(cx, |page, cx| page.remix_library_theme(theme_id, cx));
        })
        .into_any_element(),
    );
    let use_page = page.clone();
    actions.push(
        Button::new(
            "theme-creator-use",
            if in_use {
                t("settings:themeCreator.actions.inUse")
            } else {
                t("settings:themeCreator.actions.use")
            },
            ButtonProps {
                disabled: in_use,
                ..small_button(Color::Primary, pending == Some("use"))
            },
        )
        .on_click(move |_event, _window, cx| {
            let theme_id = theme_id.clone();
            use_page.update(cx, |page, cx| {
                page.use_library_theme(theme_id, is_saved, cx)
            });
        })
        .into_any_element(),
    );
    actions
}
