pub mod support_header;

use mutualzz_ui_core::Color;

pub fn support_status_color(status: &str) -> Color {
    match status {
        "open" => Color::Warning,
        "awaiting_reply" => Color::Info,
        "resolved" => Color::Success,
        _ => Color::Neutral,
    }
}
