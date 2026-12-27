use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::forums::tag_picker_entries;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{ForumTag, ReactionEmoji};
use mutualzz_ui::{ActiveTheme, StyledTypography, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::message::message_reaction_emoji::message_reaction_emoji;
use crate::stores::expression_store::{self, ExpressionLookup};

const PILL_HEIGHT: f32 = 24.0;
const PILL_PADDING_INLINE: f32 = 2.0;
const PILL_GAP: f32 = 1.0;
const PILL_RADIUS: f32 = 999.0;
const TAG_EMOJI_SIZE: f32 = 14.0;
const MODERATED_ICON_SIZE: f32 = 12.0;
const SELECTED_BACKGROUND_ALPHA: u8 = 18;
const SELECTED_HOVER_ALPHA: u8 = 28;
const IDLE_BORDER_ALPHA: u8 = 24;
const IDLE_BACKGROUND_ALPHA: u8 = 80;
const IDLE_HOVER_ALPHA: u8 = 12;
const DISABLED_OPACITY: f32 = 0.5;
const PILL_TRANSITION: Duration = Duration::from_millis(120);
const TAG_ROW_GAP: f32 = 1.0;

pub type TagToggleHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn forum_tag_emoji(
    emoji_id: Option<&str>,
    emoji_name: Option<&str>,
    size: f32,
    state: &ClientState,
    rest: &RestClient,
) -> Option<AnyElement> {
    match (state.forum_emoji(emoji_id, emoji_name), emoji_id) {
        (Some(emoji), _) => Some(message_reaction_emoji(&emoji, size, rest)),
        (None, Some(expression_id)) => Some(
            FetchedForumEmoji {
                expression_id: expression_id.to_owned(),
                size,
                rest: rest.clone(),
            }
            .into_any_element(),
        ),
        (None, None) => None,
    }
}

#[derive(IntoElement)]
struct FetchedForumEmoji {
    expression_id: String,
    size: f32,
    rest: RestClient,
}

impl RenderOnce for FetchedForumEmoji {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        match expression_store::lookup(&self.expression_id, &self.rest, cx) {
            ExpressionLookup::Found(expression) => message_reaction_emoji(
                &ReactionEmoji::Expression { expression },
                self.size,
                &self.rest,
            ),
            ExpressionLookup::Pending | ExpressionLookup::Missing => div().into_any_element(),
        }
    }
}

pub struct TagPillOptions {
    pub selected: bool,
    pub disabled: bool,
    pub on_toggle: Option<TagToggleHandler>,
}

pub fn forum_tag_pill(
    id: SharedString,
    tag: &ForumTag,
    options: TagPillOptions,
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let colors = cx.theme().colors;
    let surface = colors.surface.solid();
    let interactive = options.on_toggle.is_some();
    let selected = options.selected;
    let disabled = options.disabled;
    let hover_background = if selected {
        with_alpha(colors.primary, SELECTED_HOVER_ALPHA)
    } else {
        with_alpha(colors.neutral, IDLE_HOVER_ALPHA)
    };
    div()
        .id(id)
        .when(interactive, |pill| {
            pill.role(gpui::accesskit::Role::Button)
                .aria_toggled(if selected {
                    gpui::accesskit::Toggled::True
                } else {
                    gpui::accesskit::Toggled::False
                })
        })
        .transition_properties(
            &[
                gpui::TransitionProperty::Background,
                gpui::TransitionProperty::BorderColor,
            ],
            PILL_TRANSITION,
            gpui::css_ease,
        )
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(PILL_GAP))
        .h(px(PILL_HEIGHT))
        .px(theme_spacing(PILL_PADDING_INLINE))
        .rounded(px(PILL_RADIUS))
        .border_1()
        .border_color(if selected {
            colors.primary
        } else {
            with_alpha(colors.neutral, IDLE_BORDER_ALPHA)
        })
        .bg(if selected {
            with_alpha(colors.primary, SELECTED_BACKGROUND_ALPHA)
        } else {
            with_alpha(surface, IDLE_BACKGROUND_ALPHA)
        })
        .text_color(cx.theme().typography.colors.primary)
        .when(disabled, |pill| {
            pill.opacity(DISABLED_OPACITY)
                .cursor(gpui::CursorStyle::OperationNotAllowed)
        })
        .when(interactive && !disabled, |pill| {
            pill.cursor_pointer()
                .hover(move |style| style.bg(hover_background))
        })
        .children(forum_tag_emoji(
            tag.emoji_id.as_deref(),
            tag.emoji_name.as_deref(),
            TAG_EMOJI_SIZE,
            state,
            rest,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .child(tag.name.clone()),
        )
        .when(tag.moderated && interactive, |pill| {
            pill.child(
                div()
                    .id("forum-tag-moderated")
                    .aria_label(t("chat:forum.moderatedTag"))
                    .child(icon_slot(
                        MODERATED_ICON_SIZE,
                        Icon::new(IconName::ShieldCheck).weight(Weight::Fill),
                    )),
            )
        })
        .when_some(
            options.on_toggle.filter(|_| !disabled),
            |pill, on_toggle| {
                pill.on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_toggle(window, cx);
                })
            },
        )
        .into_any_element()
}

pub fn forum_applied_tags(
    id_prefix: &str,
    tags: &[ForumTag],
    applied_tag_ids: &[String],
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let applied: Vec<&ForumTag> = tags
        .iter()
        .filter(|tag| applied_tag_ids.contains(&tag.id))
        .collect();
    if applied.is_empty() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(TAG_ROW_GAP))
            .min_w_0()
            .children(applied.into_iter().map(|tag| {
                forum_tag_pill(
                    SharedString::from(format!("{id_prefix}-tag-{}", tag.id)),
                    tag,
                    TagPillOptions {
                        selected: false,
                        disabled: false,
                        on_toggle: None,
                    },
                    state,
                    rest,
                    cx,
                )
            }))
            .into_any_element(),
    )
}

pub type TagPickerChange = Rc<dyn Fn(Vec<String>, &mut Window, &mut App)>;

pub struct TagPickerProps<'props> {
    pub id_prefix: &'props str,
    pub tags: &'props [ForumTag],
    pub value: &'props [String],
    pub can_use_moderated: bool,
    pub initial_value: &'props [String],
    pub max: usize,
    pub on_change: TagPickerChange,
}

pub fn forum_tag_picker(
    props: TagPickerProps,
    state: &ClientState,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let entries = tag_picker_entries(
        props.tags,
        props.value,
        props.can_use_moderated,
        props.initial_value,
        props.max,
    );
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(TAG_ROW_GAP))
        .children(entries.into_iter().map(|entry| {
            let on_change = props.on_change.clone();
            let value = props.value.to_vec();
            let tag_id = entry.tag.id.clone();
            forum_tag_pill(
                SharedString::from(format!("{}-tag-{}", props.id_prefix, entry.tag.id)),
                &entry.tag,
                TagPillOptions {
                    selected: entry.selected,
                    disabled: entry.disabled,
                    on_toggle: Some(Rc::new(move |window, cx| {
                        on_change(
                            mutualzz_client::forums::toggle_tag(&value, &tag_id),
                            window,
                            cx,
                        )
                    })),
                },
                state,
                rest,
                cx,
            )
        }))
        .into_any_element()
}
