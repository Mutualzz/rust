use gpui::{App, IntoElement, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography, icon_slot};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::stores::updater_store::{self, UpdaterStage};

const ICON_SIZE: f32 = 48.0;
const BODY_MAX_WIDTH: f32 = 420.0;

pub fn update_required_screen(
    on_retry: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let store = updater_store::store(cx);
    let stage = store.map(|store| store.stage);
    let is_busy = matches!(
        stage,
        Some(UpdaterStage::Checking | UpdaterStage::Downloading | UpdaterStage::Restarting)
    );
    let is_ready = stage == Some(UpdaterStage::Ready);

    let body = match stage {
        None => t("common:updateRequired.bodyWeb"),
        Some(_) if is_busy || is_ready => t("common:updateRequired.body"),
        Some(_) => t("common:updateRequired.notFound"),
    };

    let large = ButtonProps {
        size: SizeValue::Size(Size::Lg),
        ..ButtonProps::default()
    };
    let button = match stage {
        None => Button::new("update-required-reload", t("common:reload"), large)
            .on_click(move |_event, window, cx| on_retry(window, cx)),
        Some(_) if is_ready => Button::new(
            "update-required-restart",
            t("common:updater.restartToUpdate"),
            large,
        )
        .on_click(|_event, _window, cx| updater_store::restart_for_update(cx)),
        Some(_) => Button::new(
            "update-required-retry",
            if is_busy {
                t("common:updater.pleaseWait")
            } else {
                t("common:retry")
            },
            ButtonProps {
                disabled: is_busy,
                ..large
            },
        )
        .on_click(move |_event, window, cx| on_retry(window, cx)),
    };

    let progress = store
        .filter(|store| store.stage == UpdaterStage::Downloading)
        .map(|store| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(store.progress_label())
        });

    div()
        .flex()
        .flex_col()
        .size_full()
        .items_center()
        .justify_center()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(3.0))
        .child(icon_slot(
            ICON_SIZE,
            Icon::new(IconName::Download).weight(Weight::Fill),
        ))
        .child(
            div()
                .typography(TypographyLevel::TitleLg)
                .text_center()
                .child(t("common:updateRequired.title")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(cx.theme().typography.colors.secondary)
                .text_center()
                .max_w(px(BODY_MAX_WIDTH))
                .child(body),
        )
        .child(button)
        .children(progress)
}
