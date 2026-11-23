mod pages;
mod preview;
mod theme_creator_rail;
mod theme_creator_side_panel;
mod use_theme_creator_actions;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding,
    ScrollHandle, Window, actions, div, prelude::*,
};
use mutualzz_client::theme_creator::ThemeCreatorPage as CreatorPage;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui_core::theme_spacing;

use crate::stores::theme_creator_store;

actions!(theme_creator, [UndoThemeEdit, RedoThemeEdit]);

const KEY_CONTEXT: &str = "ThemeCreator";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-z", UndoThemeEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-z", RedoThemeEdit, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-y", RedoThemeEdit, Some(KEY_CONTEXT)),
    ]);
}

pub enum ThemeCreatorEvent {
    SelectUserTheme(String),
}

pub struct ThemeCreatorPage {
    rest: RestClient,
    client_state: Entity<ClientState>,
    pub saving: bool,
    pub confirm_leave: bool,
    preview_embossed: bool,
    preview_scroll: ScrollHandle,
    focus_handle: FocusHandle,
}

impl EventEmitter<ThemeCreatorEvent> for ThemeCreatorPage {}

impl Focusable for ThemeCreatorPage {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ThemeCreatorPage {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        theme_creator_store::update(cx, |state| state.close_panel());
        let preview_embossed = client_state.read(cx).prefer_embossed;
        let preview_scroll = ScrollHandle::new();
        preview_scroll.scroll_to_bottom();
        Self {
            rest,
            client_state,
            saving: false,
            confirm_leave: false,
            preview_embossed,
            preview_scroll,
            focus_handle: cx.focus_handle(),
        }
    }

    fn account_id(&self, cx: &App) -> Option<String> {
        self.client_state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
    }

    pub fn owned_by_user(&self, cx: &App) -> bool {
        theme_creator_store::read(cx).owned_by(self.account_id(cx).as_deref())
    }

    fn panel_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = theme_creator_store::read(cx);
        let adaptive = state.values.adaptive;
        match state.current_page {
            CreatorPage::Library => self.library_page(window, cx),
            CreatorPage::Details => pages::details_page(cx),
            CreatorPage::Wallpaper => self.wallpaper_page(window, cx),
            CreatorPage::Adaptive if adaptive => self.colors_adaptive_page(cx),
            CreatorPage::Base if !adaptive => pages::colors_base_page(cx),
            CreatorPage::Feedback if !adaptive => pages::colors_feedback_page(cx),
            CreatorPage::Typography if !adaptive => self.colors_typography_page(cx),
            CreatorPage::Adaptive
            | CreatorPage::Base
            | CreatorPage::Feedback
            | CreatorPage::Typography => div().into_any_element(),
        }
    }
}

impl gpui::Render for ThemeCreatorPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = theme_creator_store::read(cx);
        let panel_open = state.panel_open;
        let panel_title = t(state.current_page.label_key());
        let rail = theme_creator_rail::theme_creator_rail(cx);
        let side_panel = panel_open.then(|| {
            let content = self.panel_page(window, cx);
            theme_creator_side_panel::theme_creator_side_panel(panel_title, Some(content), cx)
        });
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(|_: &UndoThemeEdit, _window, cx| {
                theme_creator_store::update(cx, |state| state.undo());
            })
            .on_action(|_: &RedoThemeEdit, _window, cx| {
                theme_creator_store::update(cx, |state| state.redo());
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
