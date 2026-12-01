use gpui::{AnyElement, App, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_ui::{IconButton, IconButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{PaperVariant, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::stores::theme_creator_store;

const PANEL_WIDTH: f32 = 280.0;
const PANEL_RADIUS: f32 = 12.0;

pub(super) fn theme_creator_side_panel(
    title: String,
    content: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: paper::embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .id("theme-creator-side-panel")
    .flex_col()
    .flex_none()
    .w(px(PANEL_WIDTH))
    .min_w(px(PANEL_WIDTH))
    .h_full()
    .gap(theme_spacing(2.5))
    .px(theme_spacing(2.0))
    .py(theme_spacing(2.0))
    .rounded(px(PANEL_RADIUS))
    .overflow_y_scroll()
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .typography(TypographyLevel::TitleMd)
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(title),
            )
            .child(
                IconButton::new(
                    "theme-creator-side-panel-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("common:close"))
                .on_click(|_event, _window, cx| {
                    theme_creator_store::update(cx, |state| state.close_panel());
                }),
            ),
    )
    .children(content)
    .into_any_element()
}
