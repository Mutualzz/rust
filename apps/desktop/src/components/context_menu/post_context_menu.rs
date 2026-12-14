use gpui_phosphor::{IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui_core::Color;

use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu, group_entries};
use crate::components::post::post_actions::PostActions;

pub fn post_context_menu(actions: PostActions) -> Vec<ContextMenuEntry> {
    let mut copy_submenu = ContextSubmenu::new(t("chat:actions.copy"));
    if actions.can_copy_content() {
        let copy_actions = actions.clone();
        copy_submenu.items.push(
            ContextItem::new(t("chat:actions.copyText"), move |_window, cx| {
                copy_actions.copy_content(cx);
            })
            .end_icon(IconName::Copy, Weight::Fill),
        );
    }
    let link_actions = actions.clone();
    copy_submenu.items.push(
        ContextItem::new(t("chat:contextMenu.copyLink"), move |_window, cx| {
            link_actions.copy_link(cx);
        })
        .end_icon(IconName::Link, Weight::Fill),
    );
    let copy_group = vec![ContextMenuEntry::Submenu(copy_submenu)];

    let mut nsfw_group = Vec::new();
    if actions.can_toggle_nsfw {
        let nsfw_actions = actions.clone();
        nsfw_group.push(ContextMenuEntry::Item(
            ContextItem::new(
                if actions.is_nsfw {
                    t("chat:feed.actions.unmarkNsfw")
                } else {
                    t("chat:feed.actions.markNsfw")
                },
                move |_window, cx| nsfw_actions.toggle_nsfw(cx),
            )
            .end_icon(IconName::WarningCircle, Weight::Fill),
        ));
    }

    let mut danger_group = Vec::new();
    if actions.can_report {
        let report_actions = actions.clone();
        danger_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:feed.actions.reportPost"), move |window, cx| {
                report_actions.report(window, cx);
            })
            .color(Color::Danger)
            .end_icon(IconName::Flag, Weight::Fill),
        ));
    }
    if actions.can_delete {
        danger_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:feed.actions.deletePost"), move |window, cx| {
                actions.confirm_delete(window, cx);
            })
            .color(Color::Danger)
            .end_icon(IconName::Trash, Weight::Fill),
        ));
    }

    group_entries(vec![copy_group, nsfw_group, danger_group])
}
