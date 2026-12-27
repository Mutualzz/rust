pub mod cosmetic_creator_actions;
mod cosmetic_creator_rail;
pub mod cosmetic_row;
pub mod cosmetics_field;
mod layers_page;
mod pages;
mod preview;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, KeyBinding, Task, Window, actions,
    div, prelude::*,
};
use mutualzz_client::cosmetics::creator::CosmeticCreatorPage as CreatorPage;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, CosmeticLibrarySort, MyCosmetics, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{ApiCosmetic, CosmeticKind, CosmeticStatus};
use mutualzz_ui_core::theme_spacing;

use crate::components::theme_creator::theme_creator_side_panel::theme_creator_side_panel;
use crate::stores::{cosmetic_creator_store, query_client};

actions!(cosmetic_creator, [UndoCosmeticEdit, RedoCosmeticEdit]);

const KEY_CONTEXT: &str = "CosmeticCreator";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-z", UndoCosmeticEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-z", RedoCosmeticEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-y", RedoCosmeticEdit, Some(KEY_CONTEXT)),
    ]);
}

pub fn my_cosmetics_key() -> QueryKey {
    QueryKey::new(["cosmetics", "mine"])
}

pub fn ensure_my_cosmetics(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure(
        &my_cosmetics_key(),
        QueryOptions {
            stale_time: Duration::ZERO,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            async move { rest.my_cosmetics().await }
        },
        cx,
    );
}

pub fn my_cosmetics(cx: &App) -> Option<&MyCosmetics> {
    query_client::data::<MyCosmetics>(&my_cosmetics_key(), cx)
}

pub fn invalidate_cosmetics(cx: &mut App) {
    query_client::invalidate(&["cosmetics"], cx);
}

pub struct CosmeticCreatorPage {
    rest: RestClient,
    client_state: Entity<ClientState>,
    pub saving: bool,
    pub confirm_leave: bool,
    pub pending_discard: Option<cosmetic_creator_actions::PendingDiscard>,
    focus_handle: FocusHandle,
    closed_sections: HashSet<&'static str>,
    library_search: String,
    library_query: String,
    library_sort: CosmeticLibrarySort,
    library_page_count: usize,
    library_debounce: Task<()>,
    uploading: bool,
    replace_index: Option<usize>,
    add_menu_open: bool,
    add_menu_image_step: bool,
    layer_sortable: crate::components::sortable::SortableList,
    preview_opened_at: Instant,
}

impl Focusable for CosmeticCreatorPage {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CosmeticCreatorPage {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_my_cosmetics(&rest, cx);
        Self {
            rest,
            client_state,
            saving: false,
            confirm_leave: false,
            pending_discard: None,
            focus_handle: cx.focus_handle(),
            closed_sections: HashSet::new(),
            library_search: String::new(),
            library_query: String::new(),
            library_sort: CosmeticLibrarySort::Popular,
            library_page_count: 1,
            library_debounce: Task::ready(()),
            uploading: false,
            replace_index: None,
            add_menu_open: false,
            add_menu_image_step: false,
            layer_sortable: layers_page::layer_sortable(),
            preview_opened_at: Instant::now(),
        }
    }

    pub fn loaded_cosmetic(cx: &App) -> Option<&ApiCosmetic> {
        let cosmetic_id = cosmetic_creator_store::read(cx).values.id.as_deref()?;
        my_cosmetics(cx)?
            .cosmetics
            .iter()
            .find(|cosmetic| cosmetic.id == cosmetic_id)
    }

    pub fn loaded_removed(cx: &App) -> bool {
        Self::loaded_cosmetic(cx).is_some_and(|cosmetic| cosmetic.status == CosmeticStatus::Removed)
    }

    pub fn switch_kind(&mut self, kind: CosmeticKind, cx: &mut Context<Self>) {
        if cosmetic_creator_store::read(cx).values.kind == kind {
            return;
        }
        self.guard(cosmetic_creator_actions::PendingDiscard::Kind(kind), cx);
    }

    fn panel_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match cosmetic_creator_store::read(cx).current_page {
            CreatorPage::Yours => self.yours_page(window, cx),
            CreatorPage::New => self.new_page(window, cx),
            CreatorPage::Library => self.library_page(window, cx),
            CreatorPage::Details => self.details_page(cx),
            CreatorPage::Layers => self.layers_page(window, cx),
        }
    }
}

impl gpui::Render for CosmeticCreatorPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cosmetic_creator_store::read(cx);
        let panel_open = state.panel_open;
        let panel_title = t(&state.current_page.label_key());
        let rail = cosmetic_creator_rail::cosmetic_creator_rail(cx);
        let side_panel = panel_open.then(|| {
            let content = self.panel_page(window, cx);
            theme_creator_side_panel(
                panel_title,
                Some(content),
                |cx| cosmetic_creator_store::update(cx, |state| state.close_panel()),
                cx,
            )
        });
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &UndoCosmeticEdit, _window, cx| {
                cosmetic_creator_store::update(cx, |state| state.undo());
            })
            .on_action(|_: &RedoCosmeticEdit, _window, cx| {
                cosmetic_creator_store::update(cx, |state| state.redo());
            })
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|page, _event, window, cx| {
                    if !page.focus_handle.contains_focused(window, cx) {
                        window.focus(&page.focus_handle, cx);
                    }
                }),
            )
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .p(theme_spacing(1.0))
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(rail)
            .children(side_panel)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .p(theme_spacing(2.0))
                    .child(self.preview(window, cx)),
            )
    }
}
