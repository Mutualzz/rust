mod text_input;

use gpui::App;

pub use text_input::TextInput;

pub fn init(cx: &mut App) {
    text_input::bind_keys(cx);
}
