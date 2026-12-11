use gpui::{ClipboardItem, WeakEntity};
use gpui_phosphor::{IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui_core::Color;

use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu, group_entries};
use crate::components::post::post_comments::PostComments;

pub struct CommentMenuTarget {
    pub comment_id: String,
    pub plain_text: String,
    pub can_delete: bool,
    pub can_report: bool,
}

pub fn comment_context_menu(
    target: CommentMenuTarget,
    comments: WeakEntity<PostComments>,
) -> Vec<ContextMenuEntry> {
    let reply_comments = comments.clone();
    let reply_id = target.comment_id.clone();
    let action_group = vec![ContextMenuEntry::Item(
        ContextItem::new(t("chat:feed.comments.reply"), move |window, cx| {
            let _ = reply_comments.update(cx, |comments, cx| {
                comments.reply(&reply_id, window, cx);
            });
        })
        .end_icon(IconName::ArrowBendUpLeft, Weight::Fill),
    )];

    let mut copy_group = Vec::new();
    if !target.plain_text.is_empty() {
        let plain_text = target.plain_text.clone();
        let mut copy_submenu = ContextSubmenu::new(t("chat:actions.copy"));
        copy_submenu.items = vec![
            ContextItem::new(t("chat:actions.copyText"), move |_window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(plain_text.clone()));
            })
            .end_icon(IconName::Copy, Weight::Fill),
        ];
        copy_group.push(ContextMenuEntry::Submenu(copy_submenu));
    }

    let mut danger_group = Vec::new();
    if target.can_report {
        let report_comments = comments.clone();
        let report_id = target.comment_id.clone();
        danger_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:feed.actions.reportComment"), move |_window, cx| {
                let _ = report_comments.update(cx, |comments, cx| comments.report(&report_id, cx));
            })
            .color(Color::Danger)
            .end_icon(IconName::Flag, Weight::Fill),
        ));
    }
    if target.can_delete {
        let delete_id = target.comment_id;
        danger_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:feed.actions.deleteComment"), move |window, cx| {
                let _ = comments.update(cx, |comments, cx| {
                    comments.delete_comment(&delete_id, window, cx);
                });
            })
            .color(Color::Danger)
            .end_icon(IconName::Trash, Weight::Fill),
        ));
    }

    group_entries(vec![action_group, copy_group, danger_group])
}
