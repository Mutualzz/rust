use gpui::{
    AnyElement, App, Context, Entity, ExternalPaths, PathPromptOptions, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Responsive, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::image_cropper::{
    CropShape, GIF_CONTENT_TYPE, ImageCropperProps, ImageCropperState, image_cropper, magnifier,
    rotate_button, zoom_slider,
};
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const PNG_CONTENT_TYPE: &str = "image/png";
const PREVIEW_AVATAR_SIZE: f32 = 256.0;
const MODAL_ELEVATION: u8 = 4;
const MODAL_RADIUS: f32 = 40.0;
const MODAL_MAX_WIDTH: f32 = 500.0;
const MODAL_MIN_HEIGHT: f32 = 300.0;
const ERROR_MARGIN_TOP: f32 = 32.0;
const EXTRA_SMALL_MIN_WIDTH_FRACTION: f32 = 0.9;
const MIN_WIDTH: Responsive<f32> = Responsive {
    xs: 0.0,
    sm: Some(340.0),
    md: Some(420.0),
    lg: Some(500.0),
    xl: None,
};
const CROPPER_SIZE: Responsive<f32> = Responsive {
    xs: 180.0,
    sm: Some(220.0),
    md: Some(256.0),
    lg: None,
    xl: None,
};
const CONTROLS_GAP: Responsive<f32> = Responsive {
    xs: 4.0,
    sm: Some(10.0),
    md: Some(15.0),
    lg: None,
    xl: None,
};
const CONTROLS_MARGIN_TOP: Responsive<f32> = Responsive {
    xs: 4.0,
    sm: Some(8.0),
    md: Some(10.0),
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
const AREA_PADDING_X: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: None,
    lg: None,
    xl: None,
};
const AREA_PADDING_Y: Responsive<f32> = Responsive {
    xs: 24.0,
    sm: Some(40.0),
    md: Some(48.0),
    lg: None,
    xl: None,
};
const BAR_PADDING: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: None,
    lg: None,
    xl: None,
};
const BUTTON_GROUP_GAP: Responsive<f32> = Responsive {
    xs: 8.0,
    sm: Some(20.0),
    md: None,
    lg: None,
    xl: None,
};

pub struct AvatarUploadState {
    cropper: Entity<ImageCropperState>,
    saving: bool,
    error: Option<String>,
}

impl AvatarUploadState {
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        cx.notify();
    }

    fn save(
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

pub struct AvatarUploadProps {
    pub rest: RestClient,
    pub account: User,
    pub on_close: Option<ModalCloseHandler>,
    pub on_saved: FormDone,
}

pub fn avatar_upload(props: AvatarUploadProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state =
        window.use_keyed_state("avatar-upload-state", cx, |_window, cx| AvatarUploadState {
            cropper: cx.new(|_cx| ImageCropperState::new()),
            saving: false,
            error: None,
        });
    let theme = cx.theme().clone();
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let size = CROPPER_SIZE.resolve(breakpoint);
    let embedded = props.on_close.is_none();
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let error = snapshot.error.clone();
    let cropper_state = snapshot.cropper.clone();
    let has_file = cropper_state.read(cx).file.is_some();
    let cropper_props = ImageCropperProps {
        id: "avatar-cropper".into(),
        size,
        shape: CropShape::Round,
        disabled: saving,
        zoom_label: false,
        container_radius: None,
        slider_size: mutualzz_ui_core::Size::Md,
        rotate_icon_size: None,
    };

    let area = if let Some(cropper) = image_cropper(&cropper_state, &cropper_props, cx) {
        let controls = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(CONTROLS_GAP.resolve(breakpoint)))
            .w(px(size))
            .mt(px(CONTROLS_MARGIN_TOP.resolve(breakpoint)))
            .child(magnifier())
            .child(
                div()
                    .flex_1()
                    .child(zoom_slider(&cropper_state, &cropper_props, cx)),
            )
            .child(rotate_button(&cropper_state, &cropper_props, cx));
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(cropper)
            .child(controls)
            .children(error.clone().map(|error| {
                div()
                    .mt(px(ERROR_MARGIN_TOP))
                    .text_color(theme.colors.danger)
                    .child(error)
            }))
            .into_any_element()
    } else {
        let pick_state = cropper_state.clone();
        let drop_state = cropper_state.clone();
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
                Some(&props.account),
                &props.rest,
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
    };

    let save_state = state.clone();
    let skip_state = state.clone();
    let save_rest = props.rest.clone();
    let skip_rest = props.rest.clone();
    let save_done = props.on_saved.clone();
    let skip_done = props.on_saved.clone();
    let reset_state = state.clone();
    let cancel = props.on_close.clone();
    let group_gap = px(BUTTON_GROUP_GAP.resolve(breakpoint));
    let bar = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .justify_between()
        .when(embedded, |bar| {
            bar.pb(theme_spacing(1.5)).px(theme_spacing(2.0))
        })
        .when(!embedded, |bar| {
            bar.pb(px(BAR_PADDING.resolve(breakpoint)))
                .px(px(BAR_PADDING.resolve(breakpoint)))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(group_gap)
                .when(has_file, |group| {
                    group
                        .child(
                            Button::new(
                                "avatar-upload-save",
                                t("common:save"),
                                ButtonProps {
                                    color: Color::Success.into(),
                                    disabled: saving,
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                let rest = save_rest.clone();
                                let done = save_done.clone();
                                save_state.update(cx, |state, cx| {
                                    state.save(false, size, rest, done, cx)
                                });
                            }),
                        )
                        .child(
                            Button::new(
                                "avatar-upload-skip",
                                t("settings:profile.avatar.upload.skip"),
                                ButtonProps {
                                    color: Color::Neutral.into(),
                                    variant: Variant::Outlined,
                                    disabled: saving,
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                let rest = skip_rest.clone();
                                let done = skip_done.clone();
                                skip_state
                                    .update(cx, |state, cx| state.save(true, size, rest, done, cx));
                            }),
                        )
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(group_gap)
                .when_some(cancel, |group, cancel| {
                    group.child(
                        Button::new(
                            "avatar-upload-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                disabled: saving,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| cancel(window, cx)),
                    )
                })
                .when(has_file, |group| {
                    group.child(
                        Button::new(
                            "avatar-upload-reset",
                            t("settings:profile.avatar.upload.reset"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                disabled: saving,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            reset_state.update(cx, |state, cx| state.reset(cx));
                        }),
                    )
                }),
        );

    let viewport_width = f32::from(window.viewport_size().width);
    let min_width = if breakpoint == Breakpoint::Xs {
        viewport_width * EXTRA_SMALL_MIN_WIDTH_FRACTION
    } else {
        MIN_WIDTH.resolve(breakpoint)
    };
    let content = div()
        .id("avatar-upload-area")
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .items_center()
        .justify_center()
        .when(embedded, |content| {
            content
                .flex_1()
                .h_full()
                .px(theme_spacing(2.0))
                .py(theme_spacing(2.0))
        })
        .when(!embedded, |content| {
            content
                .px(px(AREA_PADDING_X.resolve(breakpoint)))
                .py(px(AREA_PADDING_Y.resolve(breakpoint)))
        })
        .child(area);
    let Some(on_close) = props.on_close else {
        return div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(content)
            .child(bar)
            .into_any_element();
    };
    Modal::new(
        "avatar-upload",
        on_close,
        paper(
            PaperProps {
                elevation: MODAL_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .min_w(px(min_width))
        .max_w(px(MODAL_MAX_WIDTH))
        .min_h(px(MODAL_MIN_HEIGHT))
        .rounded(px(MODAL_RADIUS))
        .child(content)
        .child(bar),
    )
    .into_any_element()
}
