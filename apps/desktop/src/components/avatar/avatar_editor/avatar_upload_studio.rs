use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width};

use crate::components::avatar::avatar_editor::avatar_editor_workspace::{
    AvatarEditorWorkspaceProps, avatar_canvas_area, avatar_editor_workspace, avatar_toolbar_divider,
};
use crate::components::avatar::avatar_editor::avatar_upload_canvas::{
    avatar_crop_size, avatar_cropper_props, avatar_upload_canvas,
};
use crate::components::avatar::use_avatar_upload::use_avatar_upload;
use crate::components::image_cropper::{magnifier, rotate_button, zoom_slider};

const ZOOM_SLIDER_WIDTH: f32 = 180.0;

pub struct AvatarUploadStudioProps {
    pub rest: RestClient,
    pub account: User,
}

pub fn avatar_upload_studio(
    props: AvatarUploadStudioProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = use_avatar_upload("avatar-upload-studio-state", window, cx);
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let size = avatar_crop_size(breakpoint);
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let error = snapshot.error.clone();
    let cropper_state = snapshot.cropper.clone();
    let has_file = snapshot.has_file(cx);
    let has_area = cropper_state.read(cx).cropped_area(size).is_some();
    let toolbar_props = avatar_cropper_props(size, !has_file || saving);
    let danger = cx.theme().colors.danger;

    let toolbar = vec![
        magnifier(),
        div()
            .w(px(ZOOM_SLIDER_WIDTH))
            .child(zoom_slider(&cropper_state, &toolbar_props, cx))
            .into_any_element(),
        avatar_toolbar_divider(cx),
        mutualzz_ui::Tooltip::new(
            "avatar-upload-rotate-tooltip",
            crate::components::tooltip::props(t("settings:profile.avatar.upload.rotate")),
        )
        .child(rotate_button(&cropper_state, &toolbar_props, cx))
        .into_any_element(),
    ];

    let mut actions = Vec::new();
    if has_file {
        let on_saved: crate::components::modals::modal_form::FormDone = Rc::new(|_cx| {});
        let small = |color: Color| ButtonProps {
            color: color.into(),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Sm),
            ..ButtonProps::default()
        };
        if let Some(error) = error {
            actions.push(
                div()
                    .whitespace_nowrap()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
                    .into_any_element(),
            );
        }
        let reset_state = state.clone();
        actions.push(
            Button::new(
                "avatar-upload-studio-reset",
                t("settings:profile.avatar.upload.reset"),
                ButtonProps {
                    disabled: saving,
                    ..small(Color::Neutral)
                },
            )
            .on_click(move |_event, _window, cx| {
                reset_state.update(cx, |state, cx| state.reset(cx));
            })
            .into_any_element(),
        );
        let skip_state = state.clone();
        let skip_rest = props.rest.clone();
        let skip_done = on_saved.clone();
        actions.push(
            Button::new(
                "avatar-upload-studio-skip",
                t("settings:profile.avatar.upload.skip"),
                ButtonProps {
                    loading: saving,
                    ..small(Color::Neutral)
                },
            )
            .on_click(move |_event, _window, cx| {
                let rest = skip_rest.clone();
                let done = skip_done.clone();
                skip_state.update(cx, |state, cx| state.save(true, size, rest, done, cx));
            })
            .into_any_element(),
        );
        let save_state = state.clone();
        let save_rest = props.rest.clone();
        actions.push(
            Button::new(
                "avatar-upload-studio-save",
                t("common:save"),
                ButtonProps {
                    loading: saving,
                    disabled: !has_area,
                    ..small(Color::Success)
                },
            )
            .on_click(move |_event, _window, cx| {
                let rest = save_rest.clone();
                let done = on_saved.clone();
                save_state.update(cx, |state, cx| state.save(false, size, rest, done, cx));
            })
            .into_any_element(),
        );
    }

    let canvas = avatar_upload_canvas(&state, &props.account, &props.rest, breakpoint, cx);
    avatar_editor_workspace(
        AvatarEditorWorkspaceProps {
            title: t("settings:profile.methodUpload").into(),
            toolbar,
            actions,
            canvas: avatar_canvas_area("avatar-upload-studio-canvas", canvas),
        },
        cx,
    )
}
