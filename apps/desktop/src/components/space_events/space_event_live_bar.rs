use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;

const BAR_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 18.0;

pub fn space_event_live_bar(
    event_name: String,
    on_details: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let success = cx.theme().colors.success;
    mutualzz_ui::paper(
        PaperProps {
            variant: PaperVariant::Soft,
            color: Color::Success.into(),
            ..PaperProps::default()
        },
        cx,
    )
    .flex_row()
    .flex_none()
    .items_center()
    .gap(theme_spacing(1.5))
    .px(theme_spacing(2.0))
    .py(theme_spacing(1.0))
    .mx(theme_spacing(2.0))
    .mt(theme_spacing(2.0))
    .rounded(px(BAR_RADIUS))
    .child(
        div().flex_none().child(
            Icon::new(IconName::CalendarStar)
                .weight(Weight::Fill)
                .size(px(ICON_SIZE)),
        ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(success)
                    .child(t("space:events.liveBar")),
            )
            .child(
                div()
                    .typography(TypographyLevel::LabelSm)
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(event_name),
            ),
    )
    .child(
        Button::new(
            "space-event-live-bar-details",
            t("space:events.details"),
            ButtonProps {
                color: Color::Success.into(),
                variant: Variant::Soft,
                size: SizeValue::Size(Size::Sm),
                ..button::default_props()
            },
        )
        .on_click(move |_click, window, cx| on_details(window, cx)),
    )
    .into_any_element()
}
