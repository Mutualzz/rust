use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, SharedString, Window, div, prelude::*, px, white,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, PaperProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha};

use crate::components::icon_button;
use crate::components::paper::{self, paper};

pub const INBOX_WIDTH: f32 = 560.0;
const BADGE_SIZE: f32 = 16.0;
const BADGE_PADDING_INLINE: f32 = 4.0;
const BADGE_FONT_SIZE: f32 = 10.0;
const BADGE_LIMIT: usize = 99;
const ACTION_ICON_SIZE: f32 = 14.0;
const ACTION_PADDING: f32 = 6.0;
const TAB_PADDING_BLOCK: f32 = 1.0;
const TAB_PADDING_INLINE: f32 = 2.5;
const TAB_GAP: f32 = 1.5;
const TAB_RADIUS: f32 = 6.0;
const TAB_HOVER_ALPHA: u8 = 60;
const CARD_RADIUS: f32 = 10.0;
const CARD_BORDER_ALPHA: u8 = 25;
const EMPTY_CIRCLE_SIZE: f32 = 88.0;
const EMPTY_ICON_SIZE: f32 = 40.0;
const EMPTY_INFO_DOT: f32 = 10.0;
const EMPTY_WARNING_DOT: f32 = 7.0;
const EMPTY_DESCRIPTION_MAX_WIDTH: f32 = 380.0;

pub type InboxAction = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InboxTab {
    #[default]
    ForYou,
    Unreads,
    Mentions,
    Bookmarks,
    Reminders,
    Scheduled,
}

pub fn count_badge(count: usize, cx: &App) -> Option<AnyElement> {
    if count == 0 {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(px(BADGE_SIZE))
            .h(px(BADGE_SIZE))
            .px(px(BADGE_PADDING_INLINE))
            .rounded_full()
            .bg(cx.theme().colors.danger)
            .child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_size(px(BADGE_FONT_SIZE))
                    .text_color(white())
                    .child(if count > BADGE_LIMIT {
                        "99+".to_owned()
                    } else {
                        count.to_string()
                    }),
            )
            .into_any_element(),
    )
}

pub fn inbox_icon_action(
    id: impl Into<SharedString>,
    icon: IconName,
    tooltip: impl Into<SharedString>,
    disabled: bool,
    on_click: InboxAction,
    cx: &App,
) -> AnyElement {
    let id: SharedString = id.into();
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(tooltip.into()),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Bold),
            IconButtonProps {
                variant: Variant::Soft,
                color: ButtonColor::from(Color::Neutral),
                size: SizeValue::Pixels(ACTION_ICON_SIZE),
                padding: px(ACTION_PADDING),
                disabled,
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        }),
    )
    .into_any_element()
}

pub fn mark_as_read_button(
    id: impl Into<SharedString>,
    tooltip: Option<&str>,
    disabled: bool,
    on_click: InboxAction,
    cx: &App,
) -> AnyElement {
    inbox_icon_action(
        id,
        IconName::Check,
        tooltip.unwrap_or(&t("chat:contextMenu.markAsRead")),
        disabled,
        on_click,
        cx,
    )
}

pub fn inbox_tab_button(
    tab: InboxTab,
    label: &str,
    count: usize,
    active: bool,
    on_select: InboxAction,
    cx: &App,
) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    let muted = cx.theme().typography.colors.muted;
    div()
        .id(ElementId::Name(format!("inbox-tab-{tab:?}").into()))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(120),
            gpui::css_ease,
        )
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(theme_spacing(TAB_GAP))
        .py(theme_spacing(TAB_PADDING_BLOCK))
        .px(theme_spacing(TAB_PADDING_INLINE))
        .rounded(px(TAB_RADIUS))
        .cursor_pointer()
        .when(active, |tab| tab.bg(surface))
        .when(!active, |tab| {
            tab.hover(move |style| style.bg(with_alpha(surface, TAB_HOVER_ALPHA)))
        })
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_select(window, cx);
        })
        .child(
            div()
                .typography(TypographyLevel::LabelSm)
                .font_weight(FontWeight::MEDIUM)
                .when(!active, |label| label.text_color(muted))
                .whitespace_nowrap()
                .child(label.to_owned()),
        )
        .children(count_badge(count, cx))
        .into_any_element()
}

pub struct InboxCardProps {
    pub id: SharedString,
    pub icon: AnyElement,
    pub title: String,
    pub title_node: Option<AnyElement>,
    pub subtitle: Option<String>,
    pub actions: Vec<AnyElement>,
    pub on_open: Option<InboxAction>,
    pub body: Option<AnyElement>,
    pub flush: bool,
}

pub fn inbox_card(props: InboxCardProps, cx: &App) -> AnyElement {
    let border = with_alpha(cx.theme().colors.neutral, CARD_BORDER_ALPHA);
    let muted = cx.theme().typography.colors.muted;
    let InboxCardProps {
        id,
        icon,
        title,
        title_node,
        subtitle,
        actions,
        on_open,
        body,
        flush,
    } = props;
    paper(paper::default_props(), cx)
        .id(id)
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .flex_none()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .when_some(on_open, |card, on_open| {
            card.cursor_pointer()
                .on_click(move |_event, window, cx| on_open(window, cx))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.5))
                .child(icon)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .font_weight(FontWeight::BOLD)
                                .min_w_0()
                                .when(title_node.is_none(), |title_text| title_text.truncate())
                                .map(|title_text| match title_node {
                                    Some(node) => title_text.child(node),
                                    None => title_text.child(title),
                                }),
                        )
                        .children(subtitle.map(|subtitle| {
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .truncate()
                                .child(subtitle)
                        })),
                )
                .when(!actions.is_empty(), |row| {
                    row.child(
                        div()
                            .id("inbox-card-actions")
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(0.75))
                            .on_click(|_event, _window, cx| cx.stop_propagation())
                            .children(actions),
                    )
                }),
        )
        .children(body.map(|body| {
            if flush {
                body
            } else {
                div()
                    .flex()
                    .flex_col()
                    .px(theme_spacing(2.0))
                    .pb(theme_spacing(1.75))
                    .child(body)
                    .into_any_element()
            }
        }))
        .into_any_element()
}

pub fn inbox_empty_state(icon: IconName, title: &str, description: &str, cx: &App) -> AnyElement {
    let colors = cx.theme().colors;
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(4.0))
        .py(theme_spacing(6.0))
        .text_center()
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(EMPTY_CIRCLE_SIZE))
                .rounded_full()
                .bg(colors.surface.solid())
                .text_color(colors.primary)
                .child(
                    Icon::new(icon)
                        .weight(Weight::Duotone)
                        .size(px(EMPTY_ICON_SIZE)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(6.0))
                        .right(px(-2.0))
                        .size(px(EMPTY_INFO_DOT))
                        .rounded_full()
                        .bg(colors.info),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(10.0))
                        .left(px(-6.0))
                        .size(px(EMPTY_WARNING_DOT))
                        .rounded_full()
                        .bg(colors.warning),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(title.to_owned()),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .max_w(px(EMPTY_DESCRIPTION_MAX_WIDTH))
                .child(description.to_owned()),
        )
        .into_any_element()
}

pub fn popover_surface(cx: &App) -> mutualzz_ui::Surface {
    mutualzz_ui::paper(
        PaperProps {
            variant: mutualzz_ui::PaperVariant::Elevation,
            elevation: 3,
            ..PaperProps::default()
        },
        cx,
    )
}
