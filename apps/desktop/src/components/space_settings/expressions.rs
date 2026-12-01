use gpui::{AnyElement, Context, Window};
use mutualzz_client::permissions::{PERMISSION_MANAGE_EXPRESSIONS, has_permission};
use mutualzz_protocol::Expression;

use super::SpaceSettingsModal;
use crate::components::user_settings::pages::user::expressions::expression_tab::{
    ExpressionScope, ExpressionTabProps, expression_tab,
};

impl SpaceSettingsModal {
    pub(super) fn expressions_page(
        &mut self,
        expression_type: u8,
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
        expression_tab(
            ExpressionTabProps {
                state: &self.expressions_state,
                expression_type,
                expressions: &expressions,
                scope: ExpressionScope::Space {
                    space_id: self.space_id.clone(),
                    current_user_id,
                    can_manage,
                },
                rest: &self.rest,
                settings: &self.settings,
            },
            window,
            cx,
        )
    }
}
