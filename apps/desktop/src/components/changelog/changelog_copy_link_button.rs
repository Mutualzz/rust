use gpui::SharedString;
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::app_url::build_changelog_url;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use crate::components::copy_link::copy_link;

pub fn changelog_copy_link_button(changelog_id: &str) -> Button {
    let url = build_changelog_url(changelog_id);
    Button::new(
        SharedString::from(format!("changelog-copy-link-{changelog_id}")),
        t("chat:contextMenu.copyLink"),
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: Variant::Soft,
            color: Color::Neutral.into(),
            ..crate::components::button::default_props()
        },
    )
    .start_decorator(Icon::new(IconName::Link))
    .on_click(move |_event, _window, cx| copy_link(&url, cx))
}
