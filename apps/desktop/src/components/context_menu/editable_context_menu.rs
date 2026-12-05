use gpui::{App, BorrowAppContext, Entity, Window};
use gpui_phosphor::{IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::EditableContextMenuRequest;

use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenu, ContextMenuEntry, group_entries};
use crate::components::paper;
use crate::main_process::spellcheck;
use crate::stores::app_store::AppStore;

const ELEVATION: i8 = 1;
const ELEVATION_EMBOSSED: i8 = 5;

pub fn editable_entries(request: &EditableContextMenuRequest, cx: &App) -> Vec<ContextMenuEntry> {
    let spellcheck_enabled = cx.global::<AppStore>().spellcheck_enabled;
    let mut spelling_group = Vec::new();
    if let Some((range, word)) = request.misspelled.clone() {
        for suggestion in spellcheck::suggest(&word) {
            let input = request.input.clone();
            let range = range.clone();
            spelling_group.push(ContextMenuEntry::Item(ContextItem::new(
                suggestion.clone(),
                move |window, cx| {
                    let _ = input.update(cx, |input, cx| {
                        input.replace_range(range.clone(), &suggestion, window, cx)
                    });
                },
            )));
        }
        spelling_group.push(ContextMenuEntry::Item(ContextItem::new(
            t("common:editable.addToDictionary"),
            move |_window, cx| {
                spellcheck::add_to_dictionary(&word);
                mutualzz_ui::invalidate_spellcheck(cx);
            },
        )));
    }
    let mut clipboard_group = Vec::new();
    if request.can_cut {
        let input = request.input.clone();
        clipboard_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("common:editable.cut"), move |window, cx| {
                let _ = input.update(cx, |input, cx| input.cut_selection(window, cx));
            })
            .end_icon(IconName::Scissors, Weight::Fill),
        ));
    }
    if request.can_copy {
        let input = request.input.clone();
        clipboard_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("common:editable.copy"), move |_window, cx| {
                let _ = input.update(cx, |input, cx| input.copy_selection(cx));
            })
            .end_icon(IconName::Copy, Weight::Fill),
        ));
    }
    if request.can_paste {
        let input = request.input.clone();
        clipboard_group.push(ContextMenuEntry::Item(
            ContextItem::new(t("common:editable.paste"), move |window, cx| {
                let _ = input.update(cx, |input, cx| input.paste_clipboard(window, cx));
            })
            .end_icon(IconName::Clipboard, Weight::Fill),
        ));
    }
    let settings_group = vec![ContextMenuEntry::Item(
        ContextItem::new(t("common:editable.spellcheck"), |_window, cx| {
            cx.update_global::<AppStore, _>(|store, _cx| store.toggle_spellcheck_enabled());
            let enabled = cx.global::<AppStore>().spellcheck_enabled;
            mutualzz_ui::set_spellcheck_enabled(cx, enabled);
        })
        .end_checkbox(spellcheck_enabled),
    )];
    group_entries(vec![spelling_group, clipboard_group, settings_group])
}

pub fn install(menu: Entity<ContextMenu>, cx: &mut App) {
    mutualzz_ui::set_editable_context_menu_handler(cx, move |request, window: &mut Window, cx| {
        let entries = editable_entries(&request, cx);
        let elevation = paper::embossed(ELEVATION_EMBOSSED, ELEVATION);
        menu.update(cx, |menu, cx| {
            menu.show(request.position, elevation, entries, window, cx)
        });
    });
}
