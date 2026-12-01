pub mod quick_switcher_button;
mod quick_switcher_row;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, Hsla, KeyDownEvent,
    MouseButton, ScrollHandle, Subscription, Window, accesskit::Role, div, prelude::*, px,
    relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::quick_switcher::{
    QuickSwitcherResult, QuickSwitcherSection, SectionKind, parse_quick_switcher_query,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, InputState, InputStateEvent, PaperProps, StyledTypography, resolve_paper_styles,
};
use mutualzz_ui_core::{
    OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing, with_alpha,
};

use crate::components::paper::{self, paper};
use crate::stores::member_search;
use quick_switcher_row::QuickSwitcherRow;

const CARD_WIDTH: f32 = 600.0;
const CARD_WIDTH_FRACTION: f32 = 0.9;
const CARD_RADIUS: f32 = 16.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const LIST_HEIGHT: f32 = 420.0;
const LIST_HEIGHT_FRACTION: f32 = 0.5;
const SECTION_GAP: f32 = 1.5;
const ROW_GAP: f32 = 0.25;
const SEARCH_ICON_SIZE: f32 = 20.0;
const SEARCH_TEXT_SIZE: f32 = 17.6;
const SEARCH_LINE_HEIGHT: f32 = 1.2;
const DIVIDER_ALPHA: u8 = 40;
const KEY_TEXT_SIZE: f32 = 11.2;
const KEY_PADDING_Y: f32 = 1.6;
const KEY_PADDING_X: f32 = 6.4;
const KEY_RADIUS: f32 = 5.0;

const KEY_HINTS: [(&str, &str); 4] = [
    ("↑↓", "common:quickSwitcher.hints.navigate"),
    ("↵", "common:quickSwitcher.hints.open"),
    ("@", "common:quickSwitcher.hints.people"),
    ("#", "common:quickSwitcher.hints.channels"),
];

pub enum QuickSwitcherEvent {
    OpenChannel(String),
    OpenDirectMessage(String),
}

pub struct QuickSwitcher {
    client_state: Entity<ClientState>,
    rest: RestClient,
    active_channel_id: Option<String>,
    active_space_id: Option<String>,
    query: Entity<InputState>,
    selected_id: Option<String>,
    focused_once: bool,
    list_scroll: ScrollHandle,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<QuickSwitcherEvent> for QuickSwitcher {}

fn section_label_key(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Recent => "common:quickSwitcher.sections.recent",
        SectionKind::Friends => "common:quickSwitcher.sections.friends",
        SectionKind::Unread => "common:quickSwitcher.sections.unread",
        SectionKind::Results => "common:quickSwitcher.sections.results",
    }
}

fn result_positions(sections: &[QuickSwitcherSection]) -> Vec<(&QuickSwitcherResult, usize)> {
    let mut child_index = 0;
    let mut positions = Vec::new();
    for section in sections {
        child_index += 1;
        for result in &section.results {
            positions.push((result, child_index));
            child_index += 1;
        }
    }
    positions
}

fn active_index(positions: &[(&QuickSwitcherResult, usize)], selected_id: Option<&str>) -> usize {
    positions
        .iter()
        .position(|(result, _child_index)| Some(result.id()) == selected_id)
        .unwrap_or(0)
}

fn chosen_event(result: &QuickSwitcherResult) -> QuickSwitcherEvent {
    match result.channel_id() {
        Some(channel_id) => QuickSwitcherEvent::OpenChannel(channel_id.to_owned()),
        None => QuickSwitcherEvent::OpenDirectMessage(result.id().to_owned()),
    }
}

impl QuickSwitcher {
    pub fn new(
        client_state: Entity<ClientState>,
        rest: RestClient,
        active_channel_id: Option<String>,
        active_space_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let muted = cx.theme().typography.colors.muted;
        let query = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("common:quickSwitcher.placeholder"))
                .with_placeholder_color(muted)
        });
        let query_edited = cx.subscribe(&query, |switcher, query, _event: &InputStateEvent, cx| {
            switcher.selected_id = None;
            switcher.list_scroll.scroll_to_item(0);
            let text = query.read(cx).text().to_owned();
            let parsed = parse_quick_switcher_query(&text);
            let member_query = if parsed.show_people { parsed.text } else { "" };
            member_search::search_mutual(&switcher.client_state, member_query, cx);
            cx.notify();
        });
        let state_changed = cx.observe(&client_state, |_switcher, _state, cx| cx.notify());
        let released = cx.on_release(|switcher, cx| {
            member_search::search_mutual(&switcher.client_state, "", cx);
        });
        Self {
            client_state,
            rest,
            active_channel_id,
            active_space_id,
            query,
            selected_id: None,
            focused_once: false,
            list_scroll: ScrollHandle::new(),
            _subscriptions: [query_edited, state_changed, released],
        }
    }

    fn sections(&self, cx: &gpui::App) -> Vec<QuickSwitcherSection> {
        self.client_state.read(cx).quick_switcher_sections(
            self.query.read(cx).text(),
            self.active_channel_id.as_deref(),
            self.active_space_id.as_deref(),
        )
    }

    fn handle_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if !matches!(key, "down" | "up" | "enter") {
            return;
        }
        let sections = self.sections(cx);
        let positions = result_positions(&sections);
        if positions.is_empty() {
            return;
        }
        cx.stop_propagation();
        let active = active_index(&positions, self.selected_id.as_deref());
        let next = match key {
            "down" => (active + 1) % positions.len(),
            "up" => (active + positions.len() - 1) % positions.len(),
            _ => {
                cx.emit(chosen_event(positions[active].0));
                return;
            }
        };
        let (result, child_index) = positions[next];
        self.selected_id = Some(result.id().to_owned());
        self.list_scroll.scroll_to_item(child_index);
        cx.notify();
    }

    fn section_label(kind: SectionKind, first: bool, muted: Hsla) -> AnyElement {
        div()
            .flex_none()
            .when(!first, |label| {
                label.mt(theme_spacing(SECTION_GAP - ROW_GAP))
            })
            .px(theme_spacing(1.5))
            .py(theme_spacing(0.75))
            .typography(TypographyLevel::LabelXs)
            .text_color(muted)
            .child(t(section_label_key(kind)))
            .into_any_element()
    }

    fn list_children(
        &mut self,
        card_color: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let muted = cx.theme().typography.colors.muted;
        let sections = self.sections(cx);
        let selected_id = {
            let positions = result_positions(&sections);
            let active = active_index(&positions, self.selected_id.as_deref());
            positions
                .get(active)
                .map(|(result, _child_index)| result.id().to_owned())
        };
        let mut children = Vec::new();
        for (section_index, section) in sections.into_iter().enumerate() {
            children.push(Self::section_label(section.kind, section_index == 0, muted));
            for result in section.results {
                let result_id = result.id().to_owned();
                let selected = selected_id.as_deref() == Some(result_id.as_str());
                let chosen = result.clone();
                let row = QuickSwitcherRow::new(result, self.client_state.read(cx));
                children.push(
                    row.render(selected, card_color, &self.rest, window, cx)
                        .on_mouse_move(cx.listener(move |switcher, _event, _window, cx| {
                            if switcher.selected_id.as_deref() != Some(result_id.as_str()) {
                                switcher.selected_id = Some(result_id.clone());
                                cx.notify();
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |_switcher, _event, _window, cx| {
                                cx.stop_propagation();
                                cx.emit(chosen_event(&chosen));
                            }),
                        )
                        .into_any_element(),
                );
            }
        }
        children
    }
}

fn key_hint(keys: &'static str, label_key: &'static str, cx: &gpui::App) -> AnyElement {
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .text_size(px(KEY_TEXT_SIZE))
                .text_color(text_colors.secondary)
                .py(px(KEY_PADDING_Y))
                .px(px(KEY_PADDING_X))
                .rounded(px(KEY_RADIUS))
                .border_1()
                .border_color(theme.colors.neutral)
                .child(keys),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.muted)
                .child(t(label_key)),
        )
        .into_any_element()
}

impl Render for QuickSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused_once {
            self.focused_once = true;
            window.focus(&self.query.focus_handle(cx), cx);
        }
        let text_colors = cx.theme().typography.colors;
        let divider = with_alpha(cx.theme().colors.neutral, DIVIDER_ALPHA);
        let viewport = window.viewport_size();
        let width = CARD_WIDTH.min(f32::from(viewport.width) * CARD_WIDTH_FRACTION);
        let list_height = LIST_HEIGHT.min(f32::from(viewport.height) * LIST_HEIGHT_FRACTION);
        let card_props = PaperProps {
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        };
        let card_color = resolve_paper_styles(cx.theme(), &card_props)
            .color_at(0.5)
            .unwrap_or_else(|| cx.theme().colors.surface.solid());
        let children = self.list_children(card_color, window, cx);
        let is_empty = children.is_empty();
        let focus_handle = self.query.focus_handle(cx);
        let hints: Vec<AnyElement> = KEY_HINTS
            .iter()
            .map(|(keys, label_key)| key_hint(keys, label_key, cx))
            .collect();

        paper(card_props, cx)
            .id("quick-switcher")
            .transition_properties(
                &[gpui::TransitionProperty::Background],
                mutualzz_ui::QUICK_TRANSITION,
                gpui::css_ease,
            )
            .flex_col()
            .w(px(width))
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .capture_key_down(cx.listener(|switcher, event: &KeyDownEvent, _window, cx| {
                switcher.handle_key(event, cx)
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .px(theme_spacing(3.0))
                    .py(theme_spacing(2.5))
                    .border_b_1()
                    .border_color(divider)
                    .child(
                        Icon::new(IconName::MagnifyingGlass)
                            .weight(Weight::Bold)
                            .size(px(SEARCH_ICON_SIZE))
                            .color(text_colors.muted),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .cursor_text()
                            .text_size(px(SEARCH_TEXT_SIZE))
                            .line_height(relative(SEARCH_LINE_HEIGHT))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(text_colors.primary)
                            .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                                window.focus(&focus_handle, cx);
                            })
                            .child(self.query.clone()),
                    ),
            )
            .child(
                div()
                    .id("quick-switcher-results")
                    .role(Role::ListBox)
                    .aria_label(t("common:quickSwitcher.label"))
                    .track_scroll(&self.list_scroll)
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(theme_spacing(ROW_GAP))
                    .p(theme_spacing(1.5))
                    .h(px(list_height))
                    .overflow_y_scroll()
                    .when(is_empty, |list| {
                        list.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.muted)
                                .text_center()
                                .p(theme_spacing(4.0))
                                .child(t("common:quickSwitcher.empty")),
                        )
                    })
                    .children(children),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .px(theme_spacing(3.0))
                    .py(theme_spacing(1.5))
                    .border_t_1()
                    .border_color(divider)
                    .children(hints),
            )
    }
}
