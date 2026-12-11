use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::cosmetics::creator::CosmeticCreatorPage;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, PaperVariant, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::stores::cosmetic_creator_store;

const RAIL_WIDTH: f32 = 76.0;
const RAIL_RADIUS: f32 = 12.0;
const RAIL_LABEL_SIZE: f32 = 11.0;

fn page_icon(page: CosmeticCreatorPage) -> Icon {
    let name = match page {
        CosmeticCreatorPage::Yours => IconName::UserCircle,
        CosmeticCreatorPage::New => IconName::PlusCircle,
        CosmeticCreatorPage::Library => IconName::Compass,
        CosmeticCreatorPage::Details => IconName::TextAlignJustify,
        CosmeticCreatorPage::Layers => IconName::Stack,
    };
    Icon::new(name).weight(Weight::Fill)
}

pub(super) fn cosmetic_creator_rail(cx: &App) -> AnyElement {
    let state = cosmetic_creator_store::read(cx);
    let current_page = state.current_page;
    let panel_open = state.panel_open;
    let items: Vec<AnyElement> = CosmeticCreatorPage::ALL
        .iter()
        .copied()
        .map(|page| {
            let active = panel_open && current_page == page;
            let label = t(&page.label_key());
            let id = page.value();
            div()
                .id(SharedString::from(format!("cosmetic-creator-rail-{id}")))
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(0.25))
                .cursor_pointer()
                .user_select_none()
                .on_click(move |_event, _window, cx| {
                    cosmetic_creator_store::update(cx, |state| state.toggle_page(page));
                })
                .child(
                    IconButton::new(
                        SharedString::from(format!("cosmetic-creator-rail-button-{id}")),
                        page_icon(page),
                        IconButtonProps {
                            variant: if active {
                                Variant::Soft
                            } else {
                                Variant::Plain
                            },
                            color: if active {
                                Color::Primary.into()
                            } else {
                                icon_button::default_props(cx).color
                            },
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_key_click(move |_event, _window, cx| {
                        cosmetic_creator_store::update(cx, |state| state.toggle_page(page));
                    })
                    .aria_label(label.clone()),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_size(px(RAIL_LABEL_SIZE))
                        .font_weight(if active {
                            gpui::FontWeight::BOLD
                        } else {
                            gpui::FontWeight::MEDIUM
                        })
                        .text_color(if active {
                            cx.theme().typography.colors.primary
                        } else {
                            cx.theme().typography.colors.muted
                        })
                        .text_center()
                        .child(label),
                )
                .into_any_element()
        })
        .collect();
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: paper::embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .items_center()
    .w(px(RAIL_WIDTH))
    .h_full()
    .gap(theme_spacing(1.25))
    .px(theme_spacing(0.5))
    .py(theme_spacing(1.0))
    .rounded(px(RAIL_RADIUS))
    .children(items)
    .into_any_element()
}
