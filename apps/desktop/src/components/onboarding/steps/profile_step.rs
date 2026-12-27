use std::rc::Rc;

use gpui::{
    AnyElement, Context, Focusable, FontWeight, PathPromptOptions, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_i18n::t;
use mutualzz_protocol::{User, UserProfile};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::StepSave;
use crate::components::avatar::avatar_editor::avatar_draw::{AvatarDrawProps, avatar_draw};
use crate::components::avatar::avatar_editor::avatar_upload::{AvatarUploadProps, avatar_upload};
use crate::components::avatar::avatar_editor::avatars::{AvatarsProps, avatars};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::onboarding::{AvatarModal, OnboardingView, StepContent};
use crate::components::profile::editor::profile_markdown_field::{
    MarkdownFieldProps, profile_markdown_field,
};
use crate::components::profile::editor::utils::profile_editor::{
    ProfileDraft, api_error_message, apply_preview_draft, draft_from_profile, save_payload,
};
use crate::components::profile::popout::{
    PopoutProfile, PopoutProps, ProfilePopoutEditPart, user_profile_popout,
};
use crate::stores::profile_store;

const FIELDS_MIN_WIDTH: f32 = 320.0;
const BIO_MAX_LENGTH: usize = 512;

fn field_label(label: String) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

fn small_button(id: &'static str, label: String, variant: Variant, disabled: bool) -> Button {
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: Color::Neutral.into(),
            variant,
            disabled,
            ..ButtonProps::default()
        },
    )
}

impl OnboardingView {
    fn load_draft(&mut self, account: &User, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_some() {
            return;
        }
        profile_store::resolve_own(&self.rest, cx);
        if profile_store::read(cx).own_profile().is_none() {
            return;
        }
        let profile = profile_store::own_profile_or_default(&account.id, cx);
        let mut draft = draft_from_profile(&profile);
        if draft.pronouns.is_empty()
            && let Some(pronouns) = account.pronouns.clone()
        {
            draft.pronouns = pronouns;
        }
        let pronouns = draft.pronouns.clone();
        let display_name = account.global_name.clone().unwrap_or_default();
        self.draft = Some(draft);
        self.pronouns
            .update(cx, |input, cx| input.set_content(pronouns, window, cx));
        self.display_name
            .update(cx, |input, cx| input.set_content(display_name, window, cx));
    }

    pub(crate) fn save_profile(&self, cx: &mut Context<Self>) -> Option<StepSave> {
        let account = self.account(cx)?;
        let draft = self.draft.clone()?;
        let payload = save_payload(&draft);
        let display_name = self.display_name.read(cx).text().trim().to_owned();
        let renames = !display_name.is_empty()
            && account.global_name.as_deref() != Some(display_name.as_str());
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            if renames {
                rest.update_me(serde_json::json!({ "globalName": display_name }))
                    .await?;
            }
            rest.save_own_profile(&payload).await
        });
        Some(cx.spawn(async move |_view, cx| match request.await {
            Ok(saved) => {
                cx.update(|cx| store_saved_profile(saved, cx));
                Ok(())
            }
            Err(error) => Err(
                api_error_message(&error, &t("settings:profile.editor.failedSaveProfile")).into(),
            ),
        }))
    }

    fn update_draft(&mut self, change: impl FnOnce(&mut ProfileDraft), cx: &mut Context<Self>) {
        if let Some(draft) = self.draft.as_mut() {
            change(draft);
            cx.notify();
        }
    }

    fn pick_banner(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |view, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let Ok(request) = view.update(cx, |view, cx| {
                view.uploading_banner = true;
                view.error = None;
                cx.notify();
                let rest = view.rest.clone();
                Tokio::spawn_result(cx, async move {
                    rest.upload_profile_asset_path(path, "banner").await
                })
            }) else {
                return;
            };
            let result = request.await;
            let _ = view.update(cx, |view, cx| {
                view.uploading_banner = false;
                match result {
                    Ok(hash) => view.update_draft(|draft| draft.banner = Some(hash), cx),
                    Err(error) => {
                        view.error = Some(
                            api_error_message(
                                &error,
                                &t("settings:profile.editor.failedUploadBanner"),
                            )
                            .into(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn edit_profile_part(
        &mut self,
        part: ProfilePopoutEditPart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match part {
            ProfilePopoutEditPart::Banner => {
                if !self.uploading_banner {
                    self.pick_banner(cx);
                }
            }
            ProfilePopoutEditPart::Avatar => {
                self.avatar_modal = Some(AvatarModal::Upload);
                cx.notify();
            }
            ProfilePopoutEditPart::Name => window.focus(&self.display_name.focus_handle(cx), cx),
            ProfilePopoutEditPart::Pronouns => window.focus(&self.pronouns.focus_handle(cx), cx),
            ProfilePopoutEditPart::Bio => {
                self.bio_focus_request += 1;
                cx.notify();
            }
        }
    }

    pub(crate) fn profile_step(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        let Some(account) = self.account(cx) else {
            return StepContent {
                description: None,
                content: None,
                can_save: false,
            };
        };
        self.load_draft(&account, window, cx);
        let Some(draft) = self.draft.clone() else {
            let failed = profile_store::read(cx).own_profile_failed();
            return StepContent {
                description: failed.then(|| t("settings:onboarding.steps.profile.loadFailed")),
                content: None,
                can_save: false,
            };
        };
        let profile = profile_store::own_profile_or_default(&account.id, cx);
        let fields = self.profile_fields(&draft, window, cx);
        let card = self.profile_card(&account, &profile, &draft, window, cx);
        let content = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(8.0))
            .child(fields)
            .child(div().flex_none().child(card))
            .into_any_element();
        StepContent {
            description: None,
            content: Some(content),
            can_save: !self.uploading_banner,
        }
    }

    fn profile_fields(
        &self,
        draft: &ProfileDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let avatar_button = |id, label, modal, cx: &mut Context<Self>| {
            small_button(id, label, Variant::Soft, false).on_click(cx.listener(
                move |view, _event, _window, cx| {
                    view.avatar_modal = Some(modal);
                    cx.notify();
                },
            ))
        };
        let upload_avatar = avatar_button(
            "onboarding-avatar-upload",
            t("settings:profile.methodUpload"),
            AvatarModal::Upload,
            cx,
        );
        let draw_avatar = avatar_button(
            "onboarding-avatar-draw",
            t("settings:profile.methodDraw"),
            AvatarModal::Draw,
            cx,
        );
        let pick_avatar = avatar_button(
            "onboarding-avatar-pick",
            t("settings:profile.methodAvatars"),
            AvatarModal::Avatars,
            cx,
        );
        let labelled = |id: &'static str, label: String| InputWithLabelProps {
            id: id.into(),
            label: label.into(),
            description: None,
            required: false,
            api_error: None,
            disabled: false,
            end_decorator: None,
        };
        let bio_view = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(px(FIELDS_MIN_WIDTH))
            .min_w_0()
            .gap(theme_spacing(4.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(field_label(t("settings:onboarding.steps.profile.avatar")))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme_spacing(2.0))
                            .child(upload_avatar)
                            .child(draw_avatar)
                            .child(pick_avatar),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(field_label(t("settings:profile.editor.banner")))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(theme_spacing(2.0))
                            .child(
                                Button::new(
                                    "onboarding-banner-upload",
                                    t("settings:profile.methodUpload"),
                                    ButtonProps {
                                        size: SizeValue::Size(Size::Sm),
                                        color: Color::Neutral.into(),
                                        variant: Variant::Soft,
                                        loading: self.uploading_banner,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    cx.listener(|view, _event, _window, cx| view.pick_banner(cx)),
                                ),
                            )
                            .when(draft.banner.is_some(), |row| {
                                row.child(
                                    small_button(
                                        "onboarding-banner-remove",
                                        t("settings:profile.remove"),
                                        Variant::Plain,
                                        self.uploading_banner,
                                    )
                                    .on_click(cx.listener(
                                        |view, _event, _window, cx| {
                                            view.update_draft(|draft| draft.banner = None, cx);
                                        },
                                    )),
                                )
                            }),
                    ),
            )
            .child(input_with_label(
                labelled("onboarding-display-name", t("settings:account.displayName")),
                &self.display_name,
                window,
                cx,
            ))
            .child(input_with_label(
                labelled("onboarding-pronouns", t("settings:profile.editor.pronouns")),
                &self.pronouns,
                window,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(field_label(t("settings:profile.editor.bio")))
                    .child(profile_markdown_field(
                        MarkdownFieldProps {
                            id: "onboarding-bio".into(),
                            value: draft.bio.clone(),
                            placeholder: t("settings:profile.editor.bioPlaceholder").into(),
                            max_length: Some(BIO_MAX_LENGTH),
                            focus_request: Some(self.bio_focus_request),
                            min_height: 22.0,
                        },
                        &self.rest,
                        move |bio, _window, cx| {
                            let _ = bio_view.update(cx, |view, cx| {
                                view.update_draft(|draft| draft.bio = bio, cx);
                            });
                        },
                    )),
            )
            .children(self.error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .into_any_element()
    }

    fn profile_card(
        &self,
        account: &User,
        profile: &UserProfile,
        draft: &ProfileDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        profile_store::resolve_connections(&account.id, &self.rest, cx);
        profile_store::resolve_recent_activities(&account.id, &self.rest, cx);
        let preview = apply_preview_draft(profile, draft);
        let typed_name = self.display_name.read(cx).text().trim().to_owned();
        let display_name = if typed_name.is_empty() {
            account.username.clone()
        } else {
            typed_name
        };
        let store = profile_store::read(cx);
        let connections = store.connections(&account.id);
        let recent = store.recent_activities(&account.id);
        let summary = crate::components::presence::summarize(None, false, &self.rest, cx);
        let scoped_theme = preview
            .theme
            .as_ref()
            .and_then(crate::contexts::profile_theme::build_profile_theme);
        let edit_view = cx.weak_entity();
        let props = PopoutProps {
            on_edit_part: Some(Rc::new(move |part, window, cx| {
                let _ = edit_view.update(cx, |view, cx| view.edit_profile_part(part, window, cx));
            })),
            view_as: None,
            cosmetic_overrides: Default::default(),
            member_cosmetics: None,
            user: account,
            display_name,
            profile: PopoutProfile::Loaded(Box::new(preview)),
            connections,
            recent,
            recent_expanded: false,
            on_toggle_recent: Rc::new(|_window, _cx| {}),
            opened_at: self.opened_at,
            summary,
            is_self: true,
            composer: None,
            expanded: false,
            now_ms: chrono::Utc::now().timestamp_millis(),
            on_toggle_expanded: Rc::new(|_window, _cx| {}),
            on_open_profile_page: None,
            avatar_hash_override: None,
            pronouns_override: Some(draft.pronouns.clone()),
            view_switch: None,
            roles: None,
        };
        let rest = self.rest.clone();
        mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let primary_text = cx.theme().typography.colors.primary;
            div()
                .text_color(primary_text)
                .child(user_profile_popout(props, &rest, window, cx))
                .into_any_element()
        })
    }

    pub(crate) fn avatar_modal_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.avatar_modal?;
        let account = self.account(cx)?;
        let rest = self.rest.clone();
        let close_view = cx.weak_entity();
        let on_close: ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_view.update(cx, |view, cx| {
                view.avatar_modal = None;
                cx.notify();
            });
        });
        let saved_view = cx.weak_entity();
        let on_saved = Rc::new(move |cx: &mut gpui::App| {
            let _ = saved_view.update(cx, |view, cx| {
                view.avatar_modal = None;
                cx.notify();
            });
        });
        let client_state = self.client_state.clone();
        Some(match modal {
            AvatarModal::Upload => avatar_upload(
                AvatarUploadProps {
                    rest,
                    account,
                    on_close,
                    on_saved,
                },
                window,
                cx,
            )
            .into_any_element(),
            AvatarModal::Draw => avatar_draw(
                AvatarDrawProps {
                    rest,
                    on_close,
                    on_saved,
                },
                window,
                cx,
            )
            .into_any_element(),
            AvatarModal::Avatars => avatars(
                AvatarsProps {
                    rest,
                    account,
                    on_close,
                    on_saved,
                    on_previous_removed: Rc::new(move |avatar, cx| {
                        client_state.update(cx, |state, cx| {
                            state.remove_previous_avatar(&avatar);
                            cx.notify();
                        });
                    }),
                },
                window,
                cx,
            )
            .into_any_element(),
        })
    }
}

fn store_saved_profile(saved: UserProfile, cx: &mut gpui::App) {
    crate::stores::query_client::set_data(
        &profile_store::own_profile_key(),
        Some(saved.clone()),
        mutualzz_client::query::QueryOptions::default(),
        cx,
    );
    crate::stores::query_client::set_data(
        &profile_store::profile_key(&saved.user_id),
        mutualzz_client::ProfileFetch::Found(Box::new(saved)),
        mutualzz_client::query::QueryOptions::default(),
        cx,
    );
}
