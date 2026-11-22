use std::borrow::Cow;

use gpui::App;

pub const FONT_FAMILY: &str = "Rubik";

const RUBIK_VARIABLE: &[u8] = include_bytes!("../assets/fonts/Rubik-Variable.ttf");
const RUBIK_ITALIC_VARIABLE: &[u8] = include_bytes!("../assets/fonts/Rubik-Italic-Variable.ttf");

pub(crate) fn load(cx: &mut App) {
    if let Err(error) = cx.text_system().add_fonts(vec![
        Cow::Borrowed(RUBIK_VARIABLE),
        Cow::Borrowed(RUBIK_ITALIC_VARIABLE),
    ]) {
        eprintln!("failed to load the Rubik font: {error:#}");
    }
}
