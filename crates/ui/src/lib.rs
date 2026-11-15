mod notifications;
mod text_input;
mod theme;

use gpui::App;

pub use notifications::{NotificationClicked, NotificationStack};
pub use text_input::TextInput;
pub use theme::{
    ActiveTheme, DEFAULT_THEME_ID, Theme, ThemeColors, ThemeKind, built_in_themes, find_theme,
    set_theme,
};

pub fn init(cx: &mut App) {
    theme::set_theme(None, cx);
    text_input::bind_keys(cx);
}
