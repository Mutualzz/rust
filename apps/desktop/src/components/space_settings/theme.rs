use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_i18n::t;
use mutualzz_ui::{IconButton, IconButtonProps, StyledTypography, Tooltip, TooltipProps};
use mutualzz_ui_core::{Size, SizeValue, Theme, TypographyLevel, Variant, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::icon_button;
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::settings_modal_frame::settings_page_width;
use crate::components::theme_list::{ThemeList, ThemeListProps};
use crate::stores::theme_store::build_custom_theme;

impl SpaceSettingsModal {
    pub(super) fn ensure_space_themes(&mut self, cx: &mut Context<Self>) {
        if self.space_themes_requested {
            return;
        }
        self.space_themes_requested = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move { rest.space_themes(&space_id).await });
        cx.spawn(async move |modal, cx| {
            let Ok(themes) = request.await else {
                return;
            };
            let _ = modal.update(cx, |modal, cx| {
                modal.client_state.update(cx, |state, cx| {
                    for theme in themes {
                        state.add_custom_theme(theme);
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn set_space_theme(&mut self, theme_id: Option<String>, cx: &mut Context<Self>) {
        if self.setting_space_theme {
            return;
        }
        self.setting_space_theme = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.set_space_theme(&space_id, theme_id.as_deref()).await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.setting_space_theme = false;
                if let Ok(space) = result {
                    modal.client_state.update(cx, |state, cx| {
                        state.update_space(space);
                        cx.notify();
                    });
                    modal.space_themes_requested = false;
                    modal.ensure_space_themes(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn theme_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (active_id, custom_themes, removed_theme_ids, saved_themes) = {
            let state = self.client_state.read(cx);
            let active_id = state.space_theme_id(&self.space_id).map(str::to_owned);
            let is_space_theme = |theme: &mutualzz_protocol::ApiTheme| {
                theme.space_id.as_deref() == Some(self.space_id.as_str())
            };
            let saved_themes = state
                .custom_themes
                .iter()
                .filter(|theme| {
                    let selected_library_theme = active_id.as_deref() == Some(theme.id.as_str())
                        && theme.author_id.is_some();
                    !theme.is_removed()
                        && !is_space_theme(theme)
                        && (state.is_theme_saved(&theme.id) || selected_library_theme)
                })
                .map(build_custom_theme)
                .collect::<Vec<Theme>>();
            (
                active_id,
                state
                    .custom_themes
                    .iter()
                    .filter(|theme| is_space_theme(theme))
                    .map(build_custom_theme)
                    .collect::<Vec<Theme>>(),
                state
                    .custom_themes
                    .iter()
                    .filter(|theme| theme.is_removed() && is_space_theme(theme))
                    .map(|theme| theme.id.clone())
                    .collect::<Vec<String>>(),
                saved_themes,
            )
        };
        let available = settings_page_width(window) - f32::from(theme_spacing(4.0)) * 2.0;
        let select_modal = cx.weak_entity();
        let selected_id = active_id.clone();
        let themes = ThemeList(ThemeListProps {
            id: "space-themes",
            width: available,
            max_height: None,
            selected_id: active_id,
            none_label: t("space:theme.clear"),
            none_theme: None,
            custom_themes,
            removed_theme_ids,
            saved_themes,
            custom_label: t("space:theme.spaceThemes"),
            custom_empty_label: Some(t("space:theme.noCustomThemes")),
            on_select: std::rc::Rc::new(move |theme_id, _window, cx| {
                if theme_id == selected_id {
                    return;
                }
                let _ = select_modal.update(cx, |modal, cx| modal.set_space_theme(theme_id, cx));
            }),
            on_delete: None,
        });
        settings_card(cx)
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .items_center()
                    .child(
                        div()
                            .typography(TypographyLevel::BodyLg)
                            .font_weight(FontWeight::BOLD)
                            .child(t("settings:appearance.themes")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.25))
                            .child(
                                Tooltip::new(
                                    "space-theme-create-tooltip",
                                    TooltipProps {
                                        placement: mutualzz_ui::TooltipPlacement::Top,
                                        ..crate::components::tooltip::props(t(
                                            "space:theme.createCustom",
                                        ))
                                    },
                                )
                                .child(
                                    IconButton::new(
                                        "space-theme-create",
                                        Icon::new(IconName::Palette).weight(Weight::Fill),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Soft,
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |_modal, _event, _window, cx| {
                                            cx.emit(super::SpaceSettingsEvent::CreateTheme)
                                        },
                                    )),
                                ),
                            )
                            .child(
                                Tooltip::new(
                                    "space-theme-browse-tooltip",
                                    TooltipProps {
                                        placement: mutualzz_ui::TooltipPlacement::Top,
                                        ..crate::components::tooltip::props(t(
                                            "settings:appearance.browseThemes",
                                        ))
                                    },
                                )
                                .child(
                                    IconButton::new(
                                        "space-theme-browse",
                                        Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Soft,
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |_modal, _event, _window, cx| {
                                            cx.emit(super::SpaceSettingsEvent::BrowseThemes)
                                        },
                                    )),
                                ),
                            ),
                    ),
            )
            .child(themes)
            .into_any_element()
    }
}
