use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_ui::{
    DividerOrientation, DividerProps, PaperProps, PaperVariant, StyledTypography, divider,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, embossed, paper};

const PANEL_RADIUS: f32 = 12.0;
const TOOLBAR_MIN_HEIGHT: f32 = 56.0;
const TOOLBAR_DIVIDER_HEIGHT: f32 = 24.0;
const TOOLBAR_DIVIDER_MARGIN: f32 = 6.0;
const TOOLBAR_DIVIDER_OPACITY: f32 = 0.4;

pub fn avatar_toolbar_divider(cx: &App) -> AnyElement {
    divider(
        DividerProps {
            orientation: DividerOrientation::Vertical,
            ..DividerProps::default()
        },
        cx,
    )
    .flex_none()
    .h(px(TOOLBAR_DIVIDER_HEIGHT))
    .mx(px(TOOLBAR_DIVIDER_MARGIN))
    .opacity(TOOLBAR_DIVIDER_OPACITY)
    .into_any_element()
}

pub struct AvatarEditorWorkspaceProps {
    pub title: SharedString,
    pub toolbar: Vec<AnyElement>,
    pub actions: Vec<AnyElement>,
    pub canvas: AnyElement,
}

pub fn avatar_editor_workspace(props: AvatarEditorWorkspaceProps, cx: &App) -> AnyElement {
    let has_toolbar = !props.toolbar.is_empty();
    let has_actions = !props.actions.is_empty();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .min_h_0()
        .min_w_0()
        .gap(theme_spacing(1.0))
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Elevation,
                    elevation: embossed(5, 1),
                    ..paper::default_props()
                },
                cx,
            )
            .id("avatar-editor-toolbar")
            .flex_row()
            .items_center()
            .flex_shrink_0()
            .gap(theme_spacing(1.0))
            .px(theme_spacing(2.0))
            .py(theme_spacing(1.0))
            .min_h(px(TOOLBAR_MIN_HEIGHT))
            .rounded(px(PANEL_RADIUS))
            .overflow_x_scroll()
            .child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .typography(TypographyLevel::TitleMd)
                    .font_weight(FontWeight::BOLD)
                    .child(props.title),
            )
            .when(has_toolbar, |toolbar| {
                toolbar.child(avatar_toolbar_divider(cx)).child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_shrink_0()
                        .gap(theme_spacing(1.0))
                        .children(props.toolbar),
                )
            })
            .child(div().flex_1())
            .when(has_actions, |toolbar| {
                toolbar.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_shrink_0()
                        .gap(theme_spacing(1.0))
                        .children(props.actions),
                )
            }),
        )
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Plain,
                    elevation: embossed(2, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_1()
            .min_w_0()
            .min_h_0()
            .rounded(px(PANEL_RADIUS))
            .overflow_hidden()
            .child(props.canvas),
        )
        .into_any_element()
}

pub fn avatar_canvas_area(id: &'static str, content: AnyElement) -> AnyElement {
    div()
        .id(id)
        .flex()
        .flex_col()
        .size_full()
        .items_center()
        .justify_center()
        .p(theme_spacing(2.0))
        .overflow_scroll()
        .child(content)
        .into_any_element()
}
