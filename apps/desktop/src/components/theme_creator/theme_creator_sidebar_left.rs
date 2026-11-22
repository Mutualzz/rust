use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::theme_creator::{ThemeCreatorPage, creator_pages};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, DividerColor, DividerProps,
    HorizontalAlign, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing};

use super::ThemeCreatorModal;
use crate::components::paper::{self, paper};
use crate::stores::theme_creator_store;

const SIDEBAR_WIDTH: f32 = 240.0;
const PAGE_BUTTON_PADDING: f32 = 5.0;
const PAGE_BUTTON_GAP: f32 = 5.0;
const DIVIDER_OPACITY: f32 = 0.25;

fn page_icon(page: ThemeCreatorPage) -> Icon {
    match page {
        ThemeCreatorPage::Details => Icon::new(IconName::TextAlignJustify).weight(Weight::Fill),
        ThemeCreatorPage::Base | ThemeCreatorPage::Adaptive => {
            Icon::new(IconName::Palette).weight(Weight::Fill)
        }
        ThemeCreatorPage::Feedback => Icon::new(IconName::Warning).weight(Weight::Fill),
        ThemeCreatorPage::Typography => Icon::new(IconName::TextAa),
    }
}

impl ThemeCreatorModal {
    pub(super) fn sidebar_left(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let state = theme_creator_store::read(cx);
        let adaptive = state.values.adaptive;
        let current_page = state.current_page;
        let categories = creator_pages(adaptive);
        let category_count = categories.len();
        let mut column: Vec<AnyElement> = Vec::new();
        for (index, (category, pages)) in categories.into_iter().enumerate() {
            let buttons: Vec<AnyElement> = pages
                .iter()
                .copied()
                .map(|page| {
                    let active = current_page == page;
                    Button::new(
                        SharedString::from(format!("theme-creator-page-{}", page.label_key())),
                        t(page.label_key()),
                        ButtonProps {
                            variant: if active {
                                Variant::Soft
                            } else {
                                Variant::Plain
                            },
                            disabled: active,
                            horizontal_align: HorizontalAlign::Left,
                            padding: Some(px(PAGE_BUTTON_PADDING)),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(page_icon(page))
                    .on_click(move |_event, _window, cx| {
                        theme_creator_store::update(cx, |state| state.set_page(category, page));
                    })
                    .into_any_element()
                })
                .collect();
            column.push(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .mb(theme_spacing(1.25))
                            .child(t(category.label_key())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(PAGE_BUTTON_GAP))
                            .children(buttons),
                    )
                    .into_any_element(),
            );
            if index + 1 < category_count {
                column.push(
                    mutualzz_ui::divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(DIVIDER_OPACITY)
                    .into_any_element(),
                );
            }
        }
        paper(
            PaperProps {
                elevation: paper::embossed(5, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_l_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .px(theme_spacing(2.5))
        .pt(theme_spacing(5.0))
        .gap(theme_spacing(5.0))
        .child(
            div().flex().flex_col().items_center().child(
                Checkbox::new(
                    "theme-creator-adaptive",
                    CheckboxProps {
                        checked: adaptive,
                        size: SizeValue::Size(Size::Sm),
                        ..CheckboxProps::default()
                    },
                )
                .label(t("settings:themeCreator.sidebar.adaptColorsAutomatically"))
                .on_change(|checked, _window, cx| {
                    theme_creator_store::update(cx, |state| state.set_adaptive(checked));
                }),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .children(column),
        )
        .into_any_element()
    }
}
