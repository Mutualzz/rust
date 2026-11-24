use gpui::{App, ClipboardItem, KeyBinding, Window, actions};

actions!(text_selection, [CopySelectedText]);

#[cfg(target_os = "macos")]
const COPY: &str = "cmd-c";
#[cfg(not(target_os = "macos"))]
const COPY: &str = "ctrl-c";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(COPY, CopySelectedText, None)]);
}

pub fn copy_selected_text(_action: &CopySelectedText, window: &mut Window, cx: &mut App) {
    if let Some(text) = window.selected_text() {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}
