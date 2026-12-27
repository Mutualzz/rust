use gpui::{App, ElementId, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{theme_spacing, with_alpha};

const BORDER_ALPHA: u8 = 30;
const HOVER_ALPHA: u8 = 8;
const RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 20.0;

pub fn dashed_add_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    disabled: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let neutral = theme.colors.neutral;
    let primary = theme.colors.primary;
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(theme_spacing(1.0))
        .p(theme_spacing(2.5))
        .w_full()
        .rounded(px(RADIUS))
        .border_1()
        .border_dashed()
        .border_color(with_alpha(neutral, BORDER_ALPHA))
        .text_color(primary)
        .font_weight(FontWeight::SEMIBOLD)
        .role(gpui::accesskit::Role::Button)
        .map(|button| {
            if disabled {
                button.cursor(gpui::CursorStyle::OperationNotAllowed)
            } else {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(with_alpha(neutral, HOVER_ALPHA)))
                    .on_click(move |_event, window, cx| on_click(window, cx))
            }
        })
        .child(
            Icon::new(IconName::PlusCircle)
                .weight(Weight::Fill)
                .size(px(ICON_SIZE)),
        )
        .child(label.into())
}
