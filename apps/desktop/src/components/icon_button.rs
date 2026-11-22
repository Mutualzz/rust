use gpui::App;
use mutualzz_ui::{ActiveTheme, ButtonColor, IconButtonProps};
use mutualzz_ui_core::Variant;

pub fn default_props(cx: &App) -> IconButtonProps {
    IconButtonProps {
        color: ButtonColor::Custom(cx.theme().typography.colors.primary),
        variant: Variant::Plain,
        ..IconButtonProps::default()
    }
}
