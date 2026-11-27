use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, Modal, ModalCloseHandler, PaperProps};
use mutualzz_ui_core::{Breakpoint, Color, Responsive, Variant, breakpoint_for_width};

use crate::components::avatar::avatar_editor::avatar_upload_canvas::{
    avatar_crop_size, avatar_cropper_props, avatar_upload_canvas,
};
use crate::components::avatar::use_avatar_upload::use_avatar_upload;
use crate::components::image_cropper::{magnifier, rotate_button, zoom_slider};
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_ELEVATION: i8 = 4;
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

pub struct AvatarUploadProps {
    pub rest: RestClient,
    pub account: User,
    pub on_close: ModalCloseHandler,
    pub on_saved: FormDone,
}

pub fn avatar_upload(props: AvatarUploadProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = use_avatar_upload("avatar-upload-modal-state", window, cx);
    let theme = cx.theme().clone();
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let size = avatar_crop_size(breakpoint);
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let error = snapshot.error.clone();
    let cropper_state = snapshot.cropper.clone();
    let has_file = snapshot.has_file(cx);
    let cropper_props = avatar_cropper_props(size, saving);

    let canvas = avatar_upload_canvas(&state, &props.account, &props.rest, breakpoint, cx);
    let area = div()
        .flex()
        .flex_col()
        .items_center()
        .child(canvas)
        .when(has_file, |area| {
            area.child(
                div()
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
                    .child(rotate_button(&cropper_state, &cropper_props, cx)),
            )
        })
        .children(error.map(|error| {
            div()
                .mt(px(ERROR_MARGIN_TOP))
                .text_color(theme.colors.danger)
                .child(error)
        }));

    let save_state = state.clone();
    let skip_state = state.clone();
    let save_rest = props.rest.clone();
    let skip_rest = props.rest.clone();
    let save_done = props.on_saved.clone();
    let skip_done = props.on_saved.clone();
    let reset_state = state.clone();
    let cancel_state = state.clone();
    let cancel = props.on_close.clone();
    let group_gap = px(BUTTON_GROUP_GAP.resolve(breakpoint));
    let bar = div()
        .flex()
        .flex_row()
        .flex_shrink_0()
        .justify_between()
        .pb(px(BAR_PADDING.resolve(breakpoint)))
        .px(px(BAR_PADDING.resolve(breakpoint)))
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
                                    loading: saving,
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
                                    loading: saving,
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
                .child(
                    Button::new(
                        "avatar-upload-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            disabled: saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        cancel_state.update(cx, |state, cx| state.reset(cx));
                        cancel(window, cx);
                    }),
                )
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
        .px(px(AREA_PADDING_X.resolve(breakpoint)))
        .py(px(AREA_PADDING_Y.resolve(breakpoint)))
        .child(area);
    Modal::new(
        "avatar-upload",
        props.on_close,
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
