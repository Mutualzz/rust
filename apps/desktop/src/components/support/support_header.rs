use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

use super::SupportAction;
use super::ticket_pane_header::support_icon_button;

const ICON_SIZE: f32 = 22.0;
const GAP: f32 = 12.0;
const PADDING_Y: f32 = 14.0;
const PADDING_X: f32 = 4.0;

pub struct SupportHeaderProps {
    pub title: SharedString,
    pub on_back: Option<SupportAction>,
    pub on_exit: SupportAction,
}

pub fn support_header(props: SupportHeaderProps, cx: &App) -> AnyElement {
    let leading = match props.on_back {
        Some(on_back) => support_icon_button(
            "support-header-back",
            IconName::ArrowLeft,
            t("common:back"),
            on_back,
            cx,
        )
        .into_any_element(),
        None => Icon::new(IconName::Lifebuoy)
            .weight(Weight::Fill)
            .size(px(ICON_SIZE))
            .color(cx.theme().typography.colors.primary)
            .into_any_element(),
    };
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .gap(px(GAP))
        .px(px(PADDING_X))
        .py(px(PADDING_Y))
        .child(leading)
        .child(
            div()
                .typography(TypographyLevel::TitleLg)
                .font_weight(FontWeight::BOLD)
                .flex_1()
                .child(props.title),
        )
        .child(support_icon_button(
            "support-header-exit",
            IconName::X,
            t("common:close"),
            props.on_exit,
            cx,
        ))
        .into_any_element()
}
