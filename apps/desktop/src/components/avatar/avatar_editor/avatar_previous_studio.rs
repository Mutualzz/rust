use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel};

use crate::components::avatar::avatar_editor::avatar_editor_workspace::{
    AvatarEditorWorkspaceProps, avatar_canvas_area, avatar_editor_workspace,
};
use crate::components::avatar::avatar_editor::avatar_previous_grid::avatar_previous_grid;
use crate::components::avatar::use_previous_avatar::{PreviousAvatarRemoved, use_previous_avatar};
use crate::components::modals::modal_form::FormDone;

pub struct AvatarPreviousStudioProps {
    pub rest: RestClient,
    pub account: User,
    pub on_previous_removed: PreviousAvatarRemoved,
}

pub fn avatar_previous_studio(
    props: AvatarPreviousStudioProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = use_previous_avatar("avatar-previous-studio-state", window, cx);
    let (selected, saving, deleting) = {
        let snapshot = state.read(cx);
        (
            snapshot.selected.is_some(),
            snapshot.saving,
            snapshot.deleting,
        )
    };
    let hint = div()
        .whitespace_nowrap()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .child(t("settings:profile.avatar.presets.previousAutoSaveHint"))
        .into_any_element();
    let save_state = state.clone();
    let save_rest = props.rest.clone();
    let on_saved: FormDone = Rc::new(|_cx| {});
    let save = Button::new(
        "avatar-previous-studio-save",
        t("common:save"),
        ButtonProps {
            color: Color::Success.into(),
            size: SizeValue::Size(Size::Sm),
            loading: saving,
            disabled: !selected || deleting,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, cx| {
        let rest = save_rest.clone();
        let on_saved = on_saved.clone();
        save_state.update(cx, |state, cx| state.save(rest, on_saved, cx));
    })
    .into_any_element();
    let grid = avatar_previous_grid(
        &state,
        &props.account,
        &props.rest,
        &props.on_previous_removed,
        cx,
    );
    avatar_editor_workspace(
        AvatarEditorWorkspaceProps {
            title: t("settings:profile.methodPrevious").into(),
            toolbar: vec![hint],
            actions: vec![save],
            canvas: avatar_canvas_area("avatar-previous-studio-canvas", grid),
        },
        cx,
    )
}
