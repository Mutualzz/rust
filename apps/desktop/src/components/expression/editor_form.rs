use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Subscription, Window, canvas, div, fill, point,
    prelude::*, px, size,
};
use mutualzz_client::expressions::sanitize_expression_name_input;
use mutualzz_client::{AvatarFile, rest_error};
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

const CHECKER_SQUARE: f32 = 8.0;

#[derive(Clone)]
pub struct PendingFile {
    pub id: String,
    pub bytes: Arc<Vec<u8>>,
    pub filename: String,
    pub content_type: String,
}

impl PendingFile {
    pub fn upload(&self) -> AvatarFile {
        AvatarFile {
            bytes: self.bytes.as_ref().clone(),
            filename: self.filename.clone(),
            content_type: self.content_type.clone(),
        }
    }
}

#[derive(Clone, Default)]
pub struct FieldErrors {
    pub fields: HashMap<String, String>,
    pub general: Option<String>,
}

impl FieldErrors {
    pub fn single(field: &str, message: String) -> Self {
        Self {
            fields: HashMap::from([(field.to_owned(), message)]),
            general: None,
        }
    }

    pub fn from_rest(error: &anyhow::Error) -> Self {
        let fields: HashMap<String, String> = rest_error(error)
            .map(|rest_error| {
                rest_error
                    .errors
                    .iter()
                    .map(|field| (field.path.clone(), field.message.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let general = fields
            .is_empty()
            .then(|| mutualzz_client::rest_message(error));
        Self { fields, general }
    }

    pub fn field(&self, field: &str) -> Option<String> {
        self.fields.get(field).cloned()
    }
}

pub fn name_input<State: 'static>(
    initial: &str,
    expression_type: u8,
    window: &mut Window,
    cx: &mut Context<State>,
) -> (Entity<InputState>, Subscription) {
    let initial = sanitize_expression_name_input(initial, expression_type);
    let input = cx.new(|cx| {
        let mut input = InputState::new(cx);
        input.set_content(initial, window, cx);
        input
    });
    let subscription = cx.subscribe_in(
        &input,
        window,
        move |_state, input, _event: &InputStateEvent, window, cx| {
            let text = input.read(cx).text().to_owned();
            let sanitized = sanitize_expression_name_input(&text, expression_type);
            if sanitized != text {
                input.update(cx, |input, cx| input.set_content(sanitized, window, cx));
            }
            cx.notify();
        },
    );
    (input, subscription)
}

pub fn danger_text(message: impl Into<String>, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().colors.danger)
        .child(message.into())
        .into_any_element()
}

pub fn checker_background(cx: &App) -> AnyElement {
    let background = cx.theme().colors.background.solid();
    let surface = cx.theme().colors.surface.solid();
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            window.paint_quad(fill(bounds, background));
            let columns = (f32::from(bounds.size.width) / CHECKER_SQUARE).ceil() as i32;
            let rows = (f32::from(bounds.size.height) / CHECKER_SQUARE).ceil() as i32;
            for row in 0..rows {
                for column in 0..columns {
                    if (row + column) % 2 != 0 {
                        continue;
                    }
                    window.paint_quad(fill(
                        Bounds::new(
                            point(
                                bounds.left() + px(column as f32 * CHECKER_SQUARE),
                                bounds.top() + px(row as f32 * CHECKER_SQUARE),
                            ),
                            size(px(CHECKER_SQUARE), px(CHECKER_SQUARE)),
                        ),
                        surface,
                    ));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}
