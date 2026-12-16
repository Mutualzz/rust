use gpui::{AnyElement, Context, Window};

use super::SpaceSettingsModal;
use crate::components::settings::expressions::expressions_settings_page::{
    ExpressionsSettingsPageProps, expressions_settings_page,
};

impl SpaceSettingsModal {
    pub(super) fn expressions_page(
        &mut self,
        expression_type: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        expressions_settings_page(
            ExpressionsSettingsPageProps {
                expression_type,
                space_id: Some(self.space_id.clone()),
                editor: &self.expressions_state,
                client_state: &self.client_state,
                rest: &self.rest,
            },
            window,
            cx,
        )
    }
}
