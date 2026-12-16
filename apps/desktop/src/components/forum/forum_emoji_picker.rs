use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Subscription, Window, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::forums::ForumReactionValue;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_ui::{IconButton, IconButtonProps, Popover, PopoverPlacement, PopoverProps, Tooltip};
use mutualzz_ui_core::{Color, Variant};

use crate::components::expression::emoji_picker::{
    CustomEmojiFilter, EmojiPicker, EmojiPickerEvent, PickerTab,
};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::utils::emojis::{unified_for, unified_to_emoji};

const TRIGGER_EMOJI_SIZE: f32 = 20.0;

pub type ForumEmojiChange = Rc<dyn Fn(ForumReactionValue, &mut Window, &mut App)>;

pub struct ForumEmojiPickerProps {
    pub id: SharedString,
    pub value: Option<ForumReactionValue>,
    pub label: String,
    pub custom_emoji_filter: CustomEmojiFilter,
    pub client_state: Entity<ClientState>,
    pub rest: RestClient,
    pub on_change: ForumEmojiChange,
}

#[derive(Default)]
struct ForumEmojiPickerState {
    picker: Option<(Entity<EmojiPicker>, Subscription)>,
}

fn open_picker(
    state: &Entity<ForumEmojiPickerState>,
    props: &ForumEmojiPickerProps,
    window: &mut Window,
    cx: &mut App,
) {
    let rest = props.rest.clone();
    let client_state = props.client_state.clone();
    let filter = props.custom_emoji_filter.clone();
    let picker = cx.new(|cx| {
        EmojiPicker::new(PickerTab::Emoji, window, cx)
            .emoji_only()
            .with_custom_emojis(rest, client_state, None, cx)
            .with_custom_emoji_filter(filter)
    });
    let on_change = props.on_change.clone();
    let close_state = state.downgrade();
    let subscription = window.subscribe(
        &picker,
        cx,
        move |_picker, event: &EmojiPickerEvent, window, cx| {
            let selected = match event {
                EmojiPickerEvent::Selected { emoji, tone } => Some(ForumReactionValue {
                    emoji_id: None,
                    emoji_name: Some(unified_to_emoji(unified_for(emoji, *tone))),
                }),
                EmojiPickerEvent::SelectedCustom(expression) => Some(ForumReactionValue {
                    emoji_id: Some(expression.id.clone()),
                    emoji_name: None,
                }),
                EmojiPickerEvent::Dismissed => None,
                _ => return,
            };
            let _ = close_state.update(cx, |state, cx| {
                state.picker = None;
                cx.notify();
            });
            if let Some(value) = selected {
                on_change(value, window, cx);
            }
        },
    );
    state.update(cx, |state, cx| {
        state.picker = Some((picker, subscription));
        cx.notify();
    });
}

pub fn forum_emoji_picker(
    props: ForumEmojiPickerProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("{}-state", props.id)),
        cx,
        |_window, _cx| ForumEmojiPickerState::default(),
    );
    let has_value = props
        .value
        .as_ref()
        .is_some_and(|value| value.emoji_id.is_some() || value.emoji_name.is_some());
    let emoji = props.value.as_ref().and_then(|value| {
        forum_tag_emoji(
            value.emoji_id.as_deref(),
            value.emoji_name.as_deref(),
            TRIGGER_EMOJI_SIZE,
            props.client_state.read(cx),
            &props.rest,
        )
    });
    let button_props = IconButtonProps {
        variant: Variant::Plain,
        color: if has_value {
            Color::Primary.into()
        } else {
            icon_button::default_props(cx).color
        },
        ..icon_button::default_props(cx)
    };
    let trigger_id = SharedString::from(format!("{}-trigger", props.id));
    let trigger = match emoji.filter(|_emoji| has_value) {
        Some(emoji) => IconButton::with_content(trigger_id, emoji, button_props),
        None => IconButton::new(
            trigger_id,
            Icon::new(IconName::Smiley).weight(Weight::Fill),
            button_props,
        ),
    }
    .aria_label(props.label.clone());
    let picker = state
        .read(cx)
        .picker
        .as_ref()
        .map(|(picker, _subscription)| picker.clone());
    let toggle_state = state.clone();
    let id = props.id.clone();
    let label = props.label.clone();
    let props = Rc::new(props);
    Popover::new(
        SharedString::from(format!("{id}-popover")),
        PopoverProps {
            placement: Some(PopoverPlacement::Left),
            ..PopoverProps::default()
        },
    )
    .trigger(
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            crate::components::tooltip::props(label),
        )
        .child(trigger),
    )
    .open(picker.is_some())
    .on_open_change(move |open, window, cx| {
        if open {
            open_picker(&toggle_state, &props, window, cx);
        } else {
            toggle_state.update(cx, |state, cx| {
                state.picker = None;
                cx.notify();
            });
        }
    })
    .children(picker)
    .into_any_element()
}
