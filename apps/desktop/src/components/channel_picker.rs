use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, MouseButton, SharedString, Subscription,
    Window, anchored, deferred, div, point, prelude::*, px,
};
use mutualzz_client::ClientState;
use mutualzz_client::channel_suggestions::{
    ChannelQuery, ChannelSuggestion, channel_query, channel_suggestions,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, InputState, PaperProps, StyledTypography, SurfaceLayers, resolve_paper_styles,
};
use mutualzz_ui_core::{TypographyLevel, dynamic_elevation, theme_spacing};

use crate::components::channel::channel_icon::{CHANNEL_ICON_SIZE, channel_entity_icon};
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::paper;
use crate::fonts::monospace_font;

const PICKER_GAP: f32 = 20.0;
const PICKER_RADIUS: f32 = 8.0;
const PICKER_ELEVATION: i8 = 1;
const PICKER_ELEVATION_EMBOSSED: i8 = 3;
const ROW_ELEVATION: i8 = 1;
const ROW_SELECTED_ELEVATION: i8 = 3;
const ROW_HOVER_ELEVATION: i8 = 5;
const PICKER_PRIORITY: usize = 2;

pub struct ChannelPicker {
    input: Entity<InputState>,
    client_state: Entity<ClientState>,
    space_id: String,
    query: Option<ChannelQuery>,
    dismissed: Option<ChannelQuery>,
    min_priority: usize,
    selected: usize,
    channels: Vec<ChannelSuggestion>,
    interceptor: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl ChannelPicker {
    pub fn new(
        input: Entity<InputState>,
        client_state: Entity<ClientState>,
        space_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let input_subscription = cx.observe(&input, |picker, _input, cx| picker.refresh(cx));
        let state_subscription = cx.observe(&client_state, |picker, _state, cx| {
            if picker.query.is_some() {
                picker.refresh_channels(cx);
                picker.sync_interceptor(cx);
                cx.notify();
            }
        });
        Self {
            input,
            client_state,
            space_id,
            query: None,
            dismissed: None,
            min_priority: 0,
            selected: 0,
            channels: Vec::new(),
            interceptor: None,
            _subscriptions: [input_subscription, state_subscription],
        }
    }

    pub fn with_min_priority(mut self, priority: usize) -> Self {
        self.min_priority = priority;
        self
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let selection = input.selected_range();
        let mut query = selection
            .is_empty()
            .then(|| channel_query(input.text(), selection.end))
            .flatten();
        if self.dismissed.is_some() {
            if self.dismissed == query {
                query = None;
            } else {
                self.dismissed = None;
            }
        }
        if query == self.query {
            return;
        }
        let search_changed = query.as_ref().map(|query| &query.search)
            != self.query.as_ref().map(|query| &query.search);
        if search_changed {
            self.selected = 0;
        }
        self.query = query;
        self.refresh_channels(cx);
        self.sync_interceptor(cx);
        cx.notify();
    }

    fn refresh_channels(&mut self, cx: &mut Context<Self>) {
        self.channels = match &self.query {
            Some(query) => {
                channel_suggestions(self.client_state.read(cx), &self.space_id, &query.search)
            }
            None => Vec::new(),
        };
        self.selected = self.selected.min(self.channels.len().saturating_sub(1));
    }

    fn sync_interceptor(&mut self, cx: &mut Context<Self>) {
        if self.channels.is_empty() {
            self.interceptor = None;
            return;
        }
        if self.interceptor.is_some() {
            return;
        }
        let picker = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.clone();
            let is_new_line = key == "enter" && event.keystroke.modifiers.shift;
            if is_new_line || !matches!(key.as_str(), "down" | "up" | "enter" | "tab" | "escape") {
                return;
            }
            let _ = picker.update(cx, |picker, cx| picker.handle_key(&key, window, cx));
        }));
    }

    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.channels.is_empty() || !self.input.read(cx).is_focused(window) {
            return;
        }
        cx.stop_propagation();
        match key {
            "down" => {
                self.selected = (self.selected + 1).min(self.channels.len() - 1);
                cx.notify();
            }
            "up" => {
                self.selected = self.selected.saturating_sub(1);
                cx.notify();
            }
            "enter" | "tab" => {
                if let Some(channel) = self.channels.get(self.selected) {
                    self.select(channel.id.clone(), window, cx);
                }
            }
            "escape" => {
                self.dismissed = self.query.take();
                self.channels.clear();
                self.sync_interceptor(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn select(&mut self, channel_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(query) = self.query.take() else {
            return;
        };
        self.channels.clear();
        self.sync_interceptor(cx);
        self.input.update(cx, |input, cx| {
            input.replace_range(query.range, &format!("<#{channel_id}> "), window, cx);
        });
        cx.notify();
    }

    fn render_row(
        &self,
        index: usize,
        channel: &ChannelSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let primary_text = cx.theme().typography.colors.primary;
        let secondary_text = cx.theme().typography.colors.secondary;
        let name_element = channel_name(
            &format!("channel-picker-{}", channel.id),
            &channel.name,
            ChannelNameLook {
                level: Some(TypographyLevel::BodySm),
                text_color: primary_text,
                hash: false,
            },
            window,
            cx,
        );
        let parent_element = channel.parent_name.as_deref().map(|parent_name| {
            channel_name(
                &format!("channel-picker-parent-{}", channel.id),
                parent_name,
                ChannelNameLook {
                    level: Some(TypographyLevel::BodyXs),
                    text_color: secondary_text,
                    hash: false,
                },
                window,
                cx,
            )
        });
        let theme = cx.theme();
        let styles = resolve_paper_styles(
            theme,
            &PaperProps {
                elevation: if index == self.selected {
                    ROW_SELECTED_ELEVATION
                } else {
                    ROW_ELEVATION
                },
                ..PaperProps::default()
            },
        );
        let hover = dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION);
        let channel_id = channel.id.clone();
        let icon_element = self
            .client_state
            .read(cx)
            .channels
            .get(&channel.id)
            .and_then(|channel| channel_entity_icon(channel, CHANNEL_ICON_SIZE, cx));
        let row = div()
            .id(SharedString::from(format!(
                "channel-candidate-{}",
                channel.id
            )))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.25))
            .py(theme_spacing(2.0))
            .px(theme_spacing(1.25))
            .rounded(px(PICKER_RADIUS))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |picker, _event, window, cx| {
                    cx.stop_propagation();
                    picker.select(channel_id.clone(), window, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .children(icon_element)
                    .child(
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name_element),
                    ),
            )
            .children(parent_element);
        mutualzz_ui::surface(
            div().rounded(px(PICKER_RADIUS)),
            SurfaceLayers {
                shadow: None,
                background: styles.background,
                gradient: styles.gradient,
                ..SurfaceLayers::default()
            },
        )
        .child(row)
        .into_any_element()
    }
}

impl Render for ChannelPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(query) = self.query.clone() else {
            return div().into_any_element();
        };
        if self.channels.is_empty() {
            return div().into_any_element();
        }
        let input = self.input.read(cx);
        let (Some(field), Some(caret)) = (input.bounds(), input.caret_bounds()) else {
            return div().into_any_element();
        };
        let target = Bounds::from_corners(
            point(field.left(), caret.top() - px(PICKER_GAP)),
            point(field.right(), caret.bottom() + px(PICKER_GAP)),
        );
        let secondary = cx.theme().typography.colors.secondary;
        let header = if query.search.is_empty() {
            t("chat:mentions.channels")
        } else {
            t_args(
                "chat:mentions.channelsMatching",
                &[("query", &query.search)],
            )
        };
        let channels = self.channels.clone();
        let rows: Vec<AnyElement> = channels
            .iter()
            .enumerate()
            .map(|(index, channel)| self.render_row(index, channel, window, cx))
            .collect();
        deferred(
            anchored()
                .attach(target, gpui::Anchor::TopLeft)
                .anchor(gpui::Anchor::BottomLeft)
                .child(
                    div()
                        .relative()
                        .w(field.size.width)
                        .child(
                            mutualzz_ui::paper(
                                PaperProps {
                                    elevation: paper::embossed(
                                        PICKER_ELEVATION_EMBOSSED,
                                        PICKER_ELEVATION,
                                    ),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .flex_col()
                            .w_full()
                            .rounded(px(PICKER_RADIUS))
                            .py(theme_spacing(2.0))
                            .px(theme_spacing(2.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .font_family(monospace_font())
                                    .mb(theme_spacing(2.5))
                                    .child(header),
                            )
                            .children(rows),
                        )
                        .child(mutualzz_ui::occluder()),
                ),
        )
        .with_priority(PICKER_PRIORITY.max(self.min_priority))
        .into_any_element()
    }
}
