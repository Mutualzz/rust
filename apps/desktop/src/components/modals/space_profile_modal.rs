use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Modal, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::modals::modal_form::modal_card;
use crate::components::space::space_profile_editor::{
    SpaceProfileEditorProps, space_profile_editor,
};

const MODAL_WIDTH: f32 = 460.0;

pub struct SpaceProfileModalProps {
    pub space_name: String,
    pub editor: SpaceProfileEditorProps,
    pub on_close: ModalCloseHandler,
}

pub fn space_profile_modal(
    props: SpaceProfileModalProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    let editor = space_profile_editor(props.editor, window, cx);
    Modal::new(
        "space-profile-modal",
        props.on_close,
        modal_card(false, window, cx)
            .w(px(MODAL_WIDTH))
            .max_w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_weight(FontWeight::BOLD)
                            .child(t_args(
                                "space:spaceProfile.title",
                                &[("space", &props.space_name)],
                            )),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .child(t("space:spaceProfile.description")),
                    ),
            )
            .child(editor),
    )
    .show_close_button(false)
    .into_any_element()
}
