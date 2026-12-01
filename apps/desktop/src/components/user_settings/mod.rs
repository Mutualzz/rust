pub mod active_sessions_settings;
pub mod pages;
pub mod settings_field;
pub mod user_settings_categories;
mod user_settings_footer;
mod user_settings_identity;
pub mod user_settings_modal;
pub mod user_settings_page;

use std::rc::Rc;

use gpui::App;

pub enum SettingsToast {
    Success(String),
    Error(String),
}

pub type ToastHandler = Rc<dyn Fn(SettingsToast, &mut App)>;
