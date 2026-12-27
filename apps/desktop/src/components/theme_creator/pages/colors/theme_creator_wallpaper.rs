use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ObjectFit, PathPromptOptions, SharedString, Window, div, img,
    prelude::*, px,
};
use mutualzz_client::theme_creator::background_content_type;
use mutualzz_client::theme_creator::wallpaper::WallpaperKey;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Slider, SliderProps, StyledTypography};
use mutualzz_ui_core::{
    Color, DEFAULT_WALLPAPER_DARK, DEFAULT_WALLPAPER_LIGHT, Size, SizeValue, TypographyLevel,
    Variant, WallpaperSettings, theme_spacing,
};

use super::super::super::ThemeCreatorPage;
use super::super::page_stack;
use crate::components::list_section::list_section_header;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field, profile_inspector_group,
};
use crate::stores::theme_creator_store;

const PREVIEW_MAX_HEIGHT: f32 = 120.0;
const PREVIEW_RADIUS: f32 = 8.0;

fn default_value(defaults: WallpaperSettings, key: WallpaperKey) -> u8 {
    match key {
        WallpaperKey::Brightness => defaults.brightness,
        WallpaperKey::Saturation => defaults.saturation,
        WallpaperKey::Overlay => defaults.overlay,
        WallpaperKey::Blur => defaults.blur,
        WallpaperKey::Chrome => defaults.chrome,
        WallpaperKey::Content => defaults.content,
        WallpaperKey::Card => defaults.card,
        WallpaperKey::Popout => defaults.popout,
        WallpaperKey::Composer => defaults.composer,
    }
}

fn wallpaper_slider(key: WallpaperKey, defaults: WallpaperSettings, cx: &App) -> AnyElement {
    let state = theme_creator_store::read(cx);
    let stored = state.wallpaper_value(key);
    let current = stored.unwrap_or_else(|| default_value(defaults, key));
    let reset: Option<InspectorAction> = stored.is_some().then(|| {
        Rc::new(move |_window: &mut Window, cx: &mut App| {
            theme_creator_store::update(cx, |state| state.reset_wallpaper_value(key));
        }) as InspectorAction
    });
    profile_inspector_field(
        InspectorField::new(
            SharedString::from(format!("theme-creator-wallpaper-{}", key.key())),
            t(&key.label_key()),
        )
        .hint(t(&key.description_key()))
        .value(format!("{current}{}", key.unit().suffix()))
        .on_reset(reset),
        Some(
            Slider::new(
                SharedString::from(format!("theme-creator-wallpaper-slider-{}", key.key())),
                SliderProps {
                    min: 0.0,
                    max: f32::from(key.max()),
                    step: 1.0,
                    ..SliderProps::default()
                },
                f32::from(current),
            )
            .on_change(move |value, _window, cx| {
                theme_creator_store::update(cx, |state| {
                    state.set_wallpaper_value(key, value.round().clamp(0.0, 255.0) as u8)
                });
            })
            .into_any_element(),
        ),
        cx,
    )
}

impl ThemeCreatorPage {
    pub(in crate::components::theme_creator) fn background_preview_url(
        &self,
        cx: &App,
    ) -> Option<gpui::ImageSource> {
        let state = theme_creator_store::read(cx);
        if let Some(pending) = &state.pending_background {
            return Some(crate::utils::local_image::resource_source(
                pending.path.clone(),
            ));
        }
        if state.clear_background_image {
            return None;
        }
        let values = &state.values;
        values
            .background_image
            .as_deref()
            .filter(|hash| !hash.is_empty() && !values.id.is_empty())
            .map(|hash| SharedString::from(self.rest.theme_background_url(&values.id, hash)).into())
    }

    fn choose_background(cx: &mut App) {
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
                theme_creator_store::update(cx, |state| state.set_pending_background(Some(path)));
            });
        })
        .detach();
    }

    fn background_image_field(&self, cx: &App) -> AnyElement {
        let preview_url = self.background_preview_url(cx);
        let has_saved_image = theme_creator_store::read(cx)
            .values
            .background_image
            .is_some();
        let image = preview_url.clone().map(|url| {
            div().flex().w_full().max_h(px(PREVIEW_MAX_HEIGHT)).child(
                img(url)
                    .id("theme-creator-background-preview")
                    .w_full()
                    .max_h(px(PREVIEW_MAX_HEIGHT))
                    .object_fit(ObjectFit::Cover)
                    .rounded(px(PREVIEW_RADIUS)),
            )
        });
        let buttons = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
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
            });
        profile_inspector_field(
            InspectorField::new(
                "theme-creator-background-image",
                t("settings:themeCreator.colors.backgroundImage"),
            )
            .hint(t("settings:themeCreator.colors.backgroundImageDescription")),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(image)
                    .child(buttons)
                    .into_any_element(),
            ),
            cx,
        )
    }

    pub(in crate::components::theme_creator) fn wallpaper_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_image = self.background_preview_url(cx).is_some();
        let image_field = self.background_image_field(cx);
        if !has_image {
            let muted = cx.theme().typography.colors.muted;
            return page_stack(
                4.0,
                vec![
                    image_field,
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t("settings:themeCreator.wallpaper.empty"))
                        .into_any_element(),
                ],
            );
        }
        let defaults = if theme_creator_store::read(cx).values.kind == "light" {
            DEFAULT_WALLPAPER_LIGHT
        } else {
            DEFAULT_WALLPAPER_DARK
        };
        let surfaces_open =
            window.use_keyed_state("theme-creator-surface-opacity", cx, |_window, _cx| false);
        let open = *surfaces_open.read(cx);
        let image_group = profile_inspector_group(
            t("settings:themeCreator.groups.image"),
            WallpaperKey::IMAGE
                .into_iter()
                .map(|key| wallpaper_slider(key, defaults, cx))
                .collect(),
            cx,
        );
        let toggle = surfaces_open.clone();
        let surfaces = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(list_section_header(
                "theme-creator-surface-opacity-header",
                t("settings:themeCreator.groups.surfaceOpacity"),
                open,
                move |_window, cx| {
                    toggle.update(cx, |open, cx| {
                        *open = !*open;
                        cx.notify();
                    });
                },
            ))
            .when(open, |section| {
                section.child(
                    div().flex().flex_col().gap(theme_spacing(2.0)).children(
                        WallpaperKey::SURFACES
                            .into_iter()
                            .map(|key| wallpaper_slider(key, defaults, cx)),
                    ),
                )
            })
            .into_any_element();
        page_stack(4.0, vec![image_field, image_group, surfaces])
    }
}
