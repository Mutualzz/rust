use mutualzz_i18n::t;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, ObjectFit, PathPromptOptions, SharedString,
    Subscription, Task, Window, div, img, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{
    PERMISSION_CHANGE_NICKNAME, PERMISSION_MANAGE_NICKNAMES, has_permission,
};
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_protocol::SpaceMember;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, StyledTypography, Textarea,
    TextareaProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::user_settings::{SettingsToast, ToastHandler};

pub const SPACE_NICKNAME_MAX_LENGTH: usize = 32;
pub const SPACE_BIO_MAX_LENGTH: usize = 190;
pub const SPACE_PRONOUNS_MAX_LENGTH: usize = 40;
const AVATAR_PREVIEW_SIZE: f32 = 72.0;
const BANNER_PREVIEW_HEIGHT: f32 = 72.0;
const BANNER_PREVIEW_RADIUS: f32 = 8.0;
const IMAGE_TYPES: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
];

pub type SpaceProfileSaved = Rc<dyn Fn(&mut App)>;

pub type SaveSpaceProfile =
    Rc<dyn Fn(String, serde_json::Value, &mut App) -> Task<Result<(), String>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageKind {
    Avatar,
    Banner,
}

impl ImageKind {
    fn label(self) -> String {
        match self {
            Self::Avatar => t("space:spaceProfile.avatar"),
            Self::Banner => t("space:spaceProfile.banner"),
        }
    }

    fn description(self) -> String {
        match self {
            Self::Avatar => t("space:spaceProfile.avatarDescription"),
            Self::Banner => t("space:spaceProfile.bannerDescription"),
        }
    }
}

fn image_content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    IMAGE_TYPES
        .iter()
        .find(|(accepted, _content_type)| *accepted == extension)
        .map(|(_accepted, content_type)| *content_type)
}

pub struct SpaceProfileEditorState {
    rest: RestClient,
    toast: ToastHandler,
    nickname: Entity<InputState>,
    pronouns: Entity<InputState>,
    bio: Entity<InputState>,
    avatar: Option<String>,
    banner: Option<String>,
    uploading: Option<ImageKind>,
    saving: bool,
    synced: Option<Option<SpaceMember>>,
    _subscriptions: [Subscription; 3],
}

impl SpaceProfileEditorState {
    fn new(
        rest: RestClient,
        toast: ToastHandler,
        display_name: SharedString,
        cx: &mut Context<Self>,
    ) -> Self {
        let nickname = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(SPACE_NICKNAME_MAX_LENGTH)
                .with_placeholder(display_name)
        });
        let pronouns = cx.new(|cx| InputState::new(cx).with_max_length(SPACE_PRONOUNS_MAX_LENGTH));
        let bio = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(1, None)
                .with_max_length(SPACE_BIO_MAX_LENGTH)
        });
        let notify =
            |_state: &mut Self, _input, _event: &InputStateEvent, cx: &mut Context<Self>| {
                cx.notify();
            };
        Self {
            rest,
            toast,
            _subscriptions: [
                cx.subscribe(&nickname, notify),
                cx.subscribe(&pronouns, notify),
                cx.subscribe(&bio, notify),
            ],
            nickname,
            pronouns,
            bio,
            avatar: None,
            banner: None,
            uploading: None,
            saving: false,
            synced: None,
        }
    }

    fn sync(&mut self, member: Option<&SpaceMember>, window: &mut Window, cx: &mut Context<Self>) {
        if self.synced.as_ref() == Some(&member.cloned()) {
            return;
        }
        let text = |value: Option<&Option<String>>| -> String {
            value.and_then(|value| value.clone()).unwrap_or_default()
        };
        let nickname = text(member.map(|member| &member.nickname));
        let pronouns = text(member.map(|member| &member.pronouns));
        let bio = text(member.map(|member| &member.bio));
        self.nickname
            .update(cx, |input, cx| input.set_content(nickname, window, cx));
        self.pronouns
            .update(cx, |input, cx| input.set_content(pronouns, window, cx));
        self.bio
            .update(cx, |input, cx| input.set_content(bio, window, cx));
        self.avatar = member.and_then(|member| member.avatar.clone());
        self.banner = member.and_then(|member| member.banner.clone());
        self.synced = Some(member.cloned());
    }

    fn upload(&mut self, kind: ImageKind, path: PathBuf, cx: &mut Context<Self>) {
        let Some(content_type) = image_content_type(&path) else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("image")
            .to_owned();
        self.uploading = Some(kind);
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let bytes = std::fs::read(&path)?;
            rest.upload_profile_asset(
                AvatarFile {
                    bytes,
                    filename,
                    content_type: content_type.to_owned(),
                },
                "image",
            )
            .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.uploading = None;
                match result {
                    Ok(hash) => match kind {
                        ImageKind::Avatar => state.avatar = Some(hash),
                        ImageKind::Banner => state.banner = Some(hash),
                    },
                    Err(_) => {
                        let toast = state.toast.clone();
                        toast(
                            SettingsToast::Error(t("space:spaceProfile.uploadFailed").to_owned()),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save(
        &mut self,
        space_id: String,
        can_change_nickname: bool,
        on_save: SaveSpaceProfile,
        on_saved: Option<SpaceProfileSaved>,
        cx: &mut Context<Self>,
    ) {
        let mut fields = serde_json::json!({
            "pronouns": self.pronouns.read(cx).text(),
            "bio": self.bio.read(cx).text(),
            "avatar": self.avatar,
            "banner": self.banner,
        });
        if can_change_nickname && let Some(object) = fields.as_object_mut() {
            object.insert(
                "nickname".to_owned(),
                serde_json::Value::String(self.nickname.read(cx).text().to_owned()),
            );
        }
        self.saving = true;
        cx.notify();
        let request = on_save(space_id, fields, cx);
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                let toast = state.toast.clone();
                match result {
                    Ok(()) => {
                        toast(
                            SettingsToast::Success(t("space:spaceProfile.saved").to_owned()),
                            cx,
                        );
                        if let Some(on_saved) = on_saved {
                            on_saved(cx);
                        }
                    }
                    Err(message) => toast(
                        SettingsToast::Error(if message.is_empty() {
                            t("space:spaceProfile.failed").to_owned()
                        } else {
                            message
                        }),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn image_control(
    state: &Entity<SpaceProfileEditorState>,
    kind: ImageKind,
    hash: Option<String>,
    user_id: Option<&str>,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let muted = cx.theme().typography.colors.muted;
    let preview = hash
        .as_deref()
        .zip(user_id)
        .map(|(hash, user_id)| match kind {
            ImageKind::Avatar => div()
                .flex()
                .flex_none()
                .size(px(AVATAR_PREVIEW_SIZE))
                .child(
                    img(snapshot.rest.profile_image_url(user_id, hash))
                        .size_full()
                        .rounded_full()
                        .object_fit(ObjectFit::Cover),
                ),
            ImageKind::Banner => div().flex().w_full().h(px(BANNER_PREVIEW_HEIGHT)).child(
                img(snapshot.rest.profile_banner_url(user_id, hash))
                    .size_full()
                    .rounded(px(BANNER_PREVIEW_RADIUS))
                    .object_fit(ObjectFit::Cover),
            ),
        });
    let uploading = snapshot.uploading == Some(kind);
    let id = match kind {
        ImageKind::Avatar => "avatar",
        ImageKind::Banner => "banner",
    };
    let upload_state = state.clone();
    let remove_state = state.clone();
    let has_hash = hash.is_some();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::MEDIUM)
                .child(kind.label()),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(kind.description()),
        )
        .children(preview)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .child(
                    Button::new(
                        SharedString::from(format!("space-profile-upload-{id}")),
                        t("space:spaceProfile.upload"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            disabled: uploading,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let receiver = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: None,
                        });
                        let upload_state = upload_state.clone();
                        cx.spawn(async move |cx| {
                            let Ok(Ok(Some(paths))) = receiver.await else {
                                return;
                            };
                            let Some(path) = paths.into_iter().next() else {
                                return;
                            };
                            cx.update(|cx| {
                                upload_state.update(cx, |state, cx| state.upload(kind, path, cx))
                            });
                        })
                        .detach();
                    }),
                )
                .when(has_hash, |row| {
                    row.child(
                        Button::new(
                            SharedString::from(format!("space-profile-remove-{id}")),
                            t("space:spaceProfile.remove"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            remove_state.update(cx, |state, cx| {
                                match kind {
                                    ImageKind::Avatar => state.avatar = None,
                                    ImageKind::Banner => state.banner = None,
                                }
                                cx.notify();
                            });
                        }),
                    )
                }),
        )
        .into_any_element()
}

pub struct SpaceProfileEditorProps {
    pub space_id: String,
    pub member: Option<SpaceMember>,
    pub permissions: u64,
    pub user_id: Option<String>,
    pub display_name: SharedString,
    pub rest: RestClient,
    pub toast: ToastHandler,
    pub on_save: SaveSpaceProfile,
    pub on_saved: Option<SpaceProfileSaved>,
}

pub fn space_profile_editor(
    props: SpaceProfileEditorProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let SpaceProfileEditorProps {
        space_id,
        member,
        permissions,
        user_id,
        display_name,
        rest,
        toast,
        on_save,
        on_saved,
    } = props;
    let state = window.use_keyed_state(
        SharedString::from(format!("space-profile-editor-{space_id}")),
        cx,
        move |_window, cx| SpaceProfileEditorState::new(rest, toast, display_name, cx),
    );
    state.update(cx, |state, cx| state.sync(member.as_ref(), window, cx));
    let can_change_nickname = member.is_some()
        && (has_permission(permissions, PERMISSION_CHANGE_NICKNAME)
            || has_permission(permissions, PERMISSION_MANAGE_NICKNAMES));
    let snapshot = state.read(cx);
    let nickname_input = snapshot.nickname.clone();
    let pronouns_input = snapshot.pronouns.clone();
    let bio_input = snapshot.bio.clone();
    let avatar = snapshot.avatar.clone();
    let banner = snapshot.banner.clone();
    let saving = snapshot.saving;
    let muted = cx.theme().typography.colors.muted;
    let save_state = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(image_control(
            &state,
            ImageKind::Avatar,
            avatar,
            user_id.as_deref(),
            cx,
        ))
        .child(image_control(
            &state,
            ImageKind::Banner,
            banner,
            user_id.as_deref(),
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(input_with_label(
                    InputWithLabelProps {
                        id: "space-profile-nickname".into(),
                        label: t("space:spaceProfile.nickname").into(),
                        description: Some(if can_change_nickname {
                            t("space:spaceProfile.nicknameDescription").into()
                        } else {
                            t("space:spaceProfile.nicknameNoPermission").into()
                        }),
                        required: false,
                        api_error: None,
                        disabled: !can_change_nickname,
                        end_decorator: None,
                    },
                    &nickname_input,
                    window,
                    cx,
                )),
        )
        .child(input_with_label(
            InputWithLabelProps {
                id: "space-profile-pronouns".into(),
                label: t("space:spaceProfile.pronouns").into(),
                description: Some(t("space:spaceProfile.pronounsDescription").into()),
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &pronouns_input,
            window,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::MEDIUM)
                        .child(t("space:spaceProfile.bio")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("space:spaceProfile.bioDescription")),
                )
                .child(Textarea::new(
                    "space-profile-bio",
                    &bio_input,
                    TextareaProps::default(),
                )),
        )
        .child(
            div().flex().child(
                Button::new(
                    "space-profile-save",
                    t("space:spaceProfile.save"),
                    ButtonProps {
                        color: Color::Primary.into(),
                        disabled: saving,
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    let on_save = on_save.clone();
                    let on_saved = on_saved.clone();
                    let space_id = space_id.clone();
                    save_state.update(cx, |state, cx| {
                        state.save(space_id, can_change_nickname, on_save, on_saved, cx)
                    });
                }),
            ),
        )
        .into_any_element()
}
