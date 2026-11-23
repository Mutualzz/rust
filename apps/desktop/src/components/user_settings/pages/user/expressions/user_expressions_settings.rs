use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_STICKER, Expression};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::theme_spacing;

use crate::components::expression::expression_editor::{
    ExpressionEditorProps, PendingExpression, expression_editor,
};
use crate::components::user_settings::pages::user::expressions::expression_tab::{
    ExpressionScope, ExpressionTabProps, expression_tab,
};

const TAB_RADIUS: f32 = 6.0;
const TAB_PADDING_Y: f32 = 5.0;
const TAB_PADDING_X: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpressionsTab {
    #[default]
    Emojis,
    Stickers,
}

#[derive(Default)]
pub struct ExpressionsPageState {
    pub tab: ExpressionsTab,
    pub hovered: Option<String>,
    pub editor: Option<PendingExpression>,
}

pub struct ExpressionsProps {
    pub rest: RestClient,
    pub expressions: Vec<Expression>,
    pub author_id: Option<String>,
}

pub fn user_expressions_settings(
    props: ExpressionsProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("expressions-page-state", cx, |_window, _cx| {
        ExpressionsPageState::default()
    });
    let current = state.read(cx).tab;
    let editor = state.read(cx).editor.clone();
    let tabs = expression_tabs(&state, cx);
    let content = expression_tab(
        ExpressionTabProps {
            state: &state,
            expression_type: match current {
                ExpressionsTab::Emojis => EXPRESSION_TYPE_EMOJI,
                ExpressionsTab::Stickers => EXPRESSION_TYPE_STICKER,
            },
            expressions: &props.expressions,
            scope: ExpressionScope::User {
                author_id: props.author_id,
            },
            rest: &props.rest,
        },
        window,
        cx,
    );
    let editor_modal = editor.map(|pending| {
        let close_state = state.clone();
        expression_editor(
            ExpressionEditorProps {
                pending,
                rest: props.rest.clone(),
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
        .size_full()
        .child(tabs)
        .child(content)
        .children(editor_modal)
        .into_any_element()
}

pub fn expression_tabs(state: &Entity<ExpressionsPageState>, cx: &App) -> AnyElement {
    let current = state.read(cx).tab;
    let accent = cx.theme().typography.colors.accent;
    let muted = cx.theme().typography.colors.muted;
    let tabs: Vec<AnyElement> = [
        (ExpressionsTab::Emojis, t("settings:expressions.emojis")),
        (ExpressionsTab::Stickers, t("settings:expressions.stickers")),
    ]
    .into_iter()
    .map(|(tab, label)| {
        let selected = tab == current;
        let select_state = state.clone();
        div()
            .id(SharedString::from(format!("expressions-tab-{label}")))
            .cursor_pointer()
            .user_select_none()
            .py(px(TAB_PADDING_Y))
            .px(px(TAB_PADDING_X))
            .when(selected, |tab| {
                tab.border_b_1()
                    .border_color(accent)
                    .rounded(px(TAB_RADIUS))
            })
            .when(!selected, |tab| {
                tab.hover(move |style| {
                    style
                        .border_b_1()
                        .border_color(muted)
                        .rounded(px(TAB_RADIUS))
                })
            })
            .on_click(move |_event, _window, cx| {
                select_state.update(cx, |state, cx| {
                    state.tab = tab;
                    cx.notify();
                });
            })
            .child(label)
            .into_any_element()
    })
    .collect();
    div()
        .flex()
        .flex_row()
        .gap(theme_spacing(5.0))
        .mb(theme_spacing(2.0))
        .children(tabs)
        .into_any_element()
}
