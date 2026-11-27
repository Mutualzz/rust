use gpui::{App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_client::voice::SpaceModeration;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;

pub fn space_moderated(
    moderation: SpaceModeration,
    on_close: ModalCloseHandler,
    cx: &App,
) -> Modal {
    let (title, body) = match moderation {
        SpaceModeration::Muted => (
            t("chat:voice.spaceModerated.mutedTitle"),
            t("chat:voice.spaceModerated.mutedBody"),
        ),
        SpaceModeration::Deafened => (
            t("chat:voice.spaceModerated.deafenedTitle"),
            t("chat:voice.spaceModerated.deafenedBody"),
        ),
    };
    let dismiss = on_close.clone();
    Modal::new(
        "space-moderated",
        on_close,
        mutualzz_ui::paper(
            PaperProps {
                elevation: crate::components::paper::embossed(
                    MODAL_ELEVATION_EMBOSSED,
                    MODAL_ELEVATION,
                ),
                ..PaperProps::default()
            },
            cx,
        )
        .flex_col()
        .px(theme_spacing(8.0))
        .py(theme_spacing(4.0))
        .gap(theme_spacing(2.5))
        .rounded(px(MODAL_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .child(div().typography(TypographyLevel::BodyMd).child(body))
        .child(
            Button::new(
                SharedString::from("space-moderated-dismiss"),
                t("chat:voice.spaceModerated.dismiss"),
                ButtonProps::default(),
            )
            .on_click(move |_event, window, cx| dismiss(window, cx)),
        ),
    )
}
