use chrono::{DateTime, Local};
use gpui::{AnyElement, App, prelude::*};

use crate::components::views::text_channel_view::message_list::{
    date_separator_label, message_date_separator,
};

pub fn bridge_date_separator(at: DateTime<Local>, cx: &App) -> AnyElement {
    let label = date_separator_label(&at.to_rfc3339(), Local::now().date_naive());
    message_date_separator(label.unwrap_or_default(), cx).into_any_element()
}
