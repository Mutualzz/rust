pub mod child_safety;
pub mod link_signals;
pub mod lookup;
pub mod playground;
pub mod sections;
pub mod staff_action_card;
pub mod staff_panel_header;
pub mod staff_report_content;
pub mod staff_report_labels;
pub mod staff_report_safety_actions;
pub mod staff_requests;
pub mod staff_section_tabs;
pub mod staff_sidebar;
pub mod status;
pub mod support;

use std::future::Future;
use std::rc::Rc;

use gpui::{App, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::staff::StaffUser;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography, Surface,
    SurfaceLayers, resolve_paper_styles, surface,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::paper;

pub type StaffUserUpdated = Rc<dyn Fn(StaffUser, &mut App)>;
pub type StaffDone = Rc<dyn Fn(&mut App)>;

const CARD_RADIUS: f32 = 10.0;
const CARD_ICON_SIZE: f32 = 16.0;
const CARD_ICON_OFFSET: f32 = 3.2;
const CARD_ICON_OPACITY: f32 = 0.6;
const LOAD_MORE_MARGIN: f32 = 8.0;

pub fn spawn_staff_request<Owner, Output, Request, Finish>(
    request: Request,
    finish: Finish,
    cx: &mut Context<Owner>,
) where
    Owner: 'static,
    Output: Send + 'static,
    Request: Future<Output = anyhow::Result<Output>> + Send + 'static,
    Finish: FnOnce(&mut Owner, anyhow::Result<Output>, &mut Context<Owner>) + 'static,
{
    let task = Tokio::spawn_result(cx, request);
    cx.spawn(async move |owner, cx| {
        let result = task.await;
        let _ = owner.update(cx, |owner, cx| {
            finish(owner, result, cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn shadowless_paper(props: PaperProps, cx: &App) -> Surface {
    let styles = resolve_paper_styles(cx.theme(), &props);
    let element = div()
        .flex()
        .when_some(styles.border_color, |element, border_color| {
            element.border_1().border_color(border_color)
        })
        .when_some(styles.text_color, |element, text_color| {
            element.text_color(text_color)
        });
    surface(
        element,
        SurfaceLayers {
            shadow: None,
            background: styles.background,
            gradient: styles.gradient,
            ..SurfaceLayers::default()
        },
    )
}

pub fn staff_card(icon: IconName, cx: &App) -> Surface {
    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Soft,
            elevation: paper::embossed(1, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(1.5))
    .flex_row()
    .gap(theme_spacing(1.25))
    .items_start()
    .child(
        div()
            .flex_none()
            .mt(px(CARD_ICON_OFFSET))
            .opacity(CARD_ICON_OPACITY)
            .child(Icon::new(icon).size(px(CARD_ICON_SIZE))),
    )
}

pub fn muted_text(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .child(text.into())
}

pub fn section_title(text: impl Into<SharedString>) -> Div {
    div()
        .typography(TypographyLevel::TitleSm)
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn load_more_button(
    id: &'static str,
    loading: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .justify_center()
        .mt(px(LOAD_MORE_MARGIN))
        .child(
            Button::new(
                id,
                if loading {
                    mutualzz_i18n::t("staff:home.loading")
                } else {
                    mutualzz_i18n::t("staff:home.loadMore")
                },
                ButtonProps {
                    color: Color::Neutral.into(),
                    variant: Variant::Soft,
                    disabled: loading,
                    ..ButtonProps::default()
                },
            )
            .on_click(on_click),
        )
}
