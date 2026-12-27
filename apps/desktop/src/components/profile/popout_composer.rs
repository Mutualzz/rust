use mutualzz_ui::FocusOnMouseDown;
use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use mutualzz_client::markdown::{emoticon_conversion, is_line_inside_code_block};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent};
use mutualzz_ui_core::darken;

use crate::components::channel_picker::ChannelPicker;
use crate::components::emoji_autocomplete::EmojiAutocomplete;
use crate::components::expression::expression_picker_trigger::ExpressionPickerTrigger;
use crate::components::markdown::hover_toolbar::HoverToolbar;
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::stores::account_settings_store;

const RADIUS: f32 = 8.0;
const PADDING_EM: f32 = 0.25;
const SOFT_DARKEN_RATIO: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;

pub struct PopoutMessageSubmitted(pub String);

pub struct PopoutComposer {
    input: Entity<InputState>,
    hover_toolbar: Entity<HoverToolbar>,
    emoji_autocomplete: Entity<EmojiAutocomplete>,
    channel_picker: Option<Entity<ChannelPicker>>,
    expression_trigger: Entity<ExpressionPickerTrigger>,
    snapshot: String,
    disabled: bool,
    denied: bool,
    _subscription: Subscription,
}

impl EventEmitter<PopoutMessageSubmitted> for PopoutComposer {}

impl Focusable for PopoutComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl PopoutComposer {
    pub fn new(
        space_id: Option<String>,
        overlay_priority: usize,
        rest: RestClient,
        client_state: Entity<ClientState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
            rest.clone(),
            Rc::new(|_user_id: &str, _cx: &App| None),
            Rc::new(|_role_id: &str, _cx: &App| None),
        ));
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_atoms(atoms)
                .with_multiline(1, None)
                .with_enter_submits(is_line_inside_code_block)
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |composer, input, event: &InputStateEvent, window, cx| match event {
                InputStateEvent::Edited => {
                    composer.convert_emoticons(input, window, cx);
                    cx.notify();
                }
            },
        );
        let hover_toolbar = {
            let input = input.clone();
            cx.new(|cx| HoverToolbar::new(input, cx).with_min_priority(overlay_priority, cx))
        };
        let emoji_autocomplete = {
            let input = input.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                EmojiAutocomplete::new(input, client_state, rest, None, false, cx)
                    .with_min_priority(overlay_priority)
            })
        };
        let channel_picker = space_id.map(|space_id| {
            let input = input.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                ChannelPicker::new(input, client_state, space_id, cx)
                    .with_min_priority(overlay_priority)
            })
        });
        let expression_trigger = {
            let input = input.clone();
            cx.new(|cx| {
                ExpressionPickerTrigger::new("popout-expressions", input, rest, client_state, cx)
                    .emoji_only()
                    .with_min_priority(overlay_priority)
            })
        };
        Self {
            input,
            hover_toolbar,
            emoji_autocomplete,
            channel_picker,
            expression_trigger,
            snapshot: String::new(),
            disabled: false,
            denied: false,
            _subscription: subscription,
        }
    }

    pub fn may_have_overlay(&self, cx: &App) -> bool {
        self.expression_trigger.read(cx).is_open() || !self.input.read(cx).text().is_empty()
    }

    pub fn update_state(
        &mut self,
        placeholder: impl Into<SharedString>,
        denied: bool,
        sending: bool,
        cx: &mut Context<Self>,
    ) {
        let disabled = denied || sending;
        let placeholder = placeholder.into();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(Some(placeholder), cx);
            input.set_read_only(disabled, cx);
        });
        if (self.disabled, self.denied) != (disabled, denied) {
            self.disabled = disabled;
            self.denied = denied;
            cx.notify();
        }
    }

    fn convert_emoticons(
        &mut self,
        input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conversion = {
            let state = input.read(cx);
            let caret = state.selected_range();
            let conversion = (caret.is_empty()
                && account_settings_store::privacy(cx).convert_emoticons)
                .then(|| emoticon_conversion(&self.snapshot, state.text(), caret.end))
                .flatten();
            self.snapshot = state.text().to_owned();
            conversion
        };
        let Some(conversion) = conversion else {
            return;
        };
        input.update(cx, |input, cx| {
            input.replace_range(conversion.range, &conversion.replacement, window, cx);
        });
        self.snapshot = input.read(cx).text().to_owned();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "enter" || event.keystroke.modifiers.shift || self.disabled {
            return;
        }
        cx.stop_propagation();
        let text = self.input.read(cx).text().trim().to_owned();
        if !text.is_empty() {
            cx.emit(PopoutMessageSubmitted(text));
        }
    }
}

impl Render for PopoutComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let colors = cx.theme().colors;
        div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .rounded(px(RADIUS))
            .bg(darken(colors.neutral, SOFT_DARKEN_RATIO))
            .when(self.disabled, |composer| {
                composer.opacity(DISABLED_OPACITY).cursor_not_allowed()
            })
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(font_size * PADDING_EM)
                    .focus_on_mouse_down(self.input.read(cx).focus_handle(cx))
                    .child(self.input.clone()),
            )
            .when(!self.disabled, |composer| {
                composer
                    .child(self.expression_trigger.clone())
                    .child(self.hover_toolbar.clone())
                    .child(self.emoji_autocomplete.clone())
                    .children(self.channel_picker.clone())
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    const OVERLAY_PRIORITY: usize = 4;

    type Sent = Rc<RefCell<Vec<String>>>;

    fn open(cx: &mut TestAppContext) -> (Entity<PopoutComposer>, Sent, VisualTestContext) {
        cx.update(|cx| {
            mutualzz_ui::init(cx);
            mutualzz_ui::set_reduced_motion(true);
            gpui_tokio::init(cx);
            account_settings_store::init(cx);
        });
        let rest = RestClient::new(
            "http://localhost".to_owned(),
            "http://localhost".to_owned(),
            "",
        )
        .expect("rest client");
        let client_state = cx.new(|_cx| ClientState::default());
        let (composer, cx) = cx.add_window_view(|window, cx| {
            PopoutComposer::new(None, OVERLAY_PRIORITY, rest, client_state, window, cx)
        });
        let sent = Sent::default();
        let received = sent.clone();
        cx.update(|window, cx| {
            cx.subscribe(
                &composer,
                move |_composer, event: &PopoutMessageSubmitted, _cx| {
                    received.borrow_mut().push(event.0.clone());
                },
            )
            .detach();
            window.focus(&composer.focus_handle(cx), cx);
        });
        cx.run_until_parked();
        (composer, sent, cx.clone())
    }

    #[gpui::test]
    fn enter_sends_and_shift_enter_adds_a_line(cx: &mut TestAppContext) {
        let (composer, sent, mut cx) = open(cx);
        cx.simulate_input("hello");
        cx.simulate_keystrokes("shift-enter");
        assert!(sent.borrow().is_empty());
        cx.simulate_input("there");
        cx.simulate_keystrokes("enter");
        assert_eq!(sent.borrow().as_slice(), ["hello\nthere"]);
        composer.update(&mut cx, |composer, cx| {
            assert_eq!(composer.input.read(cx).text(), "hello\nthere");
        });
    }

    #[gpui::test]
    fn blocked_composers_send_nothing(cx: &mut TestAppContext) {
        let (composer, sent, mut cx) = open(cx);
        cx.simulate_input("hello");
        composer.update(&mut cx, |composer, cx| {
            composer.update_state("", true, false, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        assert!(sent.borrow().is_empty());
    }
}
