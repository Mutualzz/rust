mod look_step;
pub(crate) mod privacy_step;
mod profile_step;
mod spaces_step;
mod verify_step;

use gpui::{SharedString, Task};

pub type StepSave = Task<Result<(), SharedString>>;
