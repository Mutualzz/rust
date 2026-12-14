use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing};

use crate::components::paper::{self, paper};

const LOCK_ICON_SIZE: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NsfwLockedKind {
    Space,
    Channel,
}

pub type OpenSettingsHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn nsfw_locked_notice(
    kind: NsfwLockedKind,
    on_open_settings: OpenSettingsHandler,
    cx: &App,
) -> AnyElement {
    let title = match kind {
        NsfwLockedKind::Space => t("space:nsfwLock.spaceTitle"),
        NsfwLockedKind::Channel => t("space:nsfwLock.channelTitle"),
    };
    paper(
        PaperProps {
            elevation: 0,
            surface_role: mutualzz_ui::has_wallpaper()
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Content)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_1()
    .min_w_0()
    .h_full()
    .items_center()
    .justify_center()
    .gap(theme_spacing(2.0))
    .p(theme_spacing(5.0))
    .child(
        Icon::new(IconName::LockSimple)
            .weight(Weight::Fill)
            .size(px(LOCK_ICON_SIZE))
            .color(cx.theme().typography.colors.primary),
    )
    .child(
        div()
            .typography(TypographyLevel::H5)
            .font_weight(FontWeight::BOLD)
            .child(title),
    )
    .child(
        div()
            .typography(TypographyLevel::BodyMd)
            .text_color(cx.theme().typography.colors.muted)
            .text_center()
            .child(t("space:nsfwLock.body")),
    )
    .child(
        Button::new(
            "nsfw-locked-open-settings",
            t("space:nsfwLock.openSettings"),
            ButtonProps {
                color: Color::Primary.into(),
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, window, cx| on_open_settings(window, cx)),
    )
    .into_any_element()
}
