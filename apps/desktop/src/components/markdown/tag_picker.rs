use std::time::Instant;

use gpui::{
    AnyElement, Bounds, Context, Entity, FontWeight, SharedString, Subscription, Window, anchored,
    deferred, div, point, prelude::*, px,
};
use mutualzz_client::markdown::tag_suggestions::{
    MARKDOWN_TAG_NAMES, TagSuggestionQuery, TagSuggestionStage, tag_suggestion_query,
};
use mutualzz_client::markdown::{MARKDOWN_COLOR_PRESETS, TEXT_ANIMATIONS, TEXT_EFFECTS};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, InputState, PaperProps, StyledTypography, SurfaceLayers, resolve_paper_styles,
};
use mutualzz_ui_core::{
    TypographyLevel, dynamic_elevation, parse_color, theme_spacing, with_alpha,
};

use crate::components::markdown::text_animation::{
    AnimationPaint, TextAnimationKind, animated_label,
};
use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};
use crate::components::paper;
use crate::fonts::monospace_font;
use crate::stores::account_settings_store;

const PICKER_GAP: f32 = 20.0;
const PICKER_RADIUS: f32 = 8.0;
const PICKER_ELEVATION: i8 = 1;
const PICKER_ELEVATION_EMBOSSED: i8 = 3;
const ROW_ELEVATION: i8 = 1;
const ROW_SELECTED_ELEVATION: i8 = 3;
const ROW_HOVER_ELEVATION: i8 = 5;
const PICKER_PRIORITY: usize = 2;
const SWATCH_SIZE: f32 = 16.0;
const SWATCH_RADIUS: f32 = 4.0;
const SWATCH_BORDER_ALPHA: u8 = 27;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TagPickerItem {
    Name(&'static str),
    Color {
        name: &'static str,
        hex: &'static str,
    },
    Effect(&'static str),
    Animation(&'static str),
}

impl TagPickerItem {
    fn id(&self) -> &'static str {
        match self {
            Self::Name(name)
            | Self::Color { name, .. }
            | Self::Effect(name)
            | Self::Animation(name) => name,
        }
    }
}

fn tag_picker_items(query: &TagSuggestionQuery) -> Vec<TagPickerItem> {
    let search = query.query.as_str();
    match query.stage {
        TagSuggestionStage::Name => MARKDOWN_TAG_NAMES
            .into_iter()
            .filter(|tag_name| tag_name.starts_with(search))
            .map(TagPickerItem::Name)
            .collect(),
        TagSuggestionStage::Value { tag_name: "color" } => MARKDOWN_COLOR_PRESETS
            .into_iter()
            .filter(|(name, _hex)| name.starts_with(search))
            .map(|(name, hex)| TagPickerItem::Color { name, hex })
            .collect(),
        TagSuggestionStage::Value { tag_name: "anim" } => TEXT_ANIMATIONS
            .into_iter()
            .filter(|animation| animation.starts_with(search))
            .map(TagPickerItem::Animation)
            .collect(),
        TagSuggestionStage::Value { .. } => TEXT_EFFECTS
            .into_iter()
            .filter(|effect| effect.starts_with(search))
            .map(TagPickerItem::Effect)
            .collect(),
    }
}

pub struct TagPicker {
    input: Entity<InputState>,
    query: Option<TagSuggestionQuery>,
    dismissed: Option<TagSuggestionQuery>,
    min_priority: usize,
    selected: usize,
    items: Vec<TagPickerItem>,
    effect_hover: Option<(usize, Instant)>,
    interceptor: Option<Subscription>,
    _input_subscription: Subscription,
}

impl TagPicker {
    pub fn new(input: Entity<InputState>, cx: &mut Context<Self>) -> Self {
        let input_subscription = cx.observe(&input, |picker, _input, cx| picker.refresh(cx));
        Self {
            input,
            query: None,
            dismissed: None,
            min_priority: 0,
            selected: 0,
            items: Vec::new(),
            effect_hover: None,
            interceptor: None,
            _input_subscription: input_subscription,
        }
    }

    pub fn set_min_priority(&mut self, priority: usize) {
        self.min_priority = priority;
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let enabled = account_settings_store::messages(cx).show_markdown_toolbar;
        let input = self.input.read(cx);
        let selection = input.selected_range();
        let mut query = (enabled && selection.is_empty())
            .then(|| tag_suggestion_query(input.text(), selection.end))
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
        let search_changed = query.as_ref().map(|query| (&query.stage, &query.query))
            != self
                .query
                .as_ref()
                .map(|query| (&query.stage, &query.query));
        if search_changed {
            self.selected = 0;
            self.effect_hover = None;
        }
        self.items = query.as_ref().map(tag_picker_items).unwrap_or_default();
        self.query = query;
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.sync_interceptor(cx);
        cx.notify();
    }

    fn sync_interceptor(&mut self, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            self.interceptor = None;
            return;
        }
        if self.interceptor.is_some() {
            return;
        }
        let picker = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.clone();
            if !matches!(key.as_str(), "down" | "up" | "enter" | "tab" | "escape") {
                return;
            }
            let _ = picker.update(cx, |picker, cx| picker.handle_key(&key, window, cx));
        }));
    }

    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.is_empty() || !self.input.read(cx).is_focused(window) {
            return;
        }
        cx.stop_propagation();
        match key {
            "down" => {
                self.selected = (self.selected + 1).min(self.items.len().saturating_sub(1));
                cx.notify();
            }
            "up" => {
                self.selected = self.selected.saturating_sub(1);
                cx.notify();
            }
            "enter" | "tab" => {
                if let Some(item) = self.items.get(self.selected).copied() {
                    self.pick(item, window, cx);
                }
            }
            "escape" => {
                self.dismissed = self.query.take();
                self.items.clear();
                self.sync_interceptor(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn pick(&mut self, item: TagPickerItem, window: &mut Window, cx: &mut Context<Self>) {
        let Some(query) = self.query.clone() else {
            return;
        };
        match item {
            TagPickerItem::Name(tag_name) => {
                let replacement = format!("[{tag_name}=");
                self.input.update(cx, |input, cx| {
                    input.replace_range(query.range, &replacement, window, cx);
                });
            }
            TagPickerItem::Color { name, .. } => {
                self.insert_value("color", name, &query, window, cx);
            }
            TagPickerItem::Effect(effect) => {
                self.insert_value("effect", effect, &query, window, cx);
            }
            TagPickerItem::Animation(animation) => {
                self.insert_value("anim", animation, &query, window, cx);
            }
        }
    }

    fn insert_value(
        &mut self,
        tag_name: &str,
        value: &str,
        query: &TagSuggestionQuery,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input.update(cx, |input, cx| {
            let text = input.text();
            let Some(before) = text.get(..query.range.start) else {
                return;
            };
            let after = text.get(query.range.end..).unwrap_or_default();
            let open_tag = format!("[{tag_name}={value}]");
            let next = format!("{before}{open_tag}[/{tag_name}]{after}");
            let caret = query.range.start + open_tag.len();
            input.replace_and_select(next, caret..caret, window, cx);
        });
    }

    fn item_label(
        &self,
        index: usize,
        item: TagPickerItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<String>) {
        let theme = cx.theme();
        match item {
            TagPickerItem::Name(tag_name) => (
                div().child(format!("[{tag_name}=")).into_any_element(),
                Some(t(&format!(
                    "common:markdown.tagSuggestions.{tag_name}Description"
                ))),
            ),
            TagPickerItem::Color { name, hex } => (
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .size(px(SWATCH_SIZE))
                            .rounded(px(SWATCH_RADIUS))
                            .bg(parse_color(hex).unwrap_or_default())
                            .border_1()
                            .border_color(with_alpha(
                                theme.typography.colors.muted,
                                SWATCH_BORDER_ALPHA,
                            )),
                    )
                    .child(name)
                    .into_any_element(),
                None,
            ),
            TagPickerItem::Effect(effect) => {
                let label = t(&format!("common:markdown.effects.{effect}"));
                let Some(kind) = TextEffectKind::from_name(effect) else {
                    return (div().child(label).into_any_element(), Some(effect.into()));
                };
                let paint = EffectPaint {
                    kind,
                    effect_color: theme.colors.primary,
                    base_text_color: theme.typography.colors.primary,
                    reduced_motion: mutualzz_ui::reduced_motion(),
                    hovered_since: self
                        .effect_hover
                        .filter(|(hovered, _since)| *hovered == index)
                        .map(|(_hovered, since)| since),
                };
                if paint.needs_frames() {
                    window.request_animation_frame();
                }
                let total = label.chars().count();
                (
                    paint.paint_piece(div, &label, 0, total),
                    Some(effect.into()),
                )
            }
            TagPickerItem::Animation(animation) => {
                let label = t(&format!("common:markdown.animations.{animation}"));
                let Some(kind) = TextAnimationKind::from_name(animation) else {
                    return (
                        div().child(label).into_any_element(),
                        Some(animation.into()),
                    );
                };
                let paint = AnimationPaint {
                    kind,
                    reduced_motion: mutualzz_ui::reduced_motion(),
                    hovered_since: self
                        .effect_hover
                        .filter(|(hovered, _since)| *hovered == index)
                        .map(|(_hovered, since)| since),
                };
                if paint.needs_frames() {
                    window.request_animation_frame();
                }
                (
                    animated_label(paint, &label, TypographyLevel::BodySm.style().font_size),
                    Some(animation.into()),
                )
            }
        }
    }

    fn render_row(
        &self,
        index: usize,
        item: TagPickerItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (label, description) = self.item_label(index, item, window, cx);
        let theme = cx.theme();
        let elevation = if index == self.selected {
            ROW_SELECTED_ELEVATION
        } else {
            ROW_ELEVATION
        };
        let styles = resolve_paper_styles(
            theme,
            &PaperProps {
                elevation,
                ..PaperProps::default()
            },
        );
        let hover = dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION);
        let secondary = theme.typography.colors.secondary;
        let element = div()
            .id(SharedString::from(format!("tag-suggestion-{}", item.id())))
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
            .on_hover(cx.listener(move |picker, hovered: &bool, _window, cx| {
                if *hovered {
                    picker.effect_hover = Some((index, Instant::now()));
                } else if picker
                    .effect_hover
                    .is_some_and(|(hovered_index, _since)| hovered_index == index)
                {
                    picker.effect_hover = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |picker, _event, window, cx| {
                    cx.stop_propagation();
                    picker.pick(item, window, cx);
                }),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            )
            .children(description.map(|description| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(secondary)
                    .child(description)
            }));
        mutualzz_ui::surface(
            div().rounded(px(PICKER_RADIUS)),
            SurfaceLayers {
                shadow: None,
                background: styles.background,
                gradient: styles.gradient,
                ..SurfaceLayers::default()
            },
        )
        .child(element)
        .into_any_element()
    }
}

impl Render for TagPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(query) = self.query.clone() else {
            return div().into_any_element();
        };
        if self.items.is_empty() {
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
        let header = match query.stage {
            TagSuggestionStage::Name => t("common:markdown.tagSuggestions.tags"),
            TagSuggestionStage::Value { tag_name: "color" } => {
                t("common:markdown.tagSuggestions.colors")
            }
            TagSuggestionStage::Value { tag_name: "anim" } => {
                t("common:markdown.tagSuggestions.animations")
            }
            TagSuggestionStage::Value { .. } => t("common:markdown.tagSuggestions.effects"),
        };
        let items = self.items.clone();
        let rows: Vec<AnyElement> = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| self.render_row(index, item, window, cx))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn query(stage: TagSuggestionStage, search: &str) -> TagSuggestionQuery {
        TagSuggestionQuery {
            range: 0..0,
            stage,
            query: search.into(),
        }
    }

    #[test]
    fn items_follow_the_query_stage() {
        assert_eq!(
            tag_picker_items(&query(TagSuggestionStage::Name, "")),
            vec![
                TagPickerItem::Name("color"),
                TagPickerItem::Name("effect"),
                TagPickerItem::Name("anim")
            ]
        );
        assert_eq!(
            tag_picker_items(&query(TagSuggestionStage::Value { tag_name: "anim" }, "j")),
            vec![TagPickerItem::Animation("jelly")]
        );
        assert_eq!(
            tag_picker_items(&query(
                TagSuggestionStage::Value { tag_name: "color" },
                "bl"
            )),
            vec![TagPickerItem::Color {
                name: "blue",
                hex: "#3498db"
            }]
        );
        assert_eq!(
            tag_picker_items(&query(
                TagSuggestionStage::Value { tag_name: "effect" },
                "s"
            )),
            vec![
                TagPickerItem::Effect("shadow"),
                TagPickerItem::Effect("shimmer")
            ]
        );
    }
}
