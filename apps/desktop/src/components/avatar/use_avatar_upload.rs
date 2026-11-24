use gpui::{App, Context, Entity, Window, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_i18n::t;

use crate::components::image_cropper::{GIF_CONTENT_TYPE, ImageCropperState};
use crate::components::modals::modal_form::FormDone;

const PNG_CONTENT_TYPE: &str = "image/png";

pub struct AvatarUploadState {
    pub(crate) cropper: Entity<ImageCropperState>,
    pub(crate) saving: bool,
    pub(crate) error: Option<String>,
}

impl AvatarUploadState {
    pub(crate) fn has_file(&self, cx: &App) -> bool {
        self.cropper.read(cx).file.is_some()
    }

    pub(crate) fn reset(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        cx.notify();
    }

    pub(crate) fn save(
        &mut self,
        skip_crop: bool,
        size: f32,
        rest: RestClient,
        on_saved: FormDone,
        cx: &mut Context<Self>,
    ) {
        let cropper = self.cropper.read(cx);
        let (Some(file), Some(area)) = (cropper.file.as_ref(), cropper.cropped_area(size)) else {
            return;
        };
        let bytes = file.bytes.clone();
        let filename = file.filename.clone();
        let is_gif = file.content_type == GIF_CONTENT_TYPE;
        let original_type = file.content_type.to_owned();
        let rotation_degrees = cropper.rotation;
        self.saving = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            let upload = if skip_crop || is_gif {
                AvatarFile {
                    bytes: bytes.as_ref().clone(),
                    filename,
                    content_type: original_type,
                }
            } else {
                AvatarFile {
                    bytes: crop_avatar_image(&bytes, &area, rotation_degrees)?,
                    filename,
                    content_type: PNG_CONTENT_TYPE.to_owned(),
                }
            };
            rest.update_avatar(upload, is_gif.then_some(area)).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                match result {
                    Ok(()) => {
                        state.cropper.update(cx, |cropper, cx| cropper.reset(cx));
                        state.error = None;
                        on_saved(cx);
                    }
                    Err(error) => {
                        let message = error.to_string();
                        state.error = Some(if message.is_empty() {
                            t("settings:profile.avatar.upload.genericError").to_owned()
                        } else {
                            message
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn use_avatar_upload(
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<AvatarUploadState> {
    window.use_keyed_state(key, cx, |_window, cx| AvatarUploadState {
        cropper: cx.new(|_cx| ImageCropperState::new()),
        saving: false,
        error: None,
    })
}
