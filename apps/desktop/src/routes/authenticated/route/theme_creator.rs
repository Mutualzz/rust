use std::rc::Rc;

use gpui::{AnyElement, Focusable};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui::{IconButton, IconButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use super::*;
use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::theme_creator::{ThemeCreatorEvent, ThemeCreatorPage};
use crate::components::{icon_button, tooltip};
use crate::stores::theme_creator_store;

impl ChatView {
    pub(crate) fn open_theme_creator(
        &mut self,
        space_id: Option<String>,
        reset: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        theme_creator_store::update(cx, |state| {
            state.set_space_id(space_id);
            if reset {
                state.reset_to_base_theme();
            }
        });
        self.user_settings_open = false;
        self.close_space_settings();
        self.navigate(AppRoute::ThemeCreator, window, cx);
    }

    pub(super) fn apply_theme_creator_route(
        &mut self,
        route: &AppRoute,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wants_creator = matches!(route, AppRoute::ThemeCreator);
        if !wants_creator {
            if self.theme_creator.take().is_some() {
                crate::main_process::windows::set_unload_guard(None, cx);
            }
            return;
        }
        if self.theme_creator.is_some() {
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let page = cx.new(|cx| ThemeCreatorPage::new(rest, client_state, cx));
        let subscription = cx.subscribe(&page, |chat, _page, event: &ThemeCreatorEvent, cx| {
            match event {
                ThemeCreatorEvent::SelectUserTheme(theme_id) => {
                    chat.set_theme(Some(theme_id.clone()), cx)
                }
            }
            cx.notify();
        });
        window.focus(&page.focus_handle(cx), cx);
        let guard_page = page.downgrade();
        let prompt_page = page.downgrade();
        self.theme_creator = Some((page, subscription));
        crate::main_process::windows::set_unload_guard(
            Some(crate::main_process::windows::UnloadGuard {
                is_blocking: Rc::new(move |cx: &App| {
                    guard_page.upgrade().is_some() && theme_creator_store::read(cx).is_dirty()
                }),
                prompt: Rc::new(move |cx: &mut App| {
                    prompt_page
                        .update(cx, |page, cx| {
                            page.confirm_leave = true;
                            cx.notify();
                        })
                        .is_ok()
                }),
            }),
            cx,
        );
    }

    fn leave_theme_creator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_navigate_back(cx) {
            self.navigate_back(window, cx);
        } else {
            self.navigate_to_resume_route(window, cx);
        }
    }

    fn close_theme_creator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self
            .theme_creator
            .as_ref()
            .map(|(page, _subscription)| page.clone())
        else {
            return;
        };
        if theme_creator_store::read(cx).is_dirty() {
            page.update(cx, |page, cx| {
                page.confirm_leave = true;
                cx.notify();
            });
        } else {
            self.leave_theme_creator(window, cx);
        }
    }

    pub(super) fn theme_creator_title_bar(
        &self,
        page: &Entity<ThemeCreatorPage>,
        chat: Entity<ChatView>,
        cx: &App,
    ) -> crate::components::window_title_bar::PageTitleBar {
        let state = theme_creator_store::read(cx);
        let dirty = state.is_dirty();
        let name_empty = state.name_empty();
        let can_undo = state.can_undo();
        let can_redo = state.can_redo();
        let owned = page.read(cx).owned_by_user(cx);
        let saving = page.read(cx).saving;
        let draft_exists = ThemeCreatorPage::draft_exists(cx);
        let viewing_library_theme =
            state.loaded_type == mutualzz_client::theme_creator::ThemeCreatorLoadedType::Library;
        let library_actions =
            crate::components::theme_creator::theme_creator_library_actions::theme_creator_library_actions(
                page, cx,
            );
        let small = |color: Color| ButtonProps {
            color: color.into(),
            size: SizeValue::Size(Size::Sm),
            ..ButtonProps::default()
        };
        let history_button =
            |id: &'static str,
             icon: IconName,
             label: String,
             enabled: bool,
             action: fn(&mut mutualzz_client::theme_creator::ThemeCreatorState)| {
                mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("{id}-tooltip")),
                    tooltip::props(label.clone()),
                )
                .child(
                    IconButton::new(
                        id,
                        Icon::new(icon),
                        IconButtonProps {
                            variant: Variant::Plain,
                            size: SizeValue::Size(Size::Sm),
                            disabled: !enabled,
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(label)
                    .on_click(move |_event, _window, cx| theme_creator_store::update(cx, action)),
                )
            };
        let undo = history_button(
            "theme-creator-undo",
            IconName::ArrowUUpLeft,
            t("common:undo"),
            can_undo,
            |state| state.undo(),
        );
        let redo = history_button(
            "theme-creator-redo",
            IconName::ArrowUUpRight,
            t("common:redo"),
            can_redo,
            |state| state.redo(),
        );
        let reset = Button::new(
            "theme-creator-reset",
            t("settings:themeCreator.actions.reset"),
            ButtonProps {
                disabled: !dirty,
                ..small(Color::Neutral)
            },
        )
        .on_click(|_event, _window, cx| {
            theme_creator_store::update(cx, |state| state.reset_to_base_theme());
        });
        let draft = (!owned && !viewing_library_theme).then(|| {
            Button::new(
                "theme-creator-draft",
                if draft_exists {
                    t("settings:themeCreator.actions.updateDraft")
                } else {
                    t("settings:themeCreator.actions.saveDraft")
                },
                ButtonProps {
                    disabled: name_empty || !dirty,
                    ..small(Color::Warning)
                },
            )
            .on_click(|_event, _window, cx| ThemeCreatorPage::save_draft(cx))
        });
        let publish_page = page.clone();
        let publish = (!viewing_library_theme).then(|| {
            Button::new(
                "theme-creator-publish",
                if owned {
                    t("settings:themeCreator.actions.update")
                } else {
                    t("settings:themeCreator.actions.publish")
                },
                ButtonProps {
                    disabled: name_empty || (owned && !dirty),
                    loading: saving,
                    ..small(Color::Primary)
                },
            )
            .on_click(move |_event, _window, cx| {
                publish_page.update(cx, |page, cx| page.save_theme(cx));
            })
        });
        crate::components::window_title_bar::PageTitleBar {
            title: t("settings:themeCreator.title").into(),
            back_label: t("settings:themeCreator.close").into(),
            back_danger: true,
            on_back: Rc::new(move |window, cx| {
                chat.update(cx, |chat, cx| chat.close_theme_creator(window, cx));
            }),
            end: vec![
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(undo)
                    .child(redo)
                    .child(reset)
                    .children(library_actions)
                    .children(draft)
                    .children(publish)
                    .into_any_element(),
            ],
            center_extra: None,
        }
    }

    pub(super) fn theme_creator_page(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (page, _subscription) = self.theme_creator.as_ref()?;
        let confirm = page.read(cx).confirm_leave.then(|| {
            let close_page = page.clone();
            let leave_page = page.clone();
            let chat = cx.weak_entity();
            confirm_dialog(
                ConfirmDialogProps {
                    id: "theme-creator-leave",
                    title: t("settings:profile.editor.leaveTitle").into(),
                    body: t("settings:profile.editor.leaveDescription").into(),
                    confirm_label: t("settings:profile.editor.leaveConfirm").into(),
                    cancel_label: t("settings:profile.editor.keepEditing").into(),
                    pending: false,
                    body_opacity: 1.0,
                    confirm_color: mutualzz_ui_core::Color::Danger,
                    confirm_loading: false,
                    on_close: Rc::new(move |_window, cx| {
                        close_page.update(cx, |page, cx| {
                            page.confirm_leave = false;
                            cx.notify();
                        });
                        crate::main_process::windows::cancel_pending_quit(cx);
                    }),
                    on_confirm: Rc::new(move |window, cx| {
                        let pending_quit = crate::main_process::windows::take_pending_quit(cx);
                        leave_page.update(cx, |page, cx| {
                            page.confirm_leave = false;
                            cx.notify();
                        });
                        let _ = chat.update(cx, |chat, cx| chat.leave_theme_creator(window, cx));
                        crate::main_process::windows::resume_pending_quit(pending_quit, cx);
                    }),
                },
                window,
                cx,
            )
            .into_any_element()
        });
        Some(
            div()
                .relative()
                .flex()
                .size_full()
                .min_w_0()
                .min_h_0()
                .child(page.clone())
                .children(confirm)
                .into_any_element(),
        )
    }
}
