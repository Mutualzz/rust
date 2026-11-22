use gpui::{AnyElement, App, Context, SharedString, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::rest_error;
use mutualzz_client::theme_creator::{
    ThemeCreatorFilter, ThemeCreatorLoadedType, background_file, base_theme, filter_themes,
    sort_themes, theme_payload,
};
use mutualzz_i18n::t;
use mutualzz_protocol::{ApiTheme, ApiThemeColors, ApiThemeTypography, ApiThemeTypographyColors};
use mutualzz_themes::{BUILT_IN_THEME_SNAPSHOTS, built_in_theme_definition_by_id};
use mutualzz_ui::{
    Button, ButtonProps, Checkbox, CheckboxProps, DividerColor, DividerProps, PaperProps, Radio,
    RadioProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use super::{ThemeCreatorEvent, ThemeCreatorModal};
use crate::components::paper::{self, paper};
use crate::stores::draft_store::DraftStore;
use crate::stores::theme_creator_store;

const SIDEBAR_WIDTH: f32 = 240.0;
const SIDEBAR_PADDING: f32 = 16.0;
const BUTTON_GAP: f32 = 5.0;
const RADIO_GAP: f32 = 10.0;
const DIVIDER_OPACITY: f32 = 0.25;
const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

fn built_in_api_themes() -> Vec<ApiTheme> {
    BUILT_IN_THEME_SNAPSHOTS
        .iter()
        .filter_map(|snapshot| {
            let colors: ApiThemeColors = serde_json::from_str(snapshot.colors_json).ok()?;
            let typography_colors: ApiThemeTypographyColors =
                serde_json::from_str(snapshot.typography_colors_json).ok()?;
            let definition = built_in_theme_definition_by_id(snapshot.id);
            let base = BASE_THEME_IDS
                .contains(&snapshot.id)
                .then(|| base_theme(snapshot.id == "baseDark"));
            Some(ApiTheme {
                id: snapshot.id.to_owned(),
                name: snapshot.name.to_owned(),
                description: definition
                    .map(|definition| definition.description.to_owned())
                    .or_else(|| base.as_ref().and_then(|base| base.description.clone())),
                adaptive: definition.is_some_and(|definition| definition.adaptive),
                kind: snapshot.kind.to_owned(),
                style: snapshot.style.to_owned(),
                colors,
                typography: ApiThemeTypography {
                    font_family: None,
                    colors: typography_colors,
                    levels: None,
                },
                author_id: None,
                space_id: None,
                background_image: None,
                wallpaper: None,
            })
        })
        .collect()
}

fn divider(cx: &App) -> AnyElement {
    mutualzz_ui::divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .opacity(DIVIDER_OPACITY)
    .into_any_element()
}

fn centered_text(text: String) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyMd)
        .text_center()
        .child(text)
        .into_any_element()
}

impl ThemeCreatorModal {
    fn loadable_themes(&self, cx: &App) -> Vec<ApiTheme> {
        let state = theme_creator_store::read(cx);
        let space_id = state.space_id.clone();
        let source: Vec<ApiTheme> = match state.loaded_type {
            ThemeCreatorLoadedType::Custom => self
                .client_state
                .read(cx)
                .custom_themes
                .iter()
                .filter(|theme| match &space_id {
                    Some(space_id) => theme.space_id.as_ref() == Some(space_id),
                    None => theme.author_id.is_some() && theme.space_id.is_none(),
                })
                .cloned()
                .collect(),
            ThemeCreatorLoadedType::Draft => cx
                .global::<DraftStore>()
                .themes
                .themes
                .values()
                .cloned()
                .collect(),
            ThemeCreatorLoadedType::Default => built_in_api_themes(),
        };
        sort_themes(filter_themes(&source, &state.filters))
            .into_iter()
            .cloned()
            .collect()
    }

    fn apply_rest_errors(error: &anyhow::Error, cx: &mut App) {
        let errors = rest_error(error)
            .map(|error| {
                error
                    .errors
                    .iter()
                    .map(|field| (field.path.clone(), field.message.clone()))
                    .collect()
            })
            .unwrap_or_default();
        theme_creator_store::update(cx, |state| state.errors = errors);
    }

    fn save_theme(&mut self, owned: bool, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let state = theme_creator_store::read(cx);
        let space_id = state.space_id.clone();
        let theme_id = state.values.id.clone();
        let payload = theme_payload(&state.save_values());
        let pending_path = state
            .pending_background
            .as_ref()
            .map(|pending| pending.path.clone());
        let clear_background = state.clear_background_image;
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let space_id = request_space_id.as_deref();
            let saved = if owned {
                rest.update_theme(space_id, &theme_id, &payload).await?
            } else {
                rest.create_theme(space_id, &payload).await?
            };
            let saved = if let Some(path) = pending_path {
                rest.put_theme_background(space_id, &saved.id, background_file(&path)?)
                    .await?
            } else if clear_background {
                rest.delete_theme_background(space_id, &saved.id).await?
            } else {
                saved
            };
            let space = match space_id.filter(|_| !owned) {
                Some(space_id) => Some(rest.set_space_theme(space_id, Some(&saved.id)).await?),
                None => None,
            };
            Ok((saved, space))
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving = false;
                match result {
                    Ok((saved, space)) => {
                        modal.client_state.update(cx, |client_state, cx| {
                            client_state.add_custom_theme(saved.clone());
                            if let Some(space) = space {
                                client_state.update_space(space);
                            }
                            cx.notify();
                        });
                        if !owned && space_id.is_none() {
                            cx.emit(ThemeCreatorEvent::SelectUserTheme(saved.id.clone()));
                        }
                        theme_creator_store::update(cx, |state| {
                            state.errors.clear();
                            if !owned {
                                state.loaded_type = ThemeCreatorLoadedType::Custom;
                            }
                            state.load_values(&saved);
                        });
                    }
                    Err(error) => Self::apply_rest_errors(&error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_theme(&mut self, cx: &mut Context<Self>) {
        let state = theme_creator_store::read(cx);
        if state.values.id.is_empty() {
            return;
        }
        let space_id = state.space_id.clone();
        let theme_id = state.values.id.clone();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let request_theme_id = theme_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.delete_theme(request_space_id.as_deref(), &request_theme_id)
                .await
        });
        cx.spawn(async move |modal, cx| {
            if request.await.is_err() {
                return;
            }
            let _ = modal.update(cx, |modal, cx| {
                let deleting_current = modal.client_state.read(cx).current_theme_id.as_deref()
                    == Some(theme_id.as_str());
                modal.client_state.update(cx, |client_state, cx| {
                    client_state.remove_custom_theme(&theme_id);
                    cx.notify();
                });
                if space_id.is_none() && deleting_current {
                    let fallback = if theme_creator_store::prefers_dark(cx) {
                        "baseDark"
                    } else {
                        "baseLight"
                    };
                    cx.emit(ThemeCreatorEvent::SelectUserTheme(fallback.to_owned()));
                }
                theme_creator_store::update(cx, |state| state.reset_to_base_theme());
            });
        })
        .detach();
    }

    fn toggle_preview(cx: &mut Context<Self>) {
        if theme_creator_store::read(cx).in_preview {
            theme_creator_store::update(cx, |state| {
                state.stop_preview();
            });
            return;
        }
        theme_creator_store::update(cx, |state| state.start_preview(None));
        cx.emit(ThemeCreatorEvent::StartPreview);
    }

    pub(super) fn sidebar_right(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let account_id = self.account_id(cx);
        let themes = self.loadable_themes(cx);
        let state = theme_creator_store::read(cx);
        let owned = state.owned_by(account_id.as_deref());
        let loaded_type = state.loaded_type;
        let user_interacted = state.user_interacted;
        let in_preview = state.in_preview;
        let name_empty = state.name_empty();
        let filters = state.filters.clone();
        let values = state.values.clone();
        let draft_exists = cx.global::<DraftStore>().theme_draft_exists(&values);

        let reset_button = Button::new(
            "theme-creator-reset",
            t("settings:themeCreator.actions.reset"),
            ButtonProps {
                color: Color::Danger.into(),
                expand: true,
                disabled: !user_interacted || in_preview,
                ..ButtonProps::default()
            },
        )
        .on_click(|_event, _window, cx| theme_creator_store::update(cx, |state| state.reset()));
        let preview_button = Button::new(
            "theme-creator-preview",
            if in_preview {
                t("settings:themeCreator.preview.stopShort")
            } else {
                t("settings:themeCreator.preview.preview")
            },
            ButtonProps {
                expand: true,
                disabled: loaded_type == ThemeCreatorLoadedType::Default
                    || owned
                    || !user_interacted,
                ..ButtonProps::default()
            },
        )
        .on_click(cx.listener(|_modal, _event, _window, cx| Self::toggle_preview(cx)));

        let radios: Vec<AnyElement> = ThemeCreatorLoadedType::ALL
            .into_iter()
            .map(|option| {
                Radio::new(
                    SharedString::from(format!("theme-creator-loaded-{}", option.value())),
                    RadioProps {
                        checked: loaded_type == option,
                        size: SizeValue::Size(Size::Sm),
                        ..RadioProps::default()
                    },
                )
                .label(t(option.label_key()))
                .on_select(move |_window, cx| {
                    theme_creator_store::update(cx, |state| state.loaded_type = option);
                })
                .into_any_element()
            })
            .collect();

        let options: Vec<SelectOption> = themes
            .iter()
            .map(|theme| SelectOption {
                value: theme.id.clone().into(),
                label: theme.name.clone().into(),
                variant: Some(Variant::Soft),
                content: None,
            })
            .collect();
        let has_themes = !themes.is_empty();
        let select = Select::new(
            "theme-creator-pick",
            SelectProps {
                color: Color::Primary.into(),
                disabled: !has_themes,
                ..SelectProps::default()
            },
            options,
            (!values.id.is_empty()).then(|| values.id.clone().into()),
        )
        .placeholder(t("settings:themeCreator.manage.pickTheme"))
        .on_change(move |theme_id, _window, cx| {
            let Some(theme) = themes.iter().find(|theme| theme.id == theme_id.as_ref()) else {
                return;
            };
            let theme = theme.clone();
            theme_creator_store::update(cx, |state| state.load_values(&theme));
        });

        let draft_values = values.clone();
        let delete_draft =
            (loaded_type == ThemeCreatorLoadedType::Draft && draft_exists).then(|| {
                Button::new(
                    "theme-creator-delete-draft",
                    t("settings:themeCreator.actions.deleteDraft"),
                    ButtonProps {
                        color: Color::Danger.into(),
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    cx.global_mut::<DraftStore>()
                        .delete_theme_draft(&draft_values);
                    cx.refresh_windows();
                })
            });
        let delete_theme = (loaded_type == ThemeCreatorLoadedType::Custom
            && !values.id.trim().is_empty())
        .then(|| {
            Button::new(
                "theme-creator-delete-theme",
                t("settings:themeCreator.actions.deleteTheme"),
                ButtonProps {
                    color: Color::Danger.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(cx.listener(|modal, _event, _window, cx| modal.delete_theme(cx)))
        });

        let mut filter_boxes: Vec<AnyElement> = vec![
            Checkbox::new(
                "theme-creator-filter-all",
                CheckboxProps {
                    checked: filters.is_empty(),
                    ..CheckboxProps::default()
                },
            )
            .label(t("settings:themeCreator.manage.all"))
            .on_change(|_checked, _window, cx| {
                theme_creator_store::update(cx, |state| state.filters.clear());
            })
            .into_any_element(),
        ];
        filter_boxes.extend(ThemeCreatorFilter::ALL.into_iter().map(|filter| {
            Checkbox::new(
                SharedString::from(format!("theme-creator-filter-{}", filter.label_key())),
                CheckboxProps {
                    checked: filters.contains(&filter),
                    ..CheckboxProps::default()
                },
            )
            .label(t(filter.label_key()))
            .on_change(move |_checked, _window, cx| {
                theme_creator_store::update(cx, |state| state.toggle_filter(filter));
            })
            .into_any_element()
        }));

        let save_disabled = !user_interacted || name_empty;
        let draft_save_values = values.clone();
        let draft_button = Button::new(
            "theme-creator-draft",
            if draft_exists {
                t("settings:themeCreator.actions.updateDraft")
            } else {
                t("settings:themeCreator.actions.saveDraft")
            },
            ButtonProps {
                color: Color::Warning.into(),
                expand: true,
                disabled: save_disabled || owned,
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, _window, cx| {
            let drafts = cx.global_mut::<DraftStore>();
            if drafts.theme_draft_exists(&draft_save_values) {
                drafts.update_theme_draft(&draft_save_values);
            } else {
                drafts.save_theme_draft(&draft_save_values);
            }
            cx.refresh_windows();
        });
        let publish_button = Button::new(
            "theme-creator-publish",
            if owned {
                t("settings:themeCreator.actions.update")
            } else {
                t("settings:themeCreator.actions.publish")
            },
            ButtonProps {
                color: Color::Success.into(),
                expand: true,
                disabled: save_disabled,
                loading: self.saving,
                ..ButtonProps::default()
            },
        )
        .on_click(cx.listener(move |modal, _event, _window, cx| modal.save_theme(owned, cx)));

        paper(
            PaperProps {
                elevation: paper::embossed(4, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .flex_col()
        .justify_between()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .p(px(SIDEBAR_PADDING))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(BUTTON_GAP))
                        .child(reset_button)
                        .child(preview_button),
                )
                .child(divider(cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.5))
                        .child(centered_text(t("settings:themeCreator.manage.loadThemes")))
                        .child(div().flex().flex_row().gap(px(RADIO_GAP)).children(radios)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.5))
                        .child(select)
                        .children(delete_draft)
                        .children(delete_theme),
                )
                .child(divider(cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(centered_text(t("settings:themeCreator.manage.filters")))
                        .child(div().flex().flex_col().children(filter_boxes)),
                ),
        )
        .child(
            div().flex().flex_col().child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .gap(px(BUTTON_GAP))
                    .child(draft_button)
                    .child(publish_button),
            ),
        )
        .into_any_element()
    }
}
