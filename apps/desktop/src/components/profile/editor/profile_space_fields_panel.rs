use gpui::{
    AnyElement, App, Context, Entity, FontWeight, ObjectFit, PathPromptOptions, SharedString, div,
    img, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputProps, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::inspector_field_label;
use crate::components::profile::editor::utils::profile_editor::{
    ProfileDraft, api_error_message, draft_from_profile,
};
use crate::components::profile::editor::utils::space_profile_draft::{
    SPACE_NICKNAME_MAX_LENGTH, SPACE_PROFILE_SETTINGS, is_space_setting_overridden,
    reset_space_setting,
};

const PANEL_RADIUS: f32 = 10.0;
const HINT_OPACITY: f32 = 0.65;
const NOTE_OPACITY: f32 = 0.55;
const AVATAR_PREVIEW_SIZE: f32 = 56.0;
const SETTING_ROW_MIN_HEIGHT: f32 = 30.0;

impl ProfileEditorState {
    pub(crate) fn pick_space_avatar(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |state, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let Ok(request) = state.update(cx, |state, cx| {
                state.uploading_space_avatar = true;
                cx.notify();
                let rest = state.rest().clone();
                Tokio::spawn_result(cx, async move {
                    rest.upload_profile_asset_path(path, "image").await
                })
            }) else {
                return;
            };
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.uploading_space_avatar = false;
                match result {
                    Ok(hash) if !hash.is_empty() => {
                        state.update_draft(cx, |draft| draft.avatar = Some(Some(hash)));
                    }
                    Ok(_) => crate::components::toast::show_error(
                        t("settings:profile.spaceProfile.uploadFailed"),
                        cx,
                    ),
                    Err(error) => crate::components::toast::show_error(
                        api_error_message(&error, &t("settings:profile.spaceProfile.uploadFailed")),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn note(text: String, opacity: f32) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .opacity(opacity)
        .child(text)
        .into_any_element()
}

fn small_neutral_button(id: impl Into<SharedString>, label: String, plain: bool) -> Button {
    let defaults = ButtonProps::default();
    Button::new(
        id.into(),
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: Color::Neutral.into(),
            variant: if plain {
                Variant::Plain
            } else {
                defaults.variant
            },
            ..defaults
        },
    )
}

pub fn profile_space_fields_panel(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    cx: &App,
) -> Option<AnyElement> {
    let snapshot = state.read(cx);
    let context = snapshot.space_context(cx)?;
    let client = snapshot.client_state.as_ref()?.read(cx);
    let owner = client.current_user.as_ref()?;
    let owner_id = owner.id.clone();
    let nickname_placeholder = owner.display_name().to_owned();
    let main_draft = draft_from_profile(&crate::stores::profile_store::own_profile_or_default(
        &owner_id, cx,
    ));
    let rest = snapshot.rest().clone();
    let uploading = snapshot.uploading_space_avatar;
    let can_change_nickname = context.can_change_nickname;
    let avatar_preview = draft
        .avatar
        .clone()
        .flatten()
        .filter(|avatar| !avatar.is_empty())
        .map(|avatar| rest.profile_image_url(&owner_id, &avatar, false));
    let customised: Vec<_> = SPACE_PROFILE_SETTINGS
        .iter()
        .copied()
        .filter(|setting| is_space_setting_overridden(draft, &main_draft, *setting))
        .collect();
    let muted = cx.theme().typography.colors.muted;
    let nickname_state = state.clone();
    let upload_state = state.clone();
    let remove_state = state.clone();
    let has_avatar = draft.avatar.clone().flatten().is_some();

    let customised_section = if customised.is_empty() {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(t("settings:profile.spaceProfile.allMain"))
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.25))
            .child(inspector_field_label(t(
                "settings:profile.spaceProfile.customised",
            )))
            .children(customised.into_iter().map(|setting| {
                let reset_state = state.clone();
                let reset_main = main_draft.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(1.0))
                    .min_h(px(SETTING_ROW_MIN_HEIGHT))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::MEDIUM)
                            .child(t(setting.label_key())),
                    )
                    .child(
                        small_neutral_button(
                            format!("space-profile-reset-{}", setting.label_key()),
                            t("settings:profile.spaceProfile.resetSetting"),
                            true,
                        )
                        .on_click(move |_event, _window, cx| {
                            let reset_main = reset_main.clone();
                            reset_state.update(cx, |state, cx| {
                                state.update_draft(cx, |draft| {
                                    reset_space_setting(draft, &reset_main, setting)
                                });
                            });
                        }),
                    )
            }))
            .into_any_element()
    };

    Some(
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(1.5))
        .rounded(px(PANEL_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .opacity(HINT_OPACITY)
                .line_height(gpui::relative(1.4))
                .child(t("settings:profile.spaceProfile.hint")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(inspector_field_label(t(
                    "settings:profile.spaceProfile.nickname",
                )))
                .child(
                    ControlledInput::new(
                        "space-profile-nickname",
                        ControlledInputKind::Single(InputProps {
                            disabled: !can_change_nickname,
                            ..InputProps::default()
                        }),
                    )
                    .value(draft.nickname.clone().unwrap_or_default())
                    .placeholder(nickname_placeholder)
                    .on_change(move |text, _window, cx| {
                        let nickname: String =
                            text.chars().take(SPACE_NICKNAME_MAX_LENGTH).collect();
                        nickname_state.update(cx, |state, cx| {
                            state.update_draft(cx, |draft| draft.nickname = Some(nickname))
                        });
                    }),
                )
                .when(!can_change_nickname, |section| {
                    section.child(note(
                        t("settings:profile.spaceProfile.nicknameNoPermission"),
                        NOTE_OPACITY,
                    ))
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(inspector_field_label(t(
                    "settings:profile.spaceProfile.avatar",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .children(avatar_preview.map(|url| {
                            img(url)
                                .flex_none()
                                .size(px(AVATAR_PREVIEW_SIZE))
                                .rounded_full()
                                .object_fit(ObjectFit::Cover)
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(theme_spacing(1.0))
                                .child(
                                    Button::new(
                                        "space-profile-avatar-upload",
                                        t("settings:profile.spaceProfile.upload"),
                                        ButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            color: Color::Neutral.into(),
                                            loading: uploading,
                                            ..ButtonProps::default()
                                        },
                                    )
                                    .on_click(
                                        move |_event, _window, cx| {
                                            upload_state.update(cx, |state, cx| {
                                                state.pick_space_avatar(cx)
                                            });
                                        },
                                    ),
                                )
                                .when(has_avatar, |buttons| {
                                    buttons.child(
                                        small_neutral_button(
                                            "space-profile-avatar-remove",
                                            t("settings:profile.spaceProfile.remove"),
                                            false,
                                        )
                                        .on_click(
                                            move |_event, _window, cx| {
                                                remove_state.update(cx, |state, cx| {
                                                    state.update_draft(cx, |draft| {
                                                        draft.avatar = Some(None)
                                                    })
                                                });
                                            },
                                        ),
                                    )
                                }),
                        ),
                )
                .child(note(
                    t("settings:profile.spaceProfile.avatarHint"),
                    NOTE_OPACITY,
                )),
        )
        .child(customised_section)
        .into_any_element(),
    )
}
