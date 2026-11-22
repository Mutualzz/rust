use gpui::{AnyElement, Context, Window, div, prelude::*};
use mutualzz_client::permissions::{PERMISSION_MANAGE_EXPRESSIONS, has_permission};
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_STICKER, Expression};

use super::SpaceSettingsModal;
use crate::components::user_settings::pages::user::expressions::expression_tab::{
    ExpressionScope, ExpressionTabProps, expression_tab,
};
use crate::components::user_settings::pages::user::expressions::user_expressions_settings::{
    ExpressionsTab, expression_tabs,
};

impl SpaceSettingsModal {
    pub(super) fn expressions_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (expressions, current_user_id, can_manage): (Vec<Expression>, Option<String>, bool) = {
            let state = self.client_state.read(cx);
            (
                state
                    .spaces
                    .iter()
                    .find(|space| space.id == self.space_id)
                    .and_then(|space| space.expressions.clone())
                    .unwrap_or_default(),
                state.current_user.as_ref().map(|user| user.id.clone()),
                has_permission(
                    state.own_space_permissions(&self.space_id),
                    PERMISSION_MANAGE_EXPRESSIONS,
                ),
            )
        };
        let tab = self.expressions_state.read(cx).tab;
        let tabs = expression_tabs(&self.expressions_state, cx);
        let content = expression_tab(
            ExpressionTabProps {
                state: &self.expressions_state,
                expression_type: match tab {
                    ExpressionsTab::Emojis => EXPRESSION_TYPE_EMOJI,
                    ExpressionsTab::Stickers => EXPRESSION_TYPE_STICKER,
                },
                expressions: &expressions,
                scope: ExpressionScope::Space {
                    space_id: self.space_id.clone(),
                    current_user_id,
                    can_manage,
                },
                rest: &self.rest,
            },
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .child(tabs)
            .child(content)
            .into_any_element()
    }
}
