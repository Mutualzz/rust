use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Entity, ObjectFit, Pixels, SharedString, Subscription, anchored,
    deferred, div, img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::typing_emojis::{PickableEmoji, can_pick_typing_emoji};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    EXPRESSION_TYPE_EMOJI, Expression, TYPING_EMOJI_ANIMATIONS, TypingEmoji, TypingEmojis,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, PaperProps, PaperVariant,
    Tooltip, paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, Variant, theme_spacing,
};

use crate::components::expression::emoji_picker::{
    EmojiPicker, EmojiPickerEvent, PICKER_HEIGHT, PICKER_WIDTH, PickerTab,
};
use crate::components::message::message_reaction_emoji::twemoji_url;
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::typing_trio::{TypingTrioProps, typing_trio};
use crate::utils::emojis::{unified_for, unified_to_emoji};

const SLOT_COUNT: usize = 3;
const SLOT_SIZE: f32 = 40.0;
const SLOT_IMAGE_SIZE: f32 = 22.0;
const SLOT_ICON_SIZE: f32 = 20.0;
const PREVIEW_EMOJI_SIZE: f32 = 18.0;
const PREVIEW_DOT_SIZE: f32 = 6.0;
const PREVIEW_MIN_HEIGHT: f32 = 30.0;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_PRIORITY: usize = 3;

struct OpenTypingEmojiPicker {
    index: usize,
    picker: Entity<EmojiPicker>,
    _subscription: Subscription,
}

#[derive(Default)]
pub struct TypingEmojiPickerState {
    open: Option<OpenTypingEmojiPicker>,
    slot_bounds: [Rc<Cell<Option<Bounds<Pixels>>>>; SLOT_COUNT],
}

impl TypingEmojiPickerState {
    pub fn close(&mut self) {
        self.open = None;
    }
}

fn picked_slots(current: Option<&TypingEmojis>, index: usize, slot: TypingEmoji) -> TypingEmojis {
    let mut next = current
        .cloned()
        .unwrap_or_else(|| [slot.clone(), slot.clone(), slot.clone()]);
    next[index] = slot;
    next
}

fn expression_slot(expression: &Expression) -> TypingEmoji {
    TypingEmoji::Expression {
        id: expression.id.clone(),
        name: expression.name.clone(),
        animated: expression.animated,
        asset_hash: expression.asset_hash.clone(),
        space_id: expression.space_id.clone(),
    }
}

fn popover_position(trigger: Bounds<Pixels>, viewport: gpui::Size<Pixels>) -> gpui::Point<Pixels> {
    let viewport_width = f32::from(viewport.width);
    let viewport_height = f32::from(viewport.height);
    let left = f32::from(trigger.left()) - PICKER_WIDTH - POPOVER_OFFSET;
    let top = f32::from(trigger.top()) + (f32::from(trigger.size.height) - PICKER_HEIGHT) / 2.0;
    point(
        px(left.clamp(0.0, (viewport_width - PICKER_WIDTH).max(0.0))),
        px(top.clamp(0.0, (viewport_height - PICKER_HEIGHT).max(0.0))),
    )
}

fn slot_content(
    slot: Option<&TypingEmoji>,
    state: &Entity<ProfileEditorState>,
    cx: &App,
) -> AnyElement {
    match slot {
        Some(TypingEmoji::Unicode { value }) => img(twemoji_url(value))
            .size(px(SLOT_IMAGE_SIZE))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        Some(TypingEmoji::Expression {
            id,
            animated,
            asset_hash,
            ..
        }) => img(state
            .read(cx)
            .rest()
            .typing_emoji_url(id, *animated, asset_hash))
        .size(px(SLOT_IMAGE_SIZE))
        .object_fit(ObjectFit::Contain)
        .into_any_element(),
        None => Icon::new(IconName::Smiley)
            .weight(Weight::Fill)
            .size(px(SLOT_ICON_SIZE))
            .into_any_element(),
    }
}

fn slot_button(
    state: &Entity<ProfileEditorState>,
    index: usize,
    value: Option<&TypingEmojis>,
    context_space_id: Option<String>,
    cx: &App,
) -> AnyElement {
    let number = (index + 1).to_string();
    let label = t_args(
        "settings:profile.inspector.appearance.typingEmojisSlot",
        &[("number", &number)],
    );
    let bounds_cell = state.read(cx).typing_emoji_picker.slot_bounds[index].clone();
    let content = slot_content(value.map(|trio| &trio[index]), state, cx);
    let click_state = state.clone();
    let click_value = value.cloned();
    div()
        .flex_none()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            bounds_cell.set(children_bounds.first().copied());
        })
        .child(
            Tooltip::new(
                SharedString::from(format!("typing-emoji-slot-tooltip-{index}")),
                crate::components::tooltip::props(label.clone()),
            )
            .child(
                IconButton::with_content(
                    SharedString::from(format!("typing-emoji-slot-{index}")),
                    content,
                    IconButtonProps {
                        variant: Variant::Outlined,
                        color: Color::Neutral.into(),
                        ..IconButtonProps::default()
                    },
                )
                .aria_label(label)
                .fixed_size(px(SLOT_SIZE))
                .on_click(move |_event, window, cx| {
                    let already_open = click_state
                        .read(cx)
                        .typing_emoji_picker
                        .open
                        .as_ref()
                        .is_some_and(|open| open.index == index);
                    if already_open {
                        click_state.update(cx, |state, cx| {
                            state.typing_emoji_picker.close();
                            cx.notify();
                        });
                        return;
                    }
                    let (rest, client_state) = {
                        let editor = click_state.read(cx);
                        (editor.rest().clone(), editor.client_state.clone())
                    };
                    let Some(client_state) = client_state else {
                        return;
                    };
                    let filter_space_id = context_space_id.clone();
                    let picker = cx.new(|cx| {
                        EmojiPicker::new(PickerTab::Emoji, window, cx)
                            .emoji_only()
                            .with_custom_emojis(rest, client_state, None, cx)
                            .with_custom_emoji_filter(Rc::new(move |expression, state| {
                                let me_id = state
                                    .current_user
                                    .as_ref()
                                    .map(|user| user.id.as_str())
                                    .unwrap_or_default();
                                can_pick_typing_emoji(
                                    state,
                                    me_id,
                                    PickableEmoji {
                                        is_emoji: expression.expression_type
                                            == EXPRESSION_TYPE_EMOJI,
                                        space_id: expression.space_id.as_deref(),
                                        author_id: expression.author_id.as_deref(),
                                    },
                                    filter_space_id.as_deref(),
                                )
                            }))
                    });
                    let event_state = click_state.clone();
                    let event_value = click_value.clone();
                    let subscription =
                        cx.subscribe(&picker, move |_picker, event: &EmojiPickerEvent, cx| {
                            let slot = match event {
                                EmojiPickerEvent::Selected { emoji, tone } => {
                                    Some(TypingEmoji::Unicode {
                                        value: unified_to_emoji(unified_for(emoji, *tone)),
                                    })
                                }
                                EmojiPickerEvent::SelectedCustom(expression) => {
                                    Some(expression_slot(expression))
                                }
                                _ => None,
                            };
                            let Some(slot) = slot else {
                                return;
                            };
                            let next = picked_slots(event_value.as_ref(), index, slot);
                            event_state.update(cx, |state, cx| {
                                state.typing_emoji_picker.close();
                                state.update_draft(cx, |draft| draft.typing_emojis = Some(next));
                            });
                        });
                    click_state.update(cx, |state, cx| {
                        state.typing_emoji_picker.open = Some(OpenTypingEmojiPicker {
                            index,
                            picker,
                            _subscription: subscription,
                        });
                        cx.notify();
                    });
                }),
            ),
        )
        .into_any_element()
}

pub fn profile_typing_emojis_panel(
    state: &Entity<ProfileEditorState>,
    value: Option<TypingEmojis>,
    animation: Option<String>,
    cx: &App,
) -> AnyElement {
    let context_space_id = state.read(cx).selected_space_id.clone();
    let selected_animation = animation.unwrap_or_else(|| "bounce".to_owned());
    let success = cx.theme().colors.success;
    let preview = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(success)
        .py(theme_spacing(1.5))
        .px(theme_spacing(2.5))
        .gap(theme_spacing(if value.is_some() { 1.0 } else { 1.25 }))
        .min_h(px(PREVIEW_MIN_HEIGHT))
        .children(typing_trio(
            TypingTrioProps {
                id: "typing-emoji-preview".into(),
                emojis: value.as_ref(),
                animation: &selected_animation,
                emoji_size: PREVIEW_EMOJI_SIZE,
                dot_size: PREVIEW_DOT_SIZE,
                dot_color: gpui::white(),
            },
            state.read(cx).rest(),
        ));
    let reset_state = state.clone();
    let reset = value.is_some().then(|| {
        Button::new(
            "typing-emojis-reset",
            t("settings:profile.inspector.appearance.typingEmojisReset"),
            ButtonProps {
                variant: Variant::Plain,
                size: SizeValue::Size(Size::Sm),
                color: Color::Neutral.into(),
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, _window, cx| {
            reset_state.update(cx, |state, cx| {
                state.update_draft(cx, |draft| {
                    draft.typing_emojis = None;
                    draft.typing_emoji_animation = None;
                });
            });
        })
    });
    let slots: Vec<AnyElement> = (0..SLOT_COUNT)
        .map(|index| slot_button(state, index, value.as_ref(), context_space_id.clone(), cx))
        .collect();
    let animations = value.is_some().then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.5))
            .children(TYPING_EMOJI_ANIMATIONS.iter().map(|option| {
                let selected = selected_animation == *option;
                let option_state = state.clone();
                let option_value = (*option).to_owned();
                Button::new(
                    SharedString::from(format!("typing-animation-{option}")),
                    t(&format!(
                        "settings:profile.inspector.appearance.typingAnimations.{option}"
                    )),
                    ButtonProps {
                        variant: if selected {
                            Variant::Solid
                        } else {
                            Variant::Outlined
                        },
                        size: SizeValue::Size(Size::Sm),
                        color: if selected {
                            Color::Primary.into()
                        } else {
                            Color::Neutral.into()
                        },
                        selected,
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    let option_value = option_value.clone();
                    option_state.update(cx, |state, cx| {
                        state.update_draft(cx, |draft| {
                            draft.typing_emoji_animation = Some(option_value);
                        });
                    });
                })
            }))
    });
    let popover = {
        let picker_state = &state.read(cx).typing_emoji_picker;
        picker_state.open.as_ref().and_then(|open| {
            let trigger = picker_state.slot_bounds[open.index].get()?;
            let viewport = state.read(cx).viewport()?;
            let position = popover_position(trigger, viewport);
            let dismiss_state = state.clone();
            Some(
                deferred(
                    anchored().position(position).child(
                        paper(
                            PaperProps {
                                variant: PaperVariant::Elevation,
                                elevation: 0,
                                color: ColorValue::Theme(Color::Primary),
                                surface_role: Some(SurfaceRole::Overlay(
                                    OverlaySurfaceRole::Popover,
                                )),
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .rounded(px(POPOVER_RADIUS))
                        .occlude()
                        .child(mutualzz_ui::occluder())
                        .on_mouse_down_out(move |_event, _window, cx| {
                            dismiss_state.update(cx, |state, cx| {
                                state.typing_emoji_picker.close();
                                cx.notify();
                            });
                        })
                        .child(open.picker.clone()),
                    ),
                )
                .with_priority(POPOVER_PRIORITY),
            )
        })
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(preview)
                .children(reset),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.75))
                .children(slots),
        )
        .children(animations)
        .children(popover)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_pick_fills_every_slot_and_later_picks_replace_one() {
        let smile = TypingEmoji::Unicode {
            value: "😀".to_owned(),
        };
        let heart = TypingEmoji::Unicode {
            value: "❤️".to_owned(),
        };
        let first = picked_slots(None, 1, smile.clone());
        assert_eq!(first, [smile.clone(), smile.clone(), smile.clone()]);
        let second = picked_slots(Some(&first), 2, heart.clone());
        assert_eq!(second, [smile.clone(), smile, heart]);
    }
}
