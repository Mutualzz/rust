use gpui::{AnyElement, App, Entity, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::settings::state::SettingsState;

const BAR_RADIUS: f32 = 12.0;
const BUTTON_GAP: f32 = 10.0;

pub fn settings_unsaved_bar(state: &Entity<SettingsState>, cx: &App) -> Option<AnyElement> {
    let drafts = state.read(cx).drafts().to_vec();
    if drafts.is_empty() {
        return None;
    }
    let saving = drafts.iter().any(|draft| draft.saving);
    let can_save = drafts.iter().all(|draft| draft.can_save);
    let reset_drafts = drafts.clone();
    Some(
        paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: paper::embossed(5, 3),
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .flex_none()
        .items_center()
        .justify_between()
        .rounded(px(BAR_RADIUS))
        .mx(theme_spacing(2.0))
        .mb(theme_spacing(2.0))
        .py(theme_spacing(2.0))
        .px(theme_spacing(3.0))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .child(t("space:roles.unsavedChanges")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(BUTTON_GAP))
                .child(
                    Button::new(
                        "settings-unsaved-reset",
                        t("common:reset"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            variant: Variant::Plain,
                            disabled: saving,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        for draft in &reset_drafts {
                            (draft.on_reset)(window, cx);
                        }
                    }),
                )
                .child(
                    Button::new(
                        "settings-unsaved-save",
                        t("common:saveChanges"),
                        ButtonProps {
                            color: Color::Success.into(),
                            variant: Variant::Solid,
                            loading: saving,
                            disabled: saving || !can_save,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        for draft in &drafts {
                            (draft.on_save)(window, cx);
                        }
                    }),
                ),
        )
        .into_any_element(),
    )
}
