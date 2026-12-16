use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use mutualzz_client::{ClientState, RestClient};

use crate::components::settings::expressions::expressions_settings_page::{
    ExpressionsPageState, ExpressionsSettingsPageProps, expressions_settings_page,
    render_page_editor,
};

pub fn user_expressions_settings(
    expression_type: u8,
    client_state: &Entity<ClientState>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let editor = window.use_keyed_state("user-expressions-editor", cx, |_window, _cx| {
        ExpressionsPageState::default()
    });
    let page = expressions_settings_page(
        ExpressionsSettingsPageProps {
            expression_type,
            space_id: None,
            editor: &editor,
            client_state,
            rest,
        },
        window,
        cx,
    );
    let editor_modal = render_page_editor(&editor, client_state, rest, window, cx);
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(page)
        .children(editor_modal)
        .into_any_element()
}
