use mutualzz_i18n::t;
use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;

use anyhow::Result;
use gpui::{
    App, Context, Div, ElementId, Entity, FontWeight, Hsla, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::rest_error;
use mutualzz_ui::{
    Button, ButtonProps, InputState, InputStateEvent, InputType, ModalCloseHandler, PaperProps,
    StyledTypography, Surface,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const WIDE_MODAL_FRACTION: f32 = 0.3;

pub type FormDone = Rc<dyn Fn(&mut App)>;
pub type FormSubmit = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy)]
pub enum FormErrorMode {
    MergeFields,
    ReplaceFields,
    Message,
}

pub struct ModalFormState {
    pub inputs: Vec<Entity<InputState>>,
    pub field_errors: HashMap<String, String>,
    pub error: Option<String>,
    pub pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl ModalFormState {
    pub fn new(input_types: &[InputType], cx: &mut Context<Self>) -> Self {
        let inputs: Vec<Entity<InputState>> = input_types
            .iter()
            .map(|input_type| cx.new(|cx| InputState::new(cx).with_type(*input_type)))
            .collect();
        let subscriptions = inputs
            .iter()
            .map(|input| {
                cx.subscribe(input, |_form, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        Self {
            inputs,
            field_errors: HashMap::new(),
            error: None,
            pending: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn value(&self, index: usize, cx: &App) -> String {
        self.inputs[index].read(cx).text().to_owned()
    }

    pub fn field_error(&self, path: &str) -> Option<SharedString> {
        self.field_errors.get(path).cloned().map(SharedString::from)
    }

    pub fn submit<Request>(
        &mut self,
        request: Request,
        error_mode: FormErrorMode,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) where
        Request: Future<Output = Result<()>> + Send + 'static,
    {
        self.pending = true;
        cx.notify();
        let task = Tokio::spawn_result(cx, request);
        cx.spawn(async move |form, cx| {
            let result = task.await;
            let _ = form.update(cx, |form, cx| {
                form.pending = false;
                match result {
                    Ok(()) => {
                        form.error = None;
                        on_done(cx);
                    }
                    Err(error) => form.apply_error(&error, error_mode),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_error(&mut self, error: &anyhow::Error, error_mode: FormErrorMode) {
        let field_errors = rest_error(error)
            .map(|rest_error| rest_error.errors.clone())
            .unwrap_or_default();
        match error_mode {
            FormErrorMode::Message => self.error = Some(error.to_string()),
            FormErrorMode::MergeFields => {
                for field_error in field_errors {
                    self.field_errors
                        .insert(field_error.path, field_error.message);
                }
            }
            FormErrorMode::ReplaceFields => {
                if let Some(last) = field_errors.into_iter().last() {
                    self.field_errors = HashMap::from([(last.path, last.message)]);
                }
            }
        }
    }
}

pub fn modal_card(wide: bool, window: &Window, cx: &App) -> Surface {
    let width = wide.then(|| f32::from(window.viewport_size().width) * WIDE_MODAL_FRACTION);
    paper(
        PaperProps {
            elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .justify_between()
    .gap(theme_spacing(2.5))
    .p(theme_spacing(5.0))
    .rounded(px(MODAL_RADIUS))
    .when_some(width, |card, width| card.w(px(width)))
}

pub fn modal_title(title: impl Into<SharedString>, color: Option<Hsla>) -> Div {
    div()
        .typography(TypographyLevel::H5)
        .font_weight(FontWeight::BOLD)
        .when_some(color, |title, color| title.text_color(color))
        .child(title.into())
}

pub struct ModalActionsProps {
    pub id: &'static str,
    pub confirm_label: SharedString,
    pub confirm_color: Color,
    pub pending: bool,
    pub confirm_disabled: bool,
}

pub fn modal_actions(
    props: ModalActionsProps,
    on_cancel: ModalCloseHandler,
    on_confirm: FormSubmit,
) -> Div {
    let button = |color: Color, disabled: bool| ButtonProps {
        color: color.into(),
        size: SizeValue::Size(Size::Lg),
        expand: true,
        disabled,
        ..ButtonProps::default()
    };
    div()
        .flex()
        .flex_row()
        .gap(theme_spacing(1.25))
        .child(
            Button::new(
                ElementId::Name(format!("{}-cancel", props.id).into()),
                t("common:cancel"),
                button(Color::Neutral, props.pending),
            )
            .on_click(move |_event, window, cx| on_cancel(window, cx)),
        )
        .child(
            Button::new(
                ElementId::Name(format!("{}-confirm", props.id).into()),
                props.confirm_label,
                button(props.confirm_color, props.confirm_disabled),
            )
            .on_click(move |_event, window, cx| on_confirm(window, cx)),
        )
}
