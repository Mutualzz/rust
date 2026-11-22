use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip, TooltipProps,
};
use mutualzz_ui_core::{
    Size, SizeValue, Theme, ThemeStyle, TypographyLevel, Variant, theme_spacing,
};

use super::{SIDEBAR_WIDTH, SpaceSettingsModal};
use crate::components::icon_button;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    BASE_DARK_ID, BASE_LIGHT_ID, blob_grid, color_circle, grid_layout, section_divider, theme_blob,
    theme_tooltip,
};
use crate::stores::theme_store::{build_custom_theme, built_in_themes};

const PAGE_MAX_WIDTH: f32 = 720.0;
const MODAL_WIDTH_FRACTION: f32 = 0.6;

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

    fn space_theme_blob(
        &self,
        theme: &Theme,
        active_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = active_id == Some(theme.id.as_ref());
        let theme_id = theme.id.to_string();
        let modal = cx.weak_entity();
        let pending = self.setting_space_theme;
        theme_blob(
            SharedString::from(format!("space-theme-{}", theme.id)),
            color_circle(theme.colors.background),
            theme_tooltip(theme),
            selected.then_some(IconName::Check),
            move |_window, cx| {
                if selected || pending {
                    return;
                }
                let theme_id = theme_id.clone();
                let _ = modal.update(cx, |modal, cx| modal.set_space_theme(Some(theme_id), cx));
            },
            cx,
        )
    }

    pub(super) fn theme_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let (active_id, custom_themes) = {
            let state = self.client_state.read(cx);
            (
                state.space_theme_id(&self.space_id).map(str::to_owned),
                state
                    .custom_themes
                    .iter()
                    .filter(|theme| theme.space_id.as_deref() == Some(self.space_id.as_str()))
                    .map(build_custom_theme)
                    .collect::<Vec<Theme>>(),
            )
        };
        let available = (f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION
            - SIDEBAR_WIDTH
            - f32::from(theme_spacing(3.0)) * 2.0)
            .min(PAGE_MAX_WIDTH);
        let layout = grid_layout(available);
        let themes = built_in_themes();
        let default_blobs: Vec<AnyElement> = [BASE_DARK_ID, BASE_LIGHT_ID]
            .iter()
            .filter_map(|id| themes.iter().find(|theme| theme.id.as_ref() == *id))
            .map(|theme| self.space_theme_blob(theme, active_id.as_deref(), cx))
            .collect();
        let color_themes: Vec<&Theme> = themes
            .iter()
            .filter(|theme| theme.id.as_ref() != BASE_DARK_ID && theme.id.as_ref() != BASE_LIGHT_ID)
            .collect();
        let normal_blobs: Vec<AnyElement> = color_themes
            .iter()
            .filter(|theme| theme.style == ThemeStyle::Normal)
            .map(|theme| self.space_theme_blob(theme, active_id.as_deref(), cx))
            .collect();
        let gradient_blobs: Vec<AnyElement> = color_themes
            .iter()
            .filter(|theme| theme.style == ThemeStyle::Gradient)
            .map(|theme| self.space_theme_blob(theme, active_id.as_deref(), cx))
            .collect();
        let custom_blobs: Vec<AnyElement> = custom_themes
            .iter()
            .map(|theme| self.space_theme_blob(theme, active_id.as_deref(), cx))
            .collect();
        let section =
            |label: &str, id: &'static str, blobs: Vec<AnyElement>, cx: &mut Context<Self>| {
                div()
                    .flex()
                    .flex_col()
                    .child(section_divider(label, cx))
                    .child(blob_grid(id, blobs, &layout, false))
            };
        let clear_disabled = self.setting_space_theme || active_id.is_none();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .w_full()
            .max_w(px(PAGE_MAX_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(t("space:theme.description")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(2.5))
                            .child(
                                Tooltip::new(
                                    "space-theme-clear-tooltip",
                                    TooltipProps {
                                        placement: mutualzz_ui::TooltipPlacement::Top,
                                        ..crate::components::tooltip::props(t("space:theme.clear"))
                                    },
                                )
                                .child(
                                    IconButton::new(
                                        "space-theme-clear",
                                        Icon::new(IconName::ArrowClockwise).weight(Weight::Fill),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Soft,
                                            disabled: clear_disabled,
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |modal, _event, _window, cx| {
                                            modal.set_space_theme(None, cx)
                                        },
                                    )),
                                ),
                            )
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
                            ),
                    ),
            )
            .child(section(
                &t("settings:appearance.defaultThemes"),
                "space-default-themes",
                default_blobs,
                cx,
            ))
            .when(!normal_blobs.is_empty(), |column| {
                column.child(section(
                    &t("settings:appearance.normal"),
                    "space-normal-themes",
                    normal_blobs,
                    cx,
                ))
            })
            .when(!gradient_blobs.is_empty(), |column| {
                column.child(section(
                    &t("settings:appearance.gradient"),
                    "space-gradient-themes",
                    gradient_blobs,
                    cx,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(section_divider(&t("space:theme.spaceThemes"), cx))
                    .when(custom_blobs.is_empty(), |column| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .px(theme_spacing(3.0))
                                .py(theme_spacing(2.0))
                                .child(t("space:theme.noCustomThemes")),
                        )
                    })
                    .when(!custom_blobs.is_empty(), |column| {
                        column.child(blob_grid(
                            "space-custom-themes",
                            custom_blobs,
                            &layout,
                            false,
                        ))
                    }),
            )
            .into_any_element()
    }
}
