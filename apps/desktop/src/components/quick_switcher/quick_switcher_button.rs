use gpui::{App, ClickEvent, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, HorizontalAlign, StyledTypography,
};
use mutualzz_ui_core::{Color, ShapeValue, Size, SizeValue, TypographyLevel, Variant};

use crate::components::button;

const RADIUS: f32 = 8.0;
const PADDING: f32 = 6.0;

pub fn quick_switcher_button(
    on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    let muted = cx.theme().typography.colors.muted;
    let label = t("common:quickSwitcher.findOrStart");
    Button::new(
        "quick-switcher-button",
        label.clone(),
        ButtonProps {
            full_width: true,
            size: SizeValue::Size(Size::Sm),
            variant: Variant::Soft,
            color: ButtonColor::from(Color::Neutral),
            shape: ShapeValue::Radius(RADIUS),
            padding: Some(px(PADDING)),
            horizontal_align: HorizontalAlign::Left,
            ..button::default_props()
        },
    )
    .start_decorator(Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold))
    .content(
        div()
            .min_w_0()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(label),
    )
    .on_click(on_open)
}
