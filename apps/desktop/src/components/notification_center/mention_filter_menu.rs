use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px, white};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography};
use mutualzz_ui_core::{SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing};

use crate::components::paper::{self, paper};

pub const MENU_WIDTH: f32 = 280.0;
const MENU_RADIUS: f32 = 8.0;
const MENU_PADDING: f32 = 1.5;
const MENU_ELEVATION: i8 = 8;
const ROW_GAP: f32 = 4.0;
const ROW_PADDING_BLOCK: f32 = 2.5;
const ROW_PADDING_INLINE: f32 = 3.0;
const ROW_RADIUS: f32 = 6.0;
const CHECK_SIZE: f32 = 18.0;
const CHECK_RADIUS: f32 = 4.0;
const CHECK_BORDER: f32 = 2.0;
const CHECK_ICON_SIZE: f32 = 12.0;

pub struct MentionFilterRow {
    pub key: &'static str,
    pub label: String,
    pub checked: bool,
    pub on_toggle: crate::components::notification_center::inbox_parts::InboxAction,
}

fn check_square(checked: bool, cx: &App) -> AnyElement {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CHECK_SIZE))
        .rounded(px(CHECK_RADIUS))
        .border(px(CHECK_BORDER))
        .border_color(if checked {
            colors.primary
        } else {
            colors.neutral
        })
        .when(checked, |square| {
            square.bg(colors.primary).text_color(white()).child(
                Icon::new(IconName::Check)
                    .weight(Weight::Bold)
                    .size(px(CHECK_ICON_SIZE)),
            )
        })
        .into_any_element()
}

pub type OutsideHandler = Rc<dyn Fn(gpui::Point<gpui::Pixels>, &mut Window, &mut App)>;

pub fn mention_filter_menu(
    rows: Vec<MentionFilterRow>,
    on_outside: OutsideHandler,
    cx: &App,
) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    paper(
        PaperProps {
            elevation: MENU_ELEVATION,
            surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)),
            ..paper::default_props()
        },
        cx,
    )
    .id("mention-filter-menu")
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .occlude()
    .flex_col()
    .w(px(MENU_WIDTH))
    .rounded(px(MENU_RADIUS))
    .p(theme_spacing(MENU_PADDING))
    .on_click(|_event, _window, cx| cx.stop_propagation())
    .on_mouse_down_out(move |event, window, cx| on_outside(event.position, window, cx))
    .child(mutualzz_ui::occluder())
    .children(rows.into_iter().map(|row| {
        let on_toggle = row.on_toggle;
        div()
            .id(SharedString::from(format!("mention-filter-{}", row.key)))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(ROW_GAP))
            .w_full()
            .py(theme_spacing(ROW_PADDING_BLOCK))
            .px(theme_spacing(ROW_PADDING_INLINE))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(move |style| style.bg(surface))
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                on_toggle(window, cx);
            })
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::MEDIUM)
                    .child(row.label),
            )
            .child(check_square(row.checked, cx))
    }))
    .into_any_element()
}
