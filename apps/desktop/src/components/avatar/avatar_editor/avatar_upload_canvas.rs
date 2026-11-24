use gpui::{AnyElement, App, Entity, ExternalPaths, PathPromptOptions, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::StyledTypography;
use mutualzz_ui_core::{Breakpoint, Responsive, Size, TypographyLevel};

use crate::components::avatar::use_avatar_upload::AvatarUploadState;
use crate::components::image_cropper::{CropShape, ImageCropperProps, image_cropper};
use crate::components::user::user_avatar::user_avatar;

const PREVIEW_AVATAR_SIZE: f32 = 256.0;
const CROPPER_SIZE: Responsive<f32> = Responsive {
    xs: 180.0,
    sm: Some(220.0),
    md: Some(256.0),
    lg: None,
    xl: None,
};
const PICKER_GAP: Responsive<f32> = Responsive {
    xs: 8.0,
    sm: Some(16.0),
    md: Some(25.0),
    lg: None,
    xl: None,
};

pub fn avatar_crop_size(breakpoint: Breakpoint) -> f32 {
    CROPPER_SIZE.resolve(breakpoint)
}

pub fn avatar_cropper_props(size: f32, disabled: bool) -> ImageCropperProps {
    ImageCropperProps {
        id: "avatar-cropper".into(),
        size,
        shape: CropShape::Round,
        disabled,
        zoom_label: false,
        container_radius: None,
        slider_size: Size::Md,
        rotate_icon_size: None,
    }
}

pub fn avatar_upload_canvas(
    state: &Entity<AvatarUploadState>,
    account: &User,
    rest: &RestClient,
    breakpoint: Breakpoint,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let cropper_state = snapshot.cropper.clone();
    let props = avatar_cropper_props(avatar_crop_size(breakpoint), snapshot.saving);
    if let Some(cropper) = image_cropper(&cropper_state, &props, cx) {
        return cropper;
    }
    let pick_state = cropper_state.clone();
    let drop_state = cropper_state;
    div()
        .id("avatar-upload-picker")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(PICKER_GAP.resolve(breakpoint)))
        .cursor_pointer()
        .on_click(move |_event, _window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            let pick_state = pick_state.clone();
            cx.spawn(async move |cx| {
                let Ok(Ok(Some(paths))) = receiver.await else {
                    return;
                };
                let Some(path) = paths.into_iter().next() else {
                    return;
                };
                cx.update(|cx| pick_state.update(cx, |state, cx| state.load(path, cx)));
            })
            .detach();
        })
        .on_drop(move |paths: &ExternalPaths, _window, cx| {
            if let Some(path) = paths.paths().first().cloned() {
                drop_state.update(cx, |state, cx| state.load(path, cx));
            }
        })
        .child(user_avatar(
            Some(account),
            rest,
            PREVIEW_AVATAR_SIZE,
            false,
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .child(t("settings:profile.avatar.upload.clickOrDrag")),
        )
        .into_any_element()
}
