use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ElementId, FontWeight, SharedString, Window, accesskit, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, is_light, negate, theme_spacing, with_alpha};

const TILE_MIN_HEIGHT: f32 = 56.0;
const TILE_RADIUS: f32 = 8.0;
const TILE_IDLE_ALPHA: u8 = 6;
const TILE_HOVER_ALPHA: u8 = 12;
const TILE_DASHED_BORDER_ALPHA: u8 = 24;
const TILE_DISABLED_OPACITY: f32 = 0.6;
const TILE_TRANSITION: Duration = Duration::from_millis(120);
const CHECK_ICON_SIZE: f32 = 12.0;

pub type TileClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub enum TileRole {
    Checkbox,
    Radio,
}

pub struct OnboardingAnswerTileProps {
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub icon: Option<AnyElement>,
    pub selected: bool,
    pub dashed: bool,
    pub disabled: bool,
    pub role: Option<TileRole>,
    pub on_click: TileClickHandler,
}

pub fn onboarding_answer_tile(
    id: impl Into<ElementId>,
    props: OnboardingAnswerTileProps,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let text_colors = theme.typography.colors;
    let OnboardingAnswerTileProps {
        title,
        description,
        icon,
        selected,
        dashed,
        disabled,
        role,
        on_click,
    } = props;
    let border_color = if selected {
        colors.primary
    } else if dashed {
        with_alpha(colors.neutral, TILE_DASHED_BORDER_ALPHA)
    } else {
        gpui::transparent_black()
    };
    let on_primary = if is_light(colors.primary) {
        negate(text_colors.primary)
    } else {
        text_colors.primary
    };
    let check_badge = selected.then(|| {
        div()
            .absolute()
            .top(-theme_spacing(1.0))
            .right(-theme_spacing(1.0))
            .flex()
            .items_center()
            .justify_center()
            .p(theme_spacing(0.25))
            .rounded_full()
            .bg(colors.primary)
            .text_color(on_primary)
            .child(
                Icon::new(IconName::Check)
                    .weight(Weight::Bold)
                    .size(px(CHECK_ICON_SIZE)),
            )
    });
    div()
        .id(id)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .w_full()
        .min_h(px(TILE_MIN_HEIGHT))
        .py(theme_spacing(2.0))
        .px(theme_spacing(2.5))
        .rounded(px(TILE_RADIUS))
        .border_1()
        .when(dashed, |tile| tile.border_dashed())
        .border_color(border_color)
        .when(!dashed, |tile| {
            tile.bg(with_alpha(colors.neutral, TILE_IDLE_ALPHA))
        })
        .text_color(if dashed {
            text_colors.secondary
        } else {
            text_colors.primary
        })
        .transition_properties(
            &[
                gpui::TransitionProperty::Background,
                gpui::TransitionProperty::BorderColor,
            ],
            TILE_TRANSITION,
            gpui::css_ease,
        )
        .map(|tile| match role {
            Some(TileRole::Radio) => tile
                .role(accesskit::Role::RadioButton)
                .aria_toggled(toggled(selected)),
            Some(TileRole::Checkbox) => tile
                .role(accesskit::Role::CheckBox)
                .aria_toggled(toggled(selected)),
            None => tile.role(accesskit::Role::Button),
        })
        .aria_label(title.clone())
        .map(|tile| {
            if disabled {
                tile.opacity(TILE_DISABLED_OPACITY)
                    .cursor(gpui::CursorStyle::OperationNotAllowed)
            } else {
                tile.cursor_pointer()
                    .hover(|style| style.bg(with_alpha(colors.neutral, TILE_HOVER_ALPHA)))
                    .on_click(move |_event, window, cx| on_click(window, cx))
            }
        })
        .children(icon)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(title),
                )
                .children(description.map(|description| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .truncate()
                        .child(description)
                })),
        )
        .children(check_badge)
        .into_any_element()
}

fn toggled(selected: bool) -> accesskit::Toggled {
    if selected {
        accesskit::Toggled::True
    } else {
        accesskit::Toggled::False
    }
}

pub fn onboarding_answer_grid(columns: Option<u16>, children: Vec<AnyElement>) -> AnyElement {
    div()
        .grid()
        .grid_cols(columns.unwrap_or(1))
        .gap(theme_spacing(1.5))
        .children(children)
        .into_any_element()
}
