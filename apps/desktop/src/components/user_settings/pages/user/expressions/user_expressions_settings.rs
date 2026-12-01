use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_protocol::Expression;

use crate::components::expression::expression_editor::{
    ExpressionEditorProps, PendingExpression, expression_editor,
};
use crate::components::settings::state::SettingsState;
use crate::components::user_settings::pages::user::expressions::expression_tab::{
    ExpressionScope, ExpressionTabProps, expression_tab,
};

#[derive(Default)]
pub struct ExpressionsPageState {
    pub hovered: Option<String>,
    pub editor: Option<PendingExpression>,
}

pub struct ExpressionsProps<'a> {
    pub rest: &'a RestClient,
    pub expressions: &'a [Expression],
    pub author_id: Option<String>,
    pub expression_type: u8,
    pub settings: &'a Entity<SettingsState>,
}

pub fn user_expressions_settings(
    props: ExpressionsProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ExpressionsProps {
        rest,
        expressions,
        author_id,
        expression_type,
        settings,
    } = props;
    let state = window.use_keyed_state("expressions-page-state", cx, |_window, _cx| {
        ExpressionsPageState::default()
    });
    let editor = state.read(cx).editor.clone();
    let content = expression_tab(
        ExpressionTabProps {
            state: &state,
            expression_type,
            expressions,
            scope: ExpressionScope::User { author_id },
            rest,
            settings,
        },
        window,
        cx,
    );
    let editor_modal = editor.map(|pending| {
        let close_state = state.clone();
        expression_editor(
            ExpressionEditorProps {
                pending,
                rest: rest.clone(),
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.editor = None;
                        cx.notify();
                    });
                }),
            },
            window,
            cx,
        )
    });
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(content)
        .children(editor_modal)
        .into_any_element()
}
