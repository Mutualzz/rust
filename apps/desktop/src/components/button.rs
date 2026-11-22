use mutualzz_ui::{ButtonColor, ButtonProps};
use mutualzz_ui_core::ThemeVarColor;

pub fn default_props() -> ButtonProps {
    ButtonProps {
        color: ButtonColor::Theme(ThemeVarColor::Text),
        ..ButtonProps::default()
    }
}
