use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Div, FontWeight, LetterSpacing, SharedString, TransitionProperty, Window,
    css_ease, div, prelude::*, px,
};
use mutualzz_ui::{ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing, with_alpha};

use super::playground_docs::{
    KnobValue, PREVIEW_THEME_MODES, PreviewThemeMode, capitalize, subtle_text_color,
};
use super::playground_registry::{PLAYGROUND_ENTRIES, PLAYGROUND_GROUPS};

const SIDEBAR_WIDTH: f32 = 232.0;
const SIDEBAR_PADDING_Y: f32 = 7.0;
const SIDEBAR_PADDING_X: f32 = 3.0;
const SIDEBAR_GAP: f32 = 5.5;
const SIDEBAR_BORDER_ALPHA: f32 = 0.08;
const GROUP_LABEL_PADDING_X: f32 = 3.0;
const GROUP_LABEL_PADDING_BOTTOM: f32 = 1.5;
const GROUP_LABEL_SIZE: f32 = 11.0;
const GROUP_LABEL_LETTER_SPACING: f32 = 0.08;
const NAV_ITEM_HEIGHT: f32 = 32.0;
const NAV_ITEM_PADDING_X: f32 = 3.0;
const NAV_ITEM_RADIUS: f32 = 8.0;
const NAV_ITEM_FONT_SIZE: f32 = 13.0;
const NAV_ITEM_ACTIVE_BAR: f32 = 2.0;
const NAV_ITEM_ACTIVE_ALPHA: u8 = 14;
const NAV_ITEM_ACTIVE_HOVER_ALPHA: u8 = 18;
const NAV_ITEM_HOVER_ALPHA: f32 = 0.05;
const NAV_ITEM_TRANSITION: Duration = Duration::from_millis(120);

pub type SelectEntry = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;
pub type SelectPreviewTheme = Rc<dyn Fn(PreviewThemeMode, &mut Window, &mut App)>;

fn group_label(text: &str, cx: &App) -> Div {
    div()
        .pt_0()
        .px(theme_spacing(GROUP_LABEL_PADDING_X))
        .pb(theme_spacing(GROUP_LABEL_PADDING_BOTTOM))
        .text_size(px(GROUP_LABEL_SIZE))
        .font_weight(FontWeight::BOLD)
        .letter_spacing(LetterSpacing::Em(GROUP_LABEL_LETTER_SPACING))
        .text_color(cx.theme().typography.colors.muted)
        .child(text.to_uppercase())
}

fn nav_item(
    id: &'static str,
    name: &'static str,
    active: bool,
    on_select: SelectEntry,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let primary_text = theme.typography.colors.primary;
    let background = active.then(|| with_alpha(theme.colors.primary, NAV_ITEM_ACTIVE_ALPHA));
    let hover_background = if active {
        with_alpha(theme.colors.primary, NAV_ITEM_ACTIVE_HOVER_ALPHA)
    } else {
        subtle_text_color(theme, NAV_ITEM_HOVER_ALPHA)
    };
    div()
        .id(SharedString::from(format!("playground-nav-{id}")))
        .transition_properties(
            &[
                TransitionProperty::Background,
                TransitionProperty::TextColor,
            ],
            NAV_ITEM_TRANSITION,
            css_ease,
        )
        .flex()
        .items_center()
        .w_full()
        .h(px(NAV_ITEM_HEIGHT))
        .px(theme_spacing(NAV_ITEM_PADDING_X))
        .rounded(px(NAV_ITEM_RADIUS))
        .text_size(px(NAV_ITEM_FONT_SIZE))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .cursor_pointer()
        .user_select_none()
        .text_color(if active {
            primary_text
        } else {
            theme.typography.colors.muted
        })
        .when_some(background, |item, background| item.bg(background))
        .when(active, |item| {
            item.pl(theme_spacing(NAV_ITEM_PADDING_X) - px(NAV_ITEM_ACTIVE_BAR))
                .border_l(px(NAV_ITEM_ACTIVE_BAR))
                .border_color(theme.colors.primary)
        })
        .hover(move |item| item.text_color(primary_text).bg(hover_background))
        .on_click(move |_event, window, cx| on_select(id, window, cx))
        .child(name)
        .into_any_element()
}

pub fn playground_sidebar(
    active_id: &'static str,
    on_select: SelectEntry,
    preview_theme: PreviewThemeMode,
    on_preview_theme_change: SelectPreviewTheme,
    cx: &App,
) -> AnyElement {
    let theme_group = PREVIEW_THEME_MODES.iter().fold(
        ButtonGroup::new(ButtonGroupProps {
            color: Color::Neutral.into(),
            variant: Variant::Soft,
            full_width: true,
            ..ButtonGroupProps::default()
        }),
        |group, mode| {
            let mode = *mode;
            let handler = on_preview_theme_change.clone();
            group.item(
                Button::new(
                    SharedString::from(format!("playground-preview-theme-{}", mode.knob_name())),
                    capitalize(mode.knob_name()),
                    ButtonProps {
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        size: SizeValue::Size(Size::Sm),
                        full_width: true,
                        selected: mode == preview_theme,
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, window, cx| handler(mode, window, cx)),
            )
        },
    );

    div()
        .id("playground-sidebar")
        .flex()
        .flex_col()
        .flex_none()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .overflow_y_scroll()
        .py(theme_spacing(SIDEBAR_PADDING_Y))
        .px(theme_spacing(SIDEBAR_PADDING_X))
        .gap(theme_spacing(SIDEBAR_GAP))
        .border_r_1()
        .border_color(subtle_text_color(cx.theme(), SIDEBAR_BORDER_ALPHA))
        .child(
            div()
                .flex()
                .flex_col()
                .child(group_label("Preview theme", cx))
                .child(theme_group),
        )
        .children(PLAYGROUND_GROUPS.iter().map(|group| {
            div()
                .flex()
                .flex_col()
                .child(group_label(group.label(), cx))
                .children(
                    PLAYGROUND_ENTRIES
                        .iter()
                        .filter(|entry| entry.group == *group)
                        .map(|entry| {
                            nav_item(
                                entry.id,
                                entry.name,
                                entry.id == active_id,
                                on_select.clone(),
                                cx,
                            )
                        }),
                )
        }))
        .into_any_element()
}
