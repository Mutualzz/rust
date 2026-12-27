use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, Focusable, SharedString, Subscription, Window, div,
    prelude::*,
};
use mutualzz_ui::{
    Input, InputAtoms, InputProps, InputState, InputStateEvent, Textarea, TextareaProps,
};

type ChangeHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

struct ControlledInputState {
    input: Entity<InputState>,
    emoji_autocomplete: Option<Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>>,
    hover_toolbar: Option<Entity<crate::components::markdown::hover_toolbar::HoverToolbar>>,
    on_change: Option<ChangeHandler>,
    synced_value: Option<SharedString>,
    focus_request: Option<u64>,
    _subscription: Subscription,
}

pub enum ControlledInputKind {
    Single(InputProps),
    Multi(TextareaProps),
}

#[derive(IntoElement)]
pub struct ControlledInput {
    id: ElementId,
    kind: ControlledInputKind,
    value: Option<SharedString>,
    placeholder: Option<SharedString>,
    atoms: Option<Rc<dyn InputAtoms>>,
    start_decorator: Option<AnyElement>,
    end_decorator: Option<AnyElement>,
    on_change: Option<ChangeHandler>,
    emoji_rest: Option<mutualzz_client::RestClient>,
    max_length: Option<usize>,
    focus_request: Option<u64>,
}

impl ControlledInput {
    pub fn new(id: impl Into<ElementId>, kind: ControlledInputKind) -> Self {
        Self {
            id: id.into(),
            kind,
            value: None,
            placeholder: None,
            atoms: None,
            start_decorator: None,
            end_decorator: None,
            on_change: None,
            emoji_rest: None,
            max_length: None,
            focus_request: None,
        }
    }

    pub fn focus_request(mut self, request: u64) -> Self {
        self.focus_request = Some(request);
        self
    }

    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    pub fn emoji_autocomplete(mut self, rest: mutualzz_client::RestClient) -> Self {
        self.emoji_rest = Some(rest);
        self
    }

    pub fn start_decorator(mut self, element: impl IntoElement) -> Self {
        self.start_decorator = Some(element.into_any_element());
        self
    }

    pub fn end_decorator(mut self, element: impl IntoElement) -> Self {
        self.end_decorator = Some(element.into_any_element());
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn atoms(mut self, atoms: Rc<dyn InputAtoms>) -> Self {
        self.atoms = Some(atoms);
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ControlledInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let atoms = self.atoms.clone();
        let emoji_rest = self.emoji_rest.clone();
        let max_length = self.max_length;
        let state = window.use_keyed_state(self.id.clone(), cx, move |window, cx| {
            let input = cx.new(|cx| {
                let input = InputState::new(cx);
                let input = match max_length {
                    Some(max_length) => input.with_max_length(max_length),
                    None => input,
                };
                match atoms {
                    Some(atoms) => input.with_atoms(atoms),
                    None => input,
                }
            });
            let subscription = cx.subscribe_in(
                &input,
                window,
                |state: &mut ControlledInputState, input, event: &InputStateEvent, window, cx| {
                    if *event != InputStateEvent::Edited {
                        return;
                    }
                    let text: SharedString = input.read(cx).text().to_owned().into();
                    if let Some(on_change) = state.on_change.clone() {
                        on_change(text, window, cx);
                    }
                },
            );
            let emoji_autocomplete = emoji_rest.and_then(|rest| {
                let client_state = crate::stores::client_state_store::get(cx)?;
                let autocomplete_input = input.clone();
                Some(cx.new(|cx| {
                    crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                        autocomplete_input,
                        client_state,
                        rest,
                        None,
                        false,
                        cx,
                    )
                }))
            });
            let hover_toolbar = emoji_autocomplete.as_ref().map(|_autocomplete| {
                let toolbar_input = input.clone();
                cx.new(|cx| {
                    crate::components::markdown::hover_toolbar::HoverToolbar::new(toolbar_input, cx)
                })
            });
            ControlledInputState {
                input,
                emoji_autocomplete,
                hover_toolbar,
                on_change: None,
                synced_value: None,
                focus_request: None,
                _subscription: subscription,
            }
        });
        let input = state.read(cx).input.clone();
        let emoji_autocomplete = state.read(cx).emoji_autocomplete.clone();
        let hover_toolbar = state.read(cx).hover_toolbar.clone();
        let on_change = self.on_change.clone();
        state.update(cx, |state, _cx| state.on_change = on_change);
        let placeholder = self.placeholder.clone();
        input.update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        if let Some(value) = self.value {
            let value_changed = state.read(cx).synced_value.as_ref() != Some(&value);
            let focused = input.read(cx).is_focused(window);
            let differs = input.read(cx).text() != value.as_ref();
            if differs && (value_changed || !focused) {
                input.update(cx, |input, cx| input.set_content(value.clone(), window, cx));
            }
            if value_changed {
                state.update(cx, |state, _cx| state.synced_value = Some(value));
            }
        }
        if let Some(request) = self.focus_request {
            let previous = state.read(cx).focus_request;
            if previous.is_some_and(|previous| previous != request) {
                window.focus(&input.focus_handle(cx), cx);
                input.update(cx, |input, cx| input.move_to_end(window, cx));
            }
            state.update(cx, |state, _cx| state.focus_request = Some(request));
        }
        let field = match self.kind {
            ControlledInputKind::Single(props) => {
                let mut field = Input::new(self.id, &input, props);
                if let Some(start) = self.start_decorator {
                    field = field.start_decorator(start);
                }
                if let Some(end) = self.end_decorator {
                    field = field.end_decorator(end);
                }
                field.into_any_element()
            }
            ControlledInputKind::Multi(props) => {
                Textarea::new(self.id, &input, props).into_any_element()
            }
        };
        match emoji_autocomplete {
            Some(autocomplete) => div()
                .flex()
                .flex_col()
                .w_full()
                .child(field)
                .child(autocomplete)
                .children(hover_toolbar)
                .into_any_element(),
            None => field,
        }
    }
}
