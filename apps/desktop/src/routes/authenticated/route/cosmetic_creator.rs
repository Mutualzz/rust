use std::rc::Rc;

use gpui::{AnyElement, Focusable};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::cosmetics::creator::CosmeticCreatorState;
use mutualzz_protocol::COSMETIC_KINDS;
use mutualzz_ui::{ButtonGroup, ButtonGroupProps, IconButton, IconButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use super::*;
use crate::components::cosmetic_creator::CosmeticCreatorPage;
use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::{icon_button, tooltip};
use crate::stores::cosmetic_creator_store;

impl ChatView {
    pub(super) fn apply_cosmetic_creator_route(
        &mut self,
        route: &AppRoute,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(route, AppRoute::CosmeticCreator) {
            if self.cosmetic_creator.take().is_some() {
                crate::main_process::windows::set_unload_guard(None, cx);
            }
            return;
        }
        if self.cosmetic_creator.is_some() {
            return;
        }
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let page = cx.new(|cx| CosmeticCreatorPage::new(rest, client_state, cx));
        window.focus(&page.focus_handle(cx), cx);
        let guard_page = page.downgrade();
        let prompt_page = page.downgrade();
        self.cosmetic_creator = Some(page);
        crate::main_process::windows::set_unload_guard(
            Some(crate::main_process::windows::UnloadGuard {
                is_blocking: Rc::new(move |cx: &App| {
                    guard_page.upgrade().is_some() && cosmetic_creator_store::read(cx).is_dirty()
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

    pub(crate) fn open_cosmetic_creator(
        &mut self,
        space_id: Option<String>,
        kind: Option<mutualzz_protocol::CosmeticKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cosmetic_creator_store::update(cx, |state| {
            state.space_id = space_id;
            if let Some(kind) = kind {
                state.set_kind(kind);
            }
        });
        self.user_settings_open = false;
        self.navigate(AppRoute::CosmeticCreator, window, cx);
    }

    fn leave_cosmetic_creator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_navigate_back(cx) {
            self.navigate_back(window, cx);
        } else {
            self.navigate_to_resume_route(window, cx);
        }
    }

    fn close_cosmetic_creator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.cosmetic_creator.clone() else {
            return;
        };
        if cosmetic_creator_store::read(cx).is_dirty() {
            page.update(cx, |page, cx| {
                page.confirm_leave = true;
                cx.notify();
            });
        } else {
            self.leave_cosmetic_creator(window, cx);
        }
    }

    pub(super) fn cosmetic_creator_title_bar(
        &self,
        page: &Entity<CosmeticCreatorPage>,
        chat: Entity<ChatView>,
        cx: &App,
    ) -> crate::components::window_title_bar::PageTitleBar {
        let state = cosmetic_creator_store::read(cx);
        let dirty = state.is_dirty();
        let name_empty = state.name_empty();
        let can_undo = state.can_undo();
        let can_redo = state.can_redo();
        let current_kind = state.values.kind;
        let has_id = state.values.id.is_some();
        let removed = CosmeticCreatorPage::loaded_removed(cx);
        let saving = page.read(cx).saving;
        let small = |color: Color| ButtonProps {
            color: color.into(),
            size: SizeValue::Size(Size::Sm),
            ..ButtonProps::default()
        };
        let kinds = COSMETIC_KINDS.iter().copied().fold(
            ButtonGroup::new(ButtonGroupProps {
                color: Color::Neutral.into(),
                ..ButtonGroupProps::default()
            }),
            |group, kind| {
                let kind_page = page.clone();
                group.item(
                    Button::new(
                        SharedString::from(format!("cosmetic-creator-kind-{}", kind.value())),
                        t(&format!("settings:cosmeticCreator.kinds.{}", kind.value())),
                        ButtonProps {
                            selected: kind == current_kind,
                            ..small(Color::Neutral)
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        kind_page.update(cx, |page, cx| page.switch_kind(kind, cx));
                    }),
                )
            },
        );
        let history_button = |id: &'static str,
                              icon: IconName,
                              label: String,
                              enabled: bool,
                              action: fn(&mut CosmeticCreatorState)| {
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
                .on_click(move |_event, _window, cx| cosmetic_creator_store::update(cx, action)),
            )
        };
        let undo = history_button(
            "cosmetic-creator-undo",
            IconName::ArrowUUpLeft,
            t("common:undo"),
            can_undo,
            |state| state.undo(),
        );
        let redo = history_button(
            "cosmetic-creator-redo",
            IconName::ArrowUUpRight,
            t("common:redo"),
            can_redo,
            |state| state.redo(),
        );
        let reset = Button::new(
            "cosmetic-creator-reset",
            t("settings:cosmeticCreator.actions.reset"),
            ButtonProps {
                disabled: !dirty,
                ..small(Color::Neutral)
            },
        )
        .on_click(|_event, _window, cx| {
            cosmetic_creator_store::update(cx, |state| state.reset_to_baseline());
        });
        let save_page = page.clone();
        let save = Button::new(
            "cosmetic-creator-save",
            if has_id {
                t("settings:cosmeticCreator.actions.save")
            } else {
                t("settings:cosmeticCreator.actions.create")
            },
            ButtonProps {
                disabled: name_empty || !dirty || removed,
                loading: saving,
                ..small(Color::Primary)
            },
        )
        .on_click(move |_event, _window, cx| {
            save_page.update(cx, |page, cx| page.save(cx));
        });
        crate::components::window_title_bar::PageTitleBar {
            title: t("settings:cosmeticCreator.title").into(),
            back_label: t("settings:cosmeticCreator.close").into(),
            back_danger: true,
            on_back: Rc::new(move |window, cx| {
                chat.update(cx, |chat, cx| chat.close_cosmetic_creator(window, cx));
            }),
            end: vec![
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(kinds)
                    .child(undo)
                    .child(redo)
                    .child(reset)
                    .child(save)
                    .into_any_element(),
            ],
            center_extra: None,
        }
    }

    pub(super) fn cosmetic_creator_page(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.cosmetic_creator.as_ref()?;
        let page_state = page.read(cx);
        let pending_discard = page_state.pending_discard.is_some();
        let confirm = (page_state.confirm_leave || pending_discard).then(|| {
            let close_page = page.clone();
            let confirm_page = page.clone();
            let chat = cx.weak_entity();
            confirm_dialog(
                ConfirmDialogProps {
                    id: "cosmetic-creator-leave",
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
                            page.pending_discard = None;
                            cx.notify();
                        });
                        crate::main_process::windows::cancel_pending_quit(cx);
                    }),
                    on_confirm: Rc::new(move |window, cx| {
                        let ran_discard = confirm_page.update(cx, |page, cx| {
                            page.confirm_leave = false;
                            match page.pending_discard.take() {
                                Some(action) => {
                                    page.run_discard(action, cx);
                                    true
                                }
                                None => {
                                    cx.notify();
                                    false
                                }
                            }
                        });
                        if ran_discard {
                            return;
                        }
                        let pending_quit = crate::main_process::windows::take_pending_quit(cx);
                        let _ = chat.update(cx, |chat, cx| chat.leave_cosmetic_creator(window, cx));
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
