pub mod actions;
pub mod audit;
pub mod flags;
pub mod info;
pub mod notes;
pub mod reports;
pub mod sessions;
pub mod space_actions;
pub mod space_flags;
pub mod space_info;

use std::rc::Rc;

use gpui::{App, Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffUserModalRequest {
    Disable { disable: bool },
    ForceLogout,
    Warn,
    Restrict,
    Delete { hard_only: bool },
    SetPassword,
}

pub type StaffModalOpener = Rc<dyn Fn(StaffUserModalRequest, &mut Window, &mut App)>;
