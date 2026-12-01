use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, ObjectFit, SharedString, Subscription, Window,
    anchored, deferred, div, img, point, prelude::*, px,
};
use mutualzz_client::emoji_autocomplete::{
    EmojiSuggestion, EmojiUsage, ShortcodeQuery, can_use_custom_emoji, emoji_suggestions,
    shortcode_query,
};
use mutualzz_client::markdown::TWEMOJI_URL;
use mutualzz_client::permissions::PERMISSION_USE_EXTERNAL_EMOJIS;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::Expression;
use mutualzz_ui::{
    ActiveTheme, InputState, PaperProps, PaperVariant, StyledTypography, SurfaceLayers,
    resolve_paper_styles,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper;
use crate::components::space::space_icon::space_icon;
use crate::components::user::user_avatar::user_avatar;

const POPUP_GAP: f32 = 24.0;
const POPUP_MAX_HEIGHT: f32 = 260.0;
const POPUP_RADIUS: f32 = 8.0;
const ROW_RADIUS: f32 = 4.0;
const ROW_ACTIVE_ELEVATION: i8 = 3;
const IMAGE_SIZE: f32 = 24.0;
const IMAGE_MARGIN: f32 = 12.0;
const SOURCE_ICON_SIZE: f32 = 16.0;
const ROW_HOVER_ALPHA: f32 = 0.1;
const POPUP_PRIORITY: usize = 2;

pub struct EmojiAutocomplete {
    input: Entity<InputState>,
    client_state: Entity<ClientState>,
    rest: RestClient,
    channel_id: Option<String>,
    respect_preference: bool,
    query: Option<ShortcodeQuery>,
    dismissed: Option<ShortcodeQuery>,
    min_priority: usize,
    active: usize,
    suggestions: Vec<EmojiSuggestion>,
    interceptor: Option<Subscription>,
    _subscription: Subscription,
}

impl EmojiAutocomplete {
    pub fn new(
        input: Entity<InputState>,
        client_state: Entity<ClientState>,
        rest: RestClient,
        channel_id: Option<String>,
        respect_preference: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.observe(&input, |autocomplete, _input, cx| autocomplete.refresh(cx));
        Self {
            input,
            client_state,
            rest,
            channel_id,
            respect_preference,
            query: None,
            dismissed: None,
            min_priority: 0,
            active: 0,
            suggestions: Vec::new(),
            interceptor: None,
            _subscription: subscription,
        }
    }

    pub fn with_min_priority(mut self, priority: usize) -> Self {
        self.min_priority = priority;
        self
    }

    fn usable_custom_emojis(&self, cx: &gpui::App) -> Vec<Expression> {
        let state = self.client_state.read(cx);
        let Some(current_user_id) = state.current_user.as_ref().map(|user| user.id.clone()) else {
            return Vec::new();
        };
        let current_space_id = self
            .channel_id
            .as_ref()
            .and_then(|channel_id| state.channels.get(channel_id))
            .and_then(|channel| channel.space_id.clone())
            .filter(|space_id| state.own_space_member(space_id).is_some());
        let can_use_external = current_space_id.is_some()
            && self.channel_id.as_ref().is_some_and(|channel_id| {
                state.has_channel_permission(channel_id, PERMISSION_USE_EXTERNAL_EMOJIS)
            });
        let joined_space_ids: Vec<String> =
            state.spaces.iter().map(|space| space.id.clone()).collect();
        let usage = EmojiUsage {
            current_user_id: &current_user_id,
            current_space_id: current_space_id.as_deref(),
            can_use_external,
            joined_space_ids: &joined_space_ids,
        };
        let mut seen = std::collections::HashSet::new();
        state
            .expressions
            .iter()
            .chain(
                state
                    .spaces
                    .iter()
                    .flat_map(|space| space.expressions.iter().flatten()),
            )
            .filter(|expression| seen.insert(expression.id.clone()))
            .filter(|expression| can_use_custom_emoji(expression, &usage))
            .cloned()
            .collect()
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.respect_preference
            || crate::stores::account_settings_store::messages(cx).show_emoji_picker;
        let input = self.input.read(cx);
        let selection = input.selected_range();
        let mut query = (enabled && selection.is_empty())
            .then(|| shortcode_query(input.text(), selection.end))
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
        self.query = query;
        self.suggestions = match self.query.as_ref() {
            Some(query) => {
                let custom = self.usable_custom_emojis(cx);
                let custom_refs: Vec<&Expression> = custom.iter().collect();
                emoji_suggestions(&query.query, &custom_refs)
            }
            None => Vec::new(),
        };
        self.active = 0;
        self.sync_interceptor(cx);
        cx.notify();
    }

    fn is_visible(&self) -> bool {
        self.query.is_some() && !self.suggestions.is_empty()
    }

    fn sync_interceptor(&mut self, cx: &mut Context<Self>) {
        if !self.is_visible() {
            self.interceptor = None;
            return;
        }
        if self.interceptor.is_some() {
            return;
        }
        let autocomplete = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.clone();
            if !matches!(key.as_str(), "down" | "up" | "enter" | "tab" | "escape") {
                return;
            }
            let _ = autocomplete.update(cx, |autocomplete, cx| {
                autocomplete.handle_key(&key, window, cx)
            });
        }));
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.dismissed = self.query.take();
        self.suggestions.clear();
        self.sync_interceptor(cx);
        cx.notify();
    }

    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_visible() || !self.input.read(cx).is_focused(window) {
            return;
        }
        cx.stop_propagation();
        let count = self.suggestions.len();
        match key {
            "down" => {
                self.active = (self.active + 1) % count;
                cx.notify();
            }
            "up" => {
                self.active = (self.active + count - 1) % count;
                cx.notify();
            }
            "enter" | "tab" => {
                if let Some(suggestion) = self.suggestions.get(self.active).cloned() {
                    self.select(suggestion, window, cx);
                }
            }
            "escape" => self.hide(cx),
            _ => {}
        }
    }

    fn select(&mut self, suggestion: EmojiSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        let Some(query) = self.query.take() else {
            return;
        };
        self.suggestions.clear();
        self.sync_interceptor(cx);
        let inserted = suggestion.insert_text();
        self.input.update(cx, |input, cx| {
            input.replace_range(query.range, &inserted, window, cx);
        });
        cx.notify();
    }

    fn source(&self, expression: &Expression, cx: &mut Context<Self>) -> Option<AnyElement> {
        let secondary = cx.theme().typography.colors.secondary;
        let state = self.client_state.read(cx);
        if let Some(space) = expression
            .space_id
            .as_ref()
            .and_then(|space_id| state.spaces.iter().find(|space| &space.id == space_id))
            .cloned()
        {
            return Some(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(space_icon(
                        SharedString::from(format!("emoji-source-space-{}", expression.id)),
                        &space.name,
                        self.rest.space_icon_url(&space),
                        false,
                        SOURCE_ICON_SIZE,
                        cx,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .child(space.name.clone()),
                    )
                    .into_any_element(),
            );
        }
        if expression.space_id.is_some() {
            return None;
        }
        let author = expression
            .author_id
            .as_ref()
            .and_then(|author_id| state.users.get(author_id).cloned())
            .or_else(|| {
                state
                    .current_user
                    .clone()
                    .filter(|user| expression.author_id.as_deref() == Some(user.id.as_str()))
            })?;
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(user_avatar(
                    Some(&author),
                    &self.rest,
                    SOURCE_ICON_SIZE,
                    false,
                    cx,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(secondary)
                        .child(author.display_name().to_owned()),
                )
                .into_any_element(),
        )
    }

    fn render_row(
        &self,
        index: usize,
        suggestion: &EmojiSuggestion,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let active = index == self.active;
        let styles = resolve_paper_styles(
            &theme,
            &PaperProps {
                variant: if active {
                    PaperVariant::Elevation
                } else {
                    PaperVariant::Plain
                },
                elevation: if active { ROW_ACTIVE_ELEVATION } else { 0 },
                ..PaperProps::default()
            },
        );
        let image_url = match suggestion {
            EmojiSuggestion::Standard { hexcode, .. } => format!("{TWEMOJI_URL}/{hexcode}.svg"),
            EmojiSuggestion::Custom { expression, .. } => self.rest.expression_url(expression),
        };
        let source = match suggestion {
            EmojiSuggestion::Custom { expression, .. } => self.source(expression, cx),
            EmojiSuggestion::Standard { .. } => None,
        };
        let selected = suggestion.clone();
        let row = div()
            .id(SharedString::from(format!(
                "emoji-suggestion-{}",
                suggestion.key()
            )))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .p(theme_spacing(2.0))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(gpui::black().opacity(ROW_HOVER_ALPHA)))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |autocomplete, _event, window, cx| {
                    cx.stop_propagation();
                    autocomplete.select(selected.clone(), window, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .size(px(IMAGE_SIZE))
                            .mr(px(IMAGE_MARGIN))
                            .rounded(px(ROW_RADIUS))
                            .overflow_hidden()
                            .child(
                                img(image_url)
                                    .rounded(px(ROW_RADIUS))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(div().child(suggestion.label().to_owned())),
            )
            .children(source);
        mutualzz_ui::surface(
            div().rounded(px(ROW_RADIUS)),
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

impl Render for EmojiAutocomplete {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(query) = self
            .query
            .clone()
            .filter(|_query| !self.suggestions.is_empty())
        else {
            return div().into_any_element();
        };
        let input = self.input.read(cx);
        let (Some(field), Some(caret)) = (input.bounds(), input.caret_bounds()) else {
            return div().into_any_element();
        };
        let target = Bounds::from_corners(
            point(field.left(), caret.top() - px(POPUP_GAP)),
            point(field.right(), caret.bottom() + px(POPUP_GAP)),
        );
        let suggestions = self.suggestions.clone();
        let rows: Vec<AnyElement> = suggestions
            .iter()
            .enumerate()
            .map(|(index, suggestion)| self.render_row(index, suggestion, cx))
            .collect();
        let dismiss = cx.weak_entity();
        let header = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::EXTRA_LIGHT)
                .letter_spacing(gpui::LetterSpacing::Em(0.06))
                .child(text)
        };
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
                                    elevation: paper::embossed(1, 5),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .id("emoji-autocomplete")
                            .transition_properties(
                                &[gpui::TransitionProperty::Background],
                                mutualzz_ui::QUICK_TRANSITION,
                                gpui::css_ease,
                            )
                            .flex_col()
                            .w_full()
                            .max_h(px(POPUP_MAX_HEIGHT))
                            .overflow_y_scroll()
                            .rounded(px(POPUP_RADIUS))
                            .px(theme_spacing(2.0))
                            .on_mouse_down_out(move |_event, _window, cx| {
                                let _ =
                                    dismiss.update(cx, |autocomplete, cx| autocomplete.hide(cx));
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme_spacing(1.25))
                                    .ml(theme_spacing(2.0))
                                    .my(theme_spacing(2.0))
                                    .child(header(
                                        t("chat:expressionPreview.emojiMatching").to_owned(),
                                    ))
                                    .child(header(format!(":{}:", query.query))),
                            )
                            .child(div().flex().flex_col().children(rows)),
                        )
                        .child(mutualzz_ui::occluder()),
                ),
        )
        .with_priority(POPUP_PRIORITY.max(self.min_priority))
        .into_any_element()
    }
}
