use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, KeyDownEvent, MouseButton,
    ScrollHandle, SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::ClientState;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::channel::channel_icon::channel_icon;
use crate::components::paper::{self, paper};

const RESULT_LIMIT: usize = 20;
const CARD_WIDTH: f32 = 560.0;
const CARD_WIDTH_FRACTION: f32 = 0.9;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: u8 = 1;
const CARD_ELEVATION_EMBOSSED: u8 = 5;
const LIST_MAX_HEIGHT_FRACTION: f32 = 0.5;
const ROW_RADIUS: f32 = 8.0;
const ROW_ELEVATION_SELECTED: u8 = 3;
const DM_ICON_SIZE: f32 = 16.0;

pub enum QuickSwitcherEvent {
    Choose(String),
}

struct QuickSwitcherResult {
    channel_id: String,
    is_space_channel: bool,
    channel_type: mutualzz_protocol::ChannelType,
    name: String,
    location: String,
    is_unread: bool,
}

pub struct QuickSwitcher {
    client_state: Entity<ClientState>,
    query: Entity<InputState>,
    selected_index: usize,
    focused_once: bool,
    list_scroll: ScrollHandle,
    _subscription: Subscription,
}

impl EventEmitter<QuickSwitcherEvent> for QuickSwitcher {}

impl QuickSwitcher {
    pub fn new(client_state: Entity<ClientState>, cx: &mut Context<Self>) -> Self {
        let query = cx
            .new(|cx| InputState::new(cx).with_placeholder(t("common:quickSwitcher.placeholder")));
        let subscription =
            cx.subscribe(&query, |switcher, _input, _event: &InputStateEvent, cx| {
                switcher.selected_index = 0;
                cx.notify();
            });
        Self {
            client_state,
            query,
            selected_index: 0,
            focused_once: false,
            list_scroll: ScrollHandle::new(),
            _subscription: subscription,
        }
    }

    fn results(&self, cx: &gpui::App) -> Vec<QuickSwitcherResult> {
        let state = self.client_state.read(cx);
        let query = self.query.read(cx).text().to_owned();
        state
            .search_quick_switcher(&query, RESULT_LIMIT)
            .into_iter()
            .map(|channel| QuickSwitcherResult {
                channel_id: channel.id.clone(),
                is_space_channel: channel.space_id.is_some(),
                channel_type: channel.channel_type,
                name: state
                    .channel_searchable_name(channel)
                    .unwrap_or_else(|| t("common:quickSwitcher.unknown").to_owned()),
                location: channel
                    .space_id
                    .as_ref()
                    .and_then(|space_id| state.spaces.iter().find(|space| &space.id == space_id))
                    .map(|space| space.name.clone())
                    .unwrap_or_else(|| t("common:notifications.directMessage").to_owned()),
                is_unread: state.read_state_unread(channel),
            })
            .collect()
    }

    fn handle_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let results = self.results(cx);
        if results.is_empty() {
            return;
        }
        let active_index = self.selected_index.min(results.len() - 1);
        match event.keystroke.key.as_str() {
            "down" => {
                cx.stop_propagation();
                self.selected_index = (active_index + 1) % results.len();
                self.list_scroll.scroll_to_item(self.selected_index);
                cx.notify();
            }
            "up" => {
                cx.stop_propagation();
                self.selected_index = (active_index + results.len() - 1) % results.len();
                self.list_scroll.scroll_to_item(self.selected_index);
                cx.notify();
            }
            "enter" => {
                cx.stop_propagation();
                cx.emit(QuickSwitcherEvent::Choose(
                    results[active_index].channel_id.clone(),
                ));
            }
            _ => {}
        }
    }

    fn result_row(
        &self,
        index: usize,
        active_index: usize,
        result: QuickSwitcherResult,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let selected = index == active_index;
        let icon = if result.is_space_channel {
            channel_icon(result.channel_type).map(|icon| icon.into_any_element())
        } else {
            Some(
                Icon::new(IconName::At)
                    .size(px(DM_ICON_SIZE))
                    .into_any_element(),
            )
        };
        let channel_id = result.channel_id.clone();
        paper(
            PaperProps {
                elevation: if selected { ROW_ELEVATION_SELECTED } else { 0 },
                ..paper::default_props()
            },
            cx,
        )
        .id(SharedString::from(format!(
            "quick-switcher-{}",
            result.channel_id
        )))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .shadow_none()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(2.0))
        .py(theme_spacing(1.5))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .on_hover(cx.listener(move |switcher, hovered: &bool, _window, cx| {
            if *hovered && switcher.selected_index != index {
                switcher.selected_index = index;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |_switcher, _event, _window, cx| {
                cx.stop_propagation();
                cx.emit(QuickSwitcherEvent::Choose(channel_id.clone()));
            }),
        )
        .children(icon)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::BodySm)
                .font_weight(if result.is_unread {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .whitespace_nowrap()
                .child(result.name),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .whitespace_nowrap()
                .child(result.location),
        )
        .into_any_element()
    }
}

impl Render for QuickSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focused_once {
            self.focused_once = true;
            window.focus(&self.query.focus_handle(cx), cx);
        }
        let muted = cx.theme().typography.colors.muted;
        let viewport = window.viewport_size();
        let width = CARD_WIDTH.min(f32::from(viewport.width) * CARD_WIDTH_FRACTION);
        let results = self.results(cx);
        let active_index = self.selected_index.min(results.len().saturating_sub(1));
        let is_empty = results.is_empty();
        let rows: Vec<AnyElement> = results
            .into_iter()
            .enumerate()
            .map(|(index, result)| self.result_row(index, active_index, result, cx))
            .collect();
        paper(
            PaperProps {
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .id("quick-switcher")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .gap(theme_spacing(2.5))
        .p(theme_spacing(4.0))
        .w(px(width))
        .rounded(px(CARD_RADIUS))
        .capture_key_down(
            cx.listener(|switcher, event: &KeyDownEvent, _window, cx| {
                switcher.handle_key(event, cx)
            }),
        )
        .child(
            Input::new(
                "quick-switcher-input",
                &self.query,
                InputProps {
                    size: SizeValue::Size(Size::Lg),
                    full_width: true,
                    ..InputProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold)),
        )
        .child(
            div()
                .id("quick-switcher-results")
                .track_scroll(&self.list_scroll)
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .max_h(viewport.height * LIST_MAX_HEIGHT_FRACTION)
                .overflow_y_scroll()
                .when(is_empty, |list| {
                    list.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .p(theme_spacing(2.0))
                            .child(t("common:quickSwitcher.empty")),
                    )
                })
                .children(rows),
        )
    }
}
