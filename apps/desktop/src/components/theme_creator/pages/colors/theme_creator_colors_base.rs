use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ObjectFit, PathPromptOptions, SharedString,
    Window, div, img, prelude::*, px,
};
use gpui_phosphor::IconName;
use mutualzz_client::theme_creator::{background_content_type, with_background};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::super::super::ThemeCreatorModal;
use super::super::{ColorField, color_field, description_with_hints, hint_line, page_column};
use crate::stores::theme_creator_store;

const PREVIEW_MAX_HEIGHT: f32 = 160.0;
const PREVIEW_RADIUS: f32 = 8.0;

impl ThemeCreatorModal {
    fn background_preview_url(&self, cx: &gpui::App) -> Option<SharedString> {
        let state = theme_creator_store::read(cx);
        if let Some(pending) = &state.pending_background {
            return Some(pending.path.to_string_lossy().into_owned().into());
        }
        if state.clear_background_image {
            return None;
        }
        let values = &state.values;
        values
            .background_image
            .as_deref()
            .filter(|hash| !hash.is_empty() && !values.id.is_empty())
            .map(|hash| SharedString::from(self.rest.theme_background_url(&values.id, hash)))
    }

    fn choose_background(cx: &mut gpui::App) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            if background_content_type(&path).is_none() {
                return;
            }
            cx.update(|cx| {
                theme_creator_store::update(cx, |state| {
                    state.set_pending_background(Some(path));
                    state.update_values(|values| values.wallpaper = None);
                });
            });
        })
        .detach();
    }

    fn background_image_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let preview_url = self.background_preview_url(cx);
        let has_saved_image = theme_creator_store::read(cx)
            .values
            .background_image
            .is_some();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:themeCreator.colors.backgroundImage")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:themeCreator.colors.backgroundImageDescription")),
            )
            .children(preview_url.clone().map(|url| {
                div().flex().w_full().max_h(px(PREVIEW_MAX_HEIGHT)).child(
                    img(url)
                        .w_full()
                        .max_h(px(PREVIEW_MAX_HEIGHT))
                        .object_fit(ObjectFit::Cover)
                        .rounded(px(PREVIEW_RADIUS)),
                )
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(2.0))
                    .child(
                        Button::new(
                            "theme-creator-background-choose",
                            t("settings:themeCreator.colors.chooseBackgroundImage"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(|_event, _window, cx| Self::choose_background(cx)),
                    )
                    .when(preview_url.is_some() || has_saved_image, |row| {
                        row.child(
                            Button::new(
                                "theme-creator-background-remove",
                                t("settings:themeCreator.colors.removeBackgroundImage"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Plain,
                                    color: Color::Danger.into(),
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(|_event, _window, cx| {
                                theme_creator_store::update(cx, |state| {
                                    state.mark_clear_background_image()
                                });
                            }),
                        )
                    }),
            )
            .into_any_element()
    }

    pub(in crate::components::theme_creator) fn colors_base_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = cx.theme().colors.info;
        let warning = cx.theme().colors.warning;
        let values = theme_creator_store::read(cx).values.clone();
        let common = values.colors.common.clone().unwrap_or_else(|| {
            mutualzz_protocol::ApiThemeCommonColors {
                white: "#FFFFFF".to_owned(),
                black: "#000000".to_owned(),
            }
        });
        let background_section = self.background_image_section(cx);
        page_column(vec![
            color_field(
                ColorField {
                    allow_gradient: true,
                    id: "theme-creator-background",
                    label_key: "settings:themeCreator.colors.background",
                    description: Some(
                        t("settings:themeCreator.colors.backgroundDescription").into_any_element(),
                    ),
                    required: true,
                    value: values.colors.background.clone(),
                },
                |theme, color| *theme = with_background(theme, color),
                window,
                cx,
            ),
            background_section,
            color_field(
                ColorField {
                    allow_gradient: true,
                    id: "theme-creator-surface",
                    label_key: "settings:themeCreator.colors.surface",
                    description: Some(description_with_hints(
                        t("settings:themeCreator.colors.surfaceDescription"),
                        vec![
                            hint_line(
                                IconName::Info,
                                info,
                                t("settings:themeCreator.colors.surfaceInfo"),
                            ),
                            hint_line(
                                IconName::Warning,
                                warning,
                                t("settings:themeCreator.colors.surfaceEmbossedHint"),
                            ),
                        ],
                    )),
                    required: false,
                    value: values.colors.surface.clone(),
                },
                |theme, color| theme.colors.surface = color,
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-black",
                    label_key: "settings:themeCreator.colors.black",
                    description: Some(
                        t("settings:themeCreator.colors.blackDescription").into_any_element(),
                    ),
                    required: false,
                    value: common.black.clone(),
                },
                |theme, color| {
                    let mut common = theme.colors.common.clone().unwrap_or(
                        mutualzz_protocol::ApiThemeCommonColors {
                            white: "#FFFFFF".to_owned(),
                            black: "#000000".to_owned(),
                        },
                    );
                    common.black = color;
                    theme.colors.common = Some(common);
                },
                window,
                cx,
            ),
            color_field(
                ColorField {
                    allow_gradient: false,
                    id: "theme-creator-white",
                    label_key: "settings:themeCreator.colors.white",
                    description: Some(
                        t("settings:themeCreator.colors.whiteDescription").into_any_element(),
                    ),
                    required: false,
                    value: common.white.clone(),
                },
                |theme, color| {
                    let mut common = theme.colors.common.clone().unwrap_or(
                        mutualzz_protocol::ApiThemeCommonColors {
                            white: "#FFFFFF".to_owned(),
                            black: "#000000".to_owned(),
                        },
                    );
                    common.white = color;
                    theme.colors.common = Some(common);
                },
                window,
                cx,
            ),
        ])
    }
}
