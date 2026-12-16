pub mod expressions;
mod motion;
pub mod settings_card;
mod settings_content;
pub mod settings_identity_card;
pub mod settings_modal_frame;
mod settings_nav_item;
mod settings_sidebar;
mod settings_stack;
pub mod settings_tabs;
mod settings_unsaved_bar;
pub mod state;
pub mod sticky_top;
pub mod types;
pub mod virtual_rows;

use std::rc::Rc;

use gpui::{App, Window};

pub type SettingsAction = Rc<dyn Fn(&mut Window, &mut App)>;
