use std::rc::Rc;

use gpui::{AnyElement, App, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue};

use crate::components::avatar::avatar_editor::avatar_default_color_controls::avatar_default_color_controls;
use crate::components::avatar::avatar_editor::avatar_default_grid::avatar_default_grid;
use crate::components::avatar::avatar_editor::avatar_editor_workspace::{
    AvatarEditorWorkspaceProps, avatar_canvas_area, avatar_editor_workspace,
};
use crate::components::avatar::use_default_avatar::use_default_avatar;
use crate::components::modals::modal_form::FormDone;

pub struct AvatarDefaultsStudioProps {
    pub rest: RestClient,
}

pub fn avatar_defaults_studio(
    props: AvatarDefaultsStudioProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = use_default_avatar("avatar-defaults-studio-state", window, cx);
    let (selected, saving) = {
        let snapshot = state.read(cx);
        (snapshot.selected_type.is_some(), snapshot.saving)
    };
    let save_state = state.clone();
    let save_rest = props.rest.clone();
    let on_saved: FormDone = Rc::new(|_cx| {});
    let save = Button::new(
        "avatar-defaults-studio-save",
        t("common:save"),
        ButtonProps {
            color: Color::Success.into(),
            size: SizeValue::Size(Size::Sm),
            loading: saving,
            disabled: !selected,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, cx| {
        let rest = save_rest.clone();
        let on_saved = on_saved.clone();
        save_state.update(cx, |state, cx| state.save(rest, on_saved, cx));
    })
    .into_any_element();
    let grid = avatar_default_grid(&state, &props.rest, cx);
    avatar_editor_workspace(
        AvatarEditorWorkspaceProps {
            title: t("settings:profile.methodAvatars").into(),
            toolbar: vec![avatar_default_color_controls(&state, true, cx)],
            actions: vec![save],
            canvas: avatar_canvas_area("avatar-defaults-studio-canvas", grid),
        },
        cx,
    )
}
