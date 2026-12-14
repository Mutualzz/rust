use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{SharedString, div, prelude::*};
use mutualzz_ui_core::theme_spacing;

use crate::components::message::message_quick_reactions::{
    MENU_BUTTON_SIZE, quick_reaction_button,
};
use crate::utils::quick_reactions::QuickReactionItem;
use gpui::{ClipboardItem, WeakEntity};
use gpui_phosphor::{IconName, Weight};
use mutualzz_ui_core::Color;

use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu, group_entries};
use crate::components::views::text_channel_view::MessagePane;
use mutualzz_client::datetime_local::iso_string;
use mutualzz_client::reminders::{REMINDER_PRESETS, format_preset_time, resolve_reminder_preset};

const MESSAGE_MENU_ELEVATION: i8 = 1;
const MESSAGE_MENU_ELEVATION_EMBOSSED: i8 = 5;

pub fn message_menu_elevation() -> i8 {
    crate::components::paper::embossed(MESSAGE_MENU_ELEVATION_EMBOSSED, MESSAGE_MENU_ELEVATION)
}

pub struct MessageMenuTarget {
    pub id: String,
    pub content: String,
    pub is_own: bool,
    pub quick_reactions: Vec<QuickReactionItem>,
    pub can_delete: bool,
    pub can_pin: bool,
    pub pinned: bool,
    pub is_pinned_notice: bool,
    pub link: Option<String>,
    pub thread_action: Option<mutualzz_client::threads::MessageThreadAction>,
}

fn delete_entry(message_id: String, pane: WeakEntity<MessagePane>) -> ContextMenuEntry {
    ContextMenuEntry::Item(
        ContextItem::new(t("chat:actions.deleteMessage"), move |window, cx| {
            let _ = pane.update(cx, |pane, cx| {
                pane.confirm_delete_message(message_id.clone(), window, cx)
            });
        })
        .color(Color::Danger)
        .end_icon(IconName::Trash, Weight::Fill),
    )
}

pub struct MessageInboxState {
    pub client_state: gpui::Entity<mutualzz_client::ClientState>,
    pub is_bookmarked: bool,
    pub has_reminder: bool,
}

pub fn message_context_menu(
    target: MessageMenuTarget,
    inbox: Option<MessageInboxState>,
    pane: WeakEntity<MessagePane>,
) -> Vec<ContextMenuEntry> {
    if target.is_pinned_notice {
        let mut entries = Vec::new();
        if target.can_delete {
            entries.push(delete_entry(target.id, pane));
        }
        return entries;
    }

    let mut reaction_group = Vec::new();
    if !target.quick_reactions.is_empty() {
        let quick_pane = pane.clone();
        let quick_message_id = target.id.clone();
        let quick_items = target.quick_reactions.clone();
        reaction_group.push(ContextMenuEntry::Element(Rc::new(move |menu, cx| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(theme_spacing(0.5))
                .px(theme_spacing(1.0))
                .py(theme_spacing(0.75))
                .children(quick_items.iter().map(|item| {
                    let pane = quick_pane.clone();
                    let message_id = quick_message_id.clone();
                    let click_item = item.clone();
                    let menu = menu.clone();
                    quick_reaction_button(
                        SharedString::from(format!("menu-quick-react-{}", item.key)),
                        item,
                        MENU_BUTTON_SIZE,
                        move |window, cx| {
                            let _ = pane.update(cx, |pane, cx| {
                                pane.quick_react(message_id.clone(), &click_item, cx);
                            });
                            menu.update(cx, |menu, cx| menu.hide(window, cx));
                        },
                        cx,
                    )
                }))
                .into_any_element()
        })));
    }

    let mut action_group = Vec::new();
    let reply_pane = pane.clone();
    let reply_id = target.id.clone();
    action_group.push(ContextMenuEntry::Item(
        ContextItem::new(t("chat:actions.reply"), move |_window, cx| {
            let _ = reply_pane.update(cx, |pane, cx| pane.begin_reply(reply_id.clone(), cx));
        })
        .end_icon(IconName::ArrowBendUpLeft, Weight::Fill),
    ));

    if target.is_own {
        let edit_pane = pane.clone();
        let edit_id = target.id.clone();
        let edit_content = target.content.clone();
        action_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:actions.editMessage"), move |window, cx| {
                let _ = edit_pane.update(cx, |pane, cx| {
                    pane.begin_edit(edit_id.clone(), edit_content.clone(), window, cx);
                });
            })
            .end_icon(IconName::PencilSimple, Weight::Fill),
        ));
    }

    if target.can_pin {
        let pin_pane = pane.clone();
        let pin_id = target.id.clone();
        let next_pinned = !target.pinned;
        action_group.push(ContextMenuEntry::Item(
            ContextItem::new(
                if target.pinned {
                    t("chat:actions.unpinMessage")
                } else {
                    t("chat:actions.pinMessage")
                },
                move |_window, cx| {
                    let _ = pin_pane.update(cx, |pane, cx| {
                        pane.toggle_pinned(pin_id.clone(), next_pinned, cx).detach()
                    });
                },
            )
            .end_icon(
                if target.pinned {
                    IconName::PushPinSlash
                } else {
                    IconName::PushPin
                },
                Weight::Fill,
            ),
        ));
    }

    if let Some(inbox) = inbox {
        let bookmark_state = inbox.client_state.clone();
        let bookmark_id = target.id.clone();
        action_group.push(ContextMenuEntry::Item(
            ContextItem::new(
                if inbox.is_bookmarked {
                    t("chat:actions.removeBookmark")
                } else {
                    t("chat:actions.bookmark")
                },
                move |_window, cx| {
                    crate::stores::inbox_store::toggle_bookmark(&bookmark_state, &bookmark_id, cx)
                        .detach();
                },
            )
            .end_icon(
                IconName::BookmarkSimple,
                if inbox.is_bookmarked {
                    Weight::Fill
                } else {
                    Weight::Regular
                },
            ),
        ));
        let now = chrono::Local::now();
        let mut reminder_items: Vec<ContextItem> = REMINDER_PRESETS
            .iter()
            .map(|preset| {
                let preset = *preset;
                let remind_state = inbox.client_state.clone();
                let remind_id = target.id.clone();
                ContextItem::new(mutualzz_i18n::t(preset.label_key()), move |_window, cx| {
                    let remind_at = resolve_reminder_preset(preset, chrono::Local::now());
                    crate::stores::inbox_store::schedule_reminder(
                        &remind_state,
                        &remind_id,
                        iso_string(remind_at.with_timezone(&chrono::Utc)),
                        cx,
                    )
                    .detach();
                })
                .end_text(format_preset_time(
                    resolve_reminder_preset(preset, now),
                    now,
                ))
            })
            .collect();
        let custom_pane = pane.clone();
        let custom_id = target.id.clone();
        reminder_items.push(
            ContextItem::new(t("chat:reminders.custom"), move |_window, cx| {
                let _ = custom_pane.update(cx, |pane, cx| {
                    pane.custom_reminder = Some(custom_id.clone());
                    cx.notify();
                });
            })
            .end_icon(IconName::Alarm, Weight::Fill),
        );
        if inbox.has_reminder {
            let complete_state = inbox.client_state.clone();
            let complete_id = target.id.clone();
            reminder_items.push(
                ContextItem::new(t("chat:actions.removeReminder"), move |_window, cx| {
                    crate::stores::inbox_store::complete_reminder(
                        &complete_state,
                        &complete_id,
                        cx,
                    );
                })
                .color(Color::Danger),
            );
        }
        let mut reminder_submenu = ContextSubmenu::new(t("chat:actions.remindMe"));
        reminder_submenu.items = reminder_items;
        action_group.push(ContextMenuEntry::Submenu(reminder_submenu));
    }
    if let Some(thread_action) = target.thread_action.clone() {
        let label = match thread_action {
            mutualzz_client::threads::MessageThreadAction::Open(_) => t("chat:threads.open"),
            mutualzz_client::threads::MessageThreadAction::Create { .. } => {
                t("chat:threads.create")
            }
        };
        let thread_pane = pane.clone();
        let thread_message_id = target.id.clone();
        action_group.push(ContextMenuEntry::Item(
            ContextItem::new(label, move |window, cx| {
                let _ = thread_pane.update(cx, |pane, cx| {
                    pane.run_thread_action(&thread_message_id, &thread_action, window, cx)
                });
            })
            .end_icon(IconName::ChatsCircle, Weight::Fill),
        ));
    }

    let mut copy_items = Vec::new();
    if !target.content.is_empty() {
        let content = target.content.clone();
        copy_items.push(
            ContextItem::new(t("chat:actions.copyText"), move |_window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(content.clone()));
            })
            .end_icon(IconName::Copy, Weight::Fill),
        );
    }
    if let Some(link) = target.link.clone() {
        copy_items.push(
            ContextItem::new(t("chat:actions.copyMessageLink"), move |_window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            })
            .end_icon(IconName::Link, Weight::Fill),
        );
    }
    let mut copy_group = Vec::new();
    if !copy_items.is_empty() {
        let mut copy_submenu = ContextSubmenu::new(t("chat:actions.copy"));
        copy_submenu.items = copy_items;
        copy_group.push(ContextMenuEntry::Submenu(copy_submenu));
    }

    let mut danger_group = Vec::new();
    if !target.is_own {
        let report_pane = pane.clone();
        let report_id = target.id.clone();
        danger_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("chat:actions.reportMessage"), move |_window, cx| {
                let _ = report_pane.update(cx, |pane, cx| {
                    pane.open_message_report(report_id.clone(), cx)
                });
            })
            .color(Color::Danger)
            .end_icon(IconName::Flag, Weight::Fill),
        ));
    }
    if target.can_delete {
        danger_group.push(delete_entry(target.id, pane));
    }

    group_entries(vec![reaction_group, action_group, copy_group, danger_group])
}
