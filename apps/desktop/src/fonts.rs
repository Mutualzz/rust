use std::borrow::Cow;
use std::sync::LazyLock;

use gpui::{App, SharedString};

#[cfg(any(windows, target_os = "macos"))]
pub const FONT_FAMILY: &str = "Rubik";
#[cfg(not(any(windows, target_os = "macos")))]
pub const FONT_FAMILY: &str = "Mutualzz Rubik";

#[cfg(any(windows, target_os = "macos"))]
const RUBIK: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Rubik-Variable.ttf"),
    include_bytes!("../assets/fonts/Rubik-Italic-Variable.ttf"),
];
#[cfg(not(any(windows, target_os = "macos")))]
const RUBIK: &[&[u8]] = &[
    include_bytes!("../assets/fonts/rubik-static/Rubik-300.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-300Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-400.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-400Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-500.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-500Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-600.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-600Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-700.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-700Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-800.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-800Italic.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-900.ttf"),
    include_bytes!("../assets/fonts/rubik-static/Rubik-900Italic.ttf"),
];

static MONOSPACE_FONT: LazyLock<SharedString> = LazyLock::new(system_monospace_font);

pub fn monospace_font() -> SharedString {
    MONOSPACE_FONT.clone()
}

#[cfg(windows)]
fn system_monospace_font() -> SharedString {
    SharedString::new_static("Consolas")
}

#[cfg(target_os = "macos")]
fn system_monospace_font() -> SharedString {
    SharedString::new_static("Menlo")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_monospace_font() -> SharedString {
    std::process::Command::new("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|family| family.trim().to_owned())
        .filter(|family| !family.is_empty())
        .map_or_else(
            || SharedString::new_static("DejaVu Sans Mono"),
            SharedString::from,
        )
}

pub(crate) fn load(cx: &mut App) {
    let fonts = RUBIK.iter().copied().map(Cow::Borrowed).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("failed to load the Rubik font: {error:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_fonts_share_the_app_family() {
        for font in RUBIK {
            assert_eq!(
                mutualzz_client::fonts::font_family_name(font).as_deref(),
                Some(FONT_FAMILY)
            );
        }
    }
}
