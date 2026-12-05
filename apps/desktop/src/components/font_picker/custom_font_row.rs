use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, SharedString, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, ButtonColor, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::{icon_button, tooltip};

const ROW_RADIUS: f32 = 8.0;
const TITLE_NOTE_GAP: f32 = 6.0;
const DETAIL_OPACITY: f32 = 0.55;
const ACTIONS_MARGIN_BLOCK: f32 = -6.0;
const HOVER_GROUP_PREFIX: &str = "font-row";

pub type FontRowHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct CustomFontRowAction {
    pub key: &'static str,
    pub label: SharedString,
    pub icon: IconName,
    pub icon_weight: Weight,
    pub danger: bool,
    pub disabled: bool,
    pub always_visible: bool,
    pub on_click: FontRowHandler,
}

pub struct CustomFontRow {
    pub id: ElementId,
    pub title: SharedString,
    pub title_font_family: Option<SharedString>,
    pub title_note: Option<SharedString>,
    pub detail: Option<SharedString>,
    pub selected: bool,
    pub selected_background: Hsla,
    pub hover_background: Hsla,
    pub actions: Vec<CustomFontRowAction>,
    pub on_select: Option<FontRowHandler>,
}

fn action_button(
    row_id: &ElementId,
    group: &SharedString,
    revealed: bool,
    action: CustomFontRowAction,
    cx: &App,
) -> AnyElement {
    let color = if action.danger {
        ButtonColor::from(Color::Danger)
    } else {
        icon_button::default_props(cx).color
    };
    let on_click = action.on_click.clone();
    let button = IconButton::new(
        SharedString::from(format!("{row_id}-{}", action.key)),
        Icon::new(action.icon).weight(action.icon_weight),
        IconButtonProps {
            size: SizeValue::Size(Size::Sm),
            color,
            disabled: action.disabled,
            ..icon_button::default_props(cx)
        },
    )
    .aria_label(action.label.clone())
    .on_click(move |_event, window, cx| {
        cx.stop_propagation();
        on_click(window, cx);
    });
    let hidden = !action.always_visible && !revealed;
    let group = group.clone();
    div()
        .when(hidden, |wrapper| {
            wrapper
                .opacity(0.0)
                .group_hover(group, |style| style.opacity(1.0))
        })
        .child(
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("{row_id}-{}-tooltip", action.key)),
                tooltip::props(action.label),
            )
            .child(button),
        )
        .into_any_element()
}

pub fn custom_font_row(row: CustomFontRow, window: &mut Window, cx: &mut App) -> AnyElement {
    let CustomFontRow {
        id,
        title,
        title_font_family,
        title_note,
        detail,
        selected,
        selected_background,
        hover_background,
        actions,
        on_select,
    } = row;
    let focus_handle = window
        .use_keyed_state(
            SharedString::from(format!("{id}-focus")),
            cx,
            |_window, cx| cx.focus_handle(),
        )
        .read(cx)
        .clone();
    let focus_inside =
        focus_handle.contains_focused(window, cx) && !focus_handle.is_focused(window);
    let revealed = selected || focus_inside;
    let muted = cx.theme().typography.colors.muted;
    let group = SharedString::from(format!("{HOVER_GROUP_PREFIX}-{id}"));
    let selectable = on_select.is_some();
    let action_elements: Vec<AnyElement> = actions
        .into_iter()
        .map(|action| action_button(&id, &group, revealed, action, cx))
        .collect();
    div()
        .id(id)
        .track_focus(&focus_handle)
        .group(group)
        .px(theme_spacing(1.25))
        .py(theme_spacing(1.0))
        .rounded(px(ROW_RADIUS))
        .when(selectable, |row| row.cursor_pointer())
        .when(selected, |row| row.bg(selected_background))
        .hover(move |style| {
            style.bg(if selected {
                selected_background
            } else {
                hover_background
            })
        })
        .when_some(on_select, |row, on_select| {
            row.on_click(move |_event, window, cx| on_select(window, cx))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap(theme_spacing(1.0))
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(if selected {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .when_some(title_font_family, |text, family| {
                                    text.font_family(family)
                                })
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(title),
                        )
                        .when_some(title_note, |content, note| {
                            content.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .font_weight(FontWeight::NORMAL)
                                    .flex_none()
                                    .ml(px(TITLE_NOTE_GAP))
                                    .whitespace_nowrap()
                                    .child(SharedString::from(format!("({note})"))),
                            )
                        }),
                )
                .when_some(detail, |content, detail| {
                    content.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .opacity(DETAIL_OPACITY)
                            .min_w_0()
                            .max_w(gpui::relative(0.5))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(detail),
                    )
                })
                .when(!action_elements.is_empty(), |content| {
                    content.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .flex_none()
                            .my(px(ACTIONS_MARGIN_BLOCK))
                            .children(action_elements),
                    )
                }),
        )
        .into_any_element()
}
