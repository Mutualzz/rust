use gpui::{App, ClipboardItem};
use mutualzz_i18n::t;

pub fn copy_link(url: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(url.to_owned()));
    crate::components::toast::show_success(t("space:invites.copiedToClipboard"), cx);
}
