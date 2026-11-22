use gpui::App;
use mutualzz_ui_core::{Theme, ThemeKind};

use crate::theme_provider::GlobalTheme;

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
    fn theme_type(&self) -> Option<ThemeKind>;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        &self.global::<GlobalTheme>().theme
    }

    fn theme_type(&self) -> Option<ThemeKind> {
        self.global::<GlobalTheme>().kind
    }
}
