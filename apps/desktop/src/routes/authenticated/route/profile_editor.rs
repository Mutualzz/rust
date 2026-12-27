use super::*;
use mutualzz_i18n::t;

use mutualzz_ui_core::{Color, Size, SizeValue};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::profile::editor::profile_editor_page::{
    EditorConfirm, PopoutBuilder, ProfileEditorProps, ProfileEditorState, profile_editor_page,
};
use crate::components::profile::popout::{PopoutProfile, PopoutProps, user_profile_popout};

type EditorEntity = Entity<ProfileEditorState>;

pub(super) fn own_profile(owner_id: &str, cx: &App) -> mutualzz_protocol::UserProfile {
    crate::stores::profile_store::read(cx)
        .own_profile()
        .cloned()
        .flatten()
        .unwrap_or_else(|| mutualzz_protocol::UserProfile {
            user_id: owner_id.to_owned(),
            ..mutualzz_protocol::UserProfile::default()
        })
}

impl ChatView {
    fn leave_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_navigate_back(cx) {
            self.navigate_back(window, cx);
        } else {
            self.navigate_to_resume_route(window, cx);
        }
    }

    fn close_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.profile_editor.clone() else {
            return;
        };
        let Some(owner_id) = self.current_user_id(cx) else {
            return;
        };
        let profile = own_profile(&owner_id, cx);
        if editor.read(cx).is_dirty(&profile, cx) {
            editor.update(cx, |editor, cx| {
                editor.confirm = Some(EditorConfirm::Leave);
                cx.notify();
            });
        } else {
            self.leave_profile_editor(window, cx);
        }
    }

    pub(super) fn open_cosmetic_creator_from_profile(
        &mut self,
        kind: Option<mutualzz_protocol::CosmeticKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.profile_editor.clone() else {
            return;
        };
        let Some(owner_id) = self.current_user_id(cx) else {
            return;
        };
        let profile = own_profile(&owner_id, cx);
        if editor.read(cx).is_dirty(&profile, cx) {
            editor.update(cx, |editor, cx| {
                editor.confirm = Some(EditorConfirm::OpenCosmeticCreator(kind));
                cx.notify();
            });
        } else {
            let space_id = editor.read(cx).selected_space_id.clone();
            self.open_cosmetic_creator(space_id, kind, window, cx);
        }
    }

    fn open_profile_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.profile_editor.clone() else {
            return;
        };
        let Some(draft) = editor.read(cx).draft().cloned() else {
            return;
        };
        let Some(account) = self.state.read(cx).current_user.clone() else {
            return;
        };
        let space_id = editor.read(cx).selected_space_id.clone();
        crate::components::profile::editor::utils::profile_editor::set_preview_draft(
            &account.id,
            draft,
            space_id.as_deref(),
            cx,
        );
        self.profile_preview_requested = true;
        self.navigate(
            mutualzz_client::navigation::AppRoute::UserProfile(
                account.username.to_lowercase(),
                None,
            ),
            window,
            cx,
        );
    }

    pub(super) fn current_user_id(&self, cx: &App) -> Option<String> {
        self.state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
    }

    pub(super) fn profile_editor_title_bar(
        &self,
        editor: &EditorEntity,
        chat: Entity<ChatView>,
        cx: &App,
    ) -> crate::components::window_title_bar::PageTitleBar {
        let saving = editor.read(cx).saving;
        let space_title = editor
            .read(cx)
            .space_context(cx)
            .map(|context| context.space_name);
        let in_space = editor.read(cx).selected_space_id.is_some();
        let preview_chat = chat.clone();
        let back_chat = chat.clone();
        let discard_chat = chat.clone();
        let reset_chat = chat.clone();
        let save_chat = chat;
        let reset_editor = editor.clone();
        let discard_editor = editor.clone();
        let save_editor = editor.clone();
        let small = |color: Color| ButtonProps {
            color: color.into(),
            size: SizeValue::Size(Size::Sm),
            ..ButtonProps::default()
        };
        crate::components::window_title_bar::PageTitleBar {
            title: match space_title {
                Some(space_name) => format!(
                    "{} \u{b7} {space_name}",
                    t("settings:profile.spaceProfile.title")
                )
                .into(),
                None => t("settings:profile.customizeProfile").into(),
            },
            back_label: t("settings:profile.close").into(),
            back_danger: false,
            on_back: Rc::new(move |window, cx| {
                back_chat.update(cx, |chat, cx| chat.close_profile_editor(window, cx));
            }),
            end: vec![
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .child(
                        Button::new("profile-editor-preview", t("settings:profile.preview"), small(Color::Neutral))
                            .on_click(move |_event, window, cx| {
                                preview_chat
                                    .update(cx, |chat, cx| chat.open_profile_preview(window, cx));
                            }),
                    )
                    .child(
                        Button::new("profile-editor-discard", t("settings:profile.editor.discard"), small(Color::Neutral))
                            .on_click(move |_event, _window, cx| {
                                let Some(owner_id) = discard_chat.read(cx).current_user_id(cx)
                                else {
                                    return;
                                };
                                let profile = own_profile(&owner_id, cx);
                                crate::components::profile::editor::utils::profile_editor::clear_preview_draft(cx);
                                discard_editor
                                    .update(cx, |editor, cx| editor.discard(&profile, cx));
                            }),
                    )
                    .child(if in_space {
                        Button::new(
                            "profile-editor-reset-to-main",
                            t("settings:profile.spaceProfile.resetToMain"),
                            small(Color::Danger),
                        )
                        .on_click(move |_event, _window, cx| {
                            let Some(owner_id) = reset_chat.read(cx).current_user_id(cx) else {
                                return;
                            };
                            let profile = own_profile(&owner_id, cx);
                            reset_editor
                                .update(cx, |editor, cx| editor.reset_space_to_main(&profile, cx));
                        })
                    } else {
                        Button::new(
                            "profile-editor-reset",
                            t("settings:profile.editor.resetToEmpty"),
                            small(Color::Danger),
                        )
                        .on_click(move |_event, _window, cx| {
                            reset_editor.update(cx, |editor, cx| {
                                editor.confirm = Some(EditorConfirm::Reset);
                                cx.notify();
                            });
                        })
                    })
                    .child(
                        div()
                            .relative()
                            .flex()
                            .child(crate::components::tour::product_tour::tour_target("profile-save"))
                            .child(
                        Button::new(
                            "profile-editor-save",
                            t("common:save"),
                            ButtonProps {
                                loading: saving,
                                ..small(Color::Primary)
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            let Some(owner_id) = save_chat.read(cx).current_user_id(cx) else {
                                return;
                            };
                            let profile = own_profile(&owner_id, cx);
                            save_editor.update(cx, |editor, cx| editor.save(&profile, cx));
                        }),
                            ),
                    )
                    .into_any_element(),
            ],
            center_extra: editor
                .read(cx)
                .music_player
                .as_ref()
                .map(|(_music, player)| player.clone())
                .map(|player| {
                    Rc::new(move |window: &mut Window, cx: &mut App| {
                        crate::components::profile::shared::profile_music_player::profile_music_title_bar_button(
                            &player, window, cx,
                        )
                    }) as crate::components::window_title_bar::CenterExtra
                }),
        }
    }

    pub(super) fn profile_editor_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let editor = self.profile_editor.clone()?;
        let owner = self.state.read(cx).current_user.clone()?;
        let rest = self.rest.clone();
        let popout_owner = owner.clone();
        let popout_editor = editor.clone();
        let popout: PopoutBuilder = Rc::new(move |profile, window, cx| {
            let editor = popout_editor.read(cx);
            let opened_at = editor.opened_at;
            let profile_store = crate::stores::profile_store::read(cx);
            let connections = profile_store.connections(&popout_owner.id);
            let recent = profile_store.recent_activities(&popout_owner.id);
            let summary = crate::components::presence::summarize(None, false, &rest, cx);
            let draft = editor.draft();
            let display_name = draft
                .and_then(crate::components::profile::editor::utils::space_profile_draft::draft_display_name_override)
                .unwrap_or_else(|| popout_owner.display_name().to_owned());
            let avatar_hash_override = draft
                .and_then(|draft| {
                    crate::components::profile::editor::utils::space_profile_draft::draft_avatar_override(draft)
                })
                .flatten();
            let scoped_theme = profile
                .theme
                .as_ref()
                .and_then(crate::contexts::profile_theme::build_profile_theme);
            let props = PopoutProps {
                on_edit_part: None,
                view_as: None,
                cosmetic_overrides: Default::default(),
                member_cosmetics: None,
                user: &popout_owner,
                display_name,
                profile: PopoutProfile::Loaded(Box::new(profile.clone())),
                connections,
                recent,
                recent_expanded: false,
                on_toggle_recent: Rc::new(|_window, _cx| {}),
                opened_at,
                summary,
                is_self: true,
                composer: None,
                expanded: false,
                now_ms: chrono::Utc::now().timestamp_millis(),
                on_toggle_expanded: Rc::new(|_window, _cx| {}),
                on_open_profile_page: None,
                avatar_hash_override,
                pronouns_override: Some(profile.pronouns.clone().unwrap_or_default()),
                view_switch: None,
                roles: None,
            };
            let rest = rest.clone();
            mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
                let primary_text = cx.theme().typography.colors.primary;
                div()
                    .text_color(primary_text)
                    .child(user_profile_popout(props, &rest, window, cx))
                    .into_any_element()
            })
        });
        let page = profile_editor_page(
            ProfileEditorProps {
                state: editor.clone(),
                owner: owner.clone(),
                popout,
            },
            &self.state,
            window,
            cx,
        );
        let confirm = editor.read(cx).confirm;
        let resetting = editor.read(cx).resetting;
        let close_editor = editor.clone();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            close_editor.update(cx, |editor, cx| {
                editor.confirm = None;
                cx.notify();
            });
            crate::main_process::windows::cancel_pending_quit(cx);
        });
        let chat = cx.weak_entity();
        let modal = confirm.map(|confirm| match confirm {
            EditorConfirm::Leave | EditorConfirm::OpenCosmeticCreator(_) => {
                let leave_editor = editor.clone();
                let space_id = editor.read(cx).selected_space_id.clone();
                confirm_dialog(
                    ConfirmDialogProps {
                        id: "profile-leave",
                        title: t("settings:profile.editor.leaveTitle").into(),
                        body: t("settings:profile.editor.leaveDescription").into(),
                        confirm_label: t("settings:profile.editor.leaveConfirm").into(),
                        cancel_label: t("settings:profile.editor.keepEditing").into(),
                        pending: false,
                        body_opacity: 0.85,
                        confirm_color: mutualzz_ui_core::Color::Danger,
                        confirm_loading: false,
                        on_close,
                        on_confirm: Rc::new(move |window, cx| {
                            leave_editor.update(cx, |editor, cx| {
                                editor.confirm = None;
                                cx.notify();
                            });
                            if let EditorConfirm::OpenCosmeticCreator(kind) = confirm {
                                let space_id = space_id.clone();
                                let _ = chat.update(cx, |chat, cx| {
                                    chat.open_cosmetic_creator(space_id, kind, window, cx)
                                });
                                return;
                            }
                            let pending_quit = crate::main_process::windows::take_pending_quit(cx);
                            let _ =
                                chat.update(cx, |chat, cx| chat.leave_profile_editor(window, cx));
                            crate::main_process::windows::resume_pending_quit(pending_quit, cx);
                        }),
                    },
                    window,
                    cx,
                )
                .into_any_element()
            }
            EditorConfirm::Reset => {
                let reset_editor = editor.clone();
                confirm_dialog(
                    ConfirmDialogProps {
                        id: "profile-reset",
                        title: t("settings:profile.editor.resetTitle").into(),
                        body: t("settings:profile.editor.resetDescription").into(),
                        confirm_label: t("settings:profile.editor.resetToEmpty").into(),
                        cancel_label: t("common:cancel").into(),
                        pending: resetting,
                        body_opacity: 0.85,
                        confirm_color: mutualzz_ui_core::Color::Danger,
                        confirm_loading: false,
                        on_close,
                        on_confirm: Rc::new(move |_window, cx| {
                            reset_editor.update(cx, |editor, cx| editor.reset_to_empty(cx));
                        }),
                    },
                    window,
                    cx,
                )
                .into_any_element()
            }
        });
        Some(
            div()
                .relative()
                .flex()
                .size_full()
                .min_w_0()
                .min_h_0()
                .child(page)
                .children(modal)
                .into_any_element(),
        )
    }
}
