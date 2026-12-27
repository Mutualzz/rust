use gpui::{
    AnyElement, BoxShadow, Context, ObjectFit, Window, div, hsla, img, point, prelude::*, px,
};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, SurfaceLayers, surface};
use mutualzz_ui_core::{
    ColorLike, Size, SizeValue, Variant, theme_spacing, wallpaper_dim, wallpaper_scrim,
    wallpaper_settings, with_alpha,
};

mod preview_chat;
mod preview_message_toolbar;
mod preview_pinned_popout;
mod preview_sidebar;

use mutualzz_client::theme_creator::preview_data::{PreviewData, preview_data};

use super::ThemeCreatorPage;
use crate::components::{button, paper};
use crate::stores::{font_store, theme_creator_store, theme_store};

const FRAME_RADIUS: f32 = 12.0;
const FRAME_BORDER_ALPHA: u8 = 35;
const FRAME_SHADOW_ALPHA: f32 = 0.35;
const FRAME_SHADOW_OFFSET: f32 = 8.0;
const FRAME_SHADOW_BLUR: f32 = 32.0;

impl ThemeCreatorPage {
    fn style_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let embossed = self.preview_embossed;
        let toggle = |id: &'static str, label_key: &str, active: bool, value: bool| {
            Button::new(
                id,
                t(label_key),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if active {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |page, _event, _window, cx| {
                page.preview_embossed = value;
                cx.notify();
            }))
        };
        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(theme_spacing(1.0))
            .child(toggle(
                "theme-creator-preview-flat",
                "settings:themeCreator.mock.style.flat",
                !embossed,
                false,
            ))
            .child(toggle(
                "theme-creator-preview-embossed",
                "settings:themeCreator.mock.style.embossed",
                embossed,
                true,
            ))
            .into_any_element()
    }

    pub(super) fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let values = theme_creator_store::read(cx).preview_values();
        let owner_id = values.author_id.clone().or_else(|| self.account_id(cx));
        let font_value = values.typography.font_family.clone();
        font_store::ensure_font(font_value.as_deref(), owner_id.as_deref(), &self.rest, cx);
        let font = font_store::resolved_family(font_value.as_deref(), owner_id.as_deref(), cx)
            .unwrap_or_else(|| crate::fonts::FONT_FAMILY.into());
        let theme = theme_store::build_custom_theme(&values);
        let wallpaper_url = self.background_preview_url(cx);
        let has_wallpaper = wallpaper_url.is_some();
        let toggle = self.style_toggle(cx);
        let embossed = self.preview_embossed;
        let data = {
            let creator_space_id = theme_creator_store::read(cx).space_id.clone();
            preview_data(
                self.client_state.read(cx),
                creator_space_id.as_deref(),
                None,
            )
        };

        let frame = paper::with_prefer_embossed(embossed, || {
            mutualzz_ui::with_scoped_theme_and_wallpaper(&theme, has_wallpaper, cx, |cx| {
                let preview_theme = cx.theme();
                let background = if has_wallpaper {
                    let solid = match &preview_theme.colors.background {
                        ColorLike::LinearGradient(_) => preview_theme.colors.surface.solid(),
                        ColorLike::Solid(color) => *color,
                    };
                    SurfaceLayers {
                        background: Some(solid),
                        ..SurfaceLayers::default()
                    }
                } else {
                    SurfaceLayers::from(preview_theme.colors.background.resolve())
                };
                let border = with_alpha(preview_theme.colors.neutral, FRAME_BORDER_ALPHA);
                let text = preview_theme.typography.colors.primary;
                let wallpaper_layers = wallpaper_url.map(|url| {
                    let settings = wallpaper_settings(preview_theme);
                    let dim = wallpaper_dim(preview_theme);
                    let scrim = wallpaper_scrim(preview_theme);
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .child(
                            img(url)
                                .id("theme-creator-wallpaper")
                                .size_full()
                                .rounded(px(FRAME_RADIUS))
                                .object_fit(ObjectFit::Cover)
                                .brightness(f32::from(settings.brightness) / 100.0)
                                .saturate(f32::from(settings.saturation) / 100.0)
                                .blur(px(f32::from(settings.blur))),
                        )
                        .child(div().absolute().inset_0().rounded(px(FRAME_RADIUS)).bg(dim))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(FRAME_RADIUS))
                                .bg(scrim),
                        )
                });
                surface(
                    div()
                        .relative()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .rounded(px(FRAME_RADIUS))
                        .border_1()
                        .border_color(border)
                        .font_family(font)
                        .text_color(text),
                    SurfaceLayers {
                        shadow: Some(BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, FRAME_SHADOW_ALPHA),
                            offset: point(px(0.0), px(FRAME_SHADOW_OFFSET)),
                            blur_radius: px(FRAME_SHADOW_BLUR),
                            spread_radius: px(0.0),
                            inset: false,
                        }),
                        ..background
                    },
                )
                .children(wallpaper_layers)
                .child(self.preview_content(&data, window, cx))
                .into_any_element()
            })
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(theme_spacing(1.5))
            .child(toggle)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(mutualzz_ui::scoped_theme(
                        theme,
                        has_wallpaper,
                        paper::scoped_prefer_embossed(embossed, frame),
                    )),
            )
            .into_any_element()
    }

    fn preview_content(
        &self,
        data: &PreviewData,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> AnyElement {
        let header = self.preview_header(data, window, cx);
        let chat = self.preview_chat(data, window, cx);
        let member_list = self.preview_member_list(data, cx);
        div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(self.preview_sidebar(data, cx))
            .child(
                div()
                    .flex()
                    .flex_col_reverse()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h_0()
                            .child(chat)
                            .child(member_list),
                    )
                    .child(header),
            )
            .into_any_element()
    }
}
