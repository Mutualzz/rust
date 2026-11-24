use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::avatar::AvatarEditorMethod;
use mutualzz_protocol::User;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, theme_spacing};

use crate::components::avatar::avatar_editor::avatar_defaults_studio::{
    AvatarDefaultsStudioProps, avatar_defaults_studio,
};
use crate::components::avatar::avatar_editor::avatar_draw_studio::{
    AvatarDrawStudioProps, avatar_draw_studio,
};
pub use crate::components::avatar::avatar_editor::avatar_editor_rail::MethodChange;
use crate::components::avatar::avatar_editor::avatar_editor_rail::avatar_editor_rail;
use crate::components::avatar::avatar_editor::avatar_previous_studio::{
    AvatarPreviousStudioProps, avatar_previous_studio,
};
use crate::components::avatar::avatar_editor::avatar_upload_studio::{
    AvatarUploadStudioProps, avatar_upload_studio,
};
use crate::components::avatar::avatar_preview_panel::avatar_preview_panel;
use crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved;
use crate::components::button;
use crate::components::window_title_bar::PageTitleBar;
use crate::routes::authenticated::ChatView;

pub type OpenAvatarStudio = MethodChange;

pub fn avatar_editor_title_bar(
    chat: Entity<ChatView>,
    removing: bool,
    has_avatar: bool,
) -> PageTitleBar {
    let back_chat = chat.clone();
    let done_chat = chat.clone();
    let remove_chat = chat;
    let default_props = button::default_props();
    PageTitleBar {
        center_extra: None,
        title: t("settings:account.editAvatar").into(),
        back_label: t("settings:profile.close").into(),
        back_danger: false,
        on_back: Rc::new(move |window, cx| {
            back_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
        }),
        end: vec![
            Button::new(
                "avatar-studio-done",
                t("settings:profile.done"),
                ButtonProps {
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    ..default_props
                },
            )
            .on_click(move |_event, window, cx| {
                done_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
            })
            .into_any_element(),
            Button::new(
                "avatar-studio-remove",
                t("settings:profile.remove"),
                ButtonProps {
                    color: Color::Danger.into(),
                    size: SizeValue::Size(Size::Sm),
                    disabled: removing || !has_avatar,
                    ..default_props
                },
            )
            .on_click(move |_event, _window, cx| {
                remove_chat.update(cx, |chat, cx| chat.remove_avatar(cx));
            })
            .into_any_element(),
        ],
    }
}

pub struct AvatarEditorProps {
    pub method: AvatarEditorMethod,
    pub account: User,
    pub status: String,
    pub rest: RestClient,
    pub on_method_change: MethodChange,
    pub on_previous_removed: PreviousAvatarRemoved,
}

pub fn avatar_editor_page(
    props: AvatarEditorProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let studio = match props.method {
        AvatarEditorMethod::Upload => avatar_upload_studio(
            AvatarUploadStudioProps {
                rest: props.rest.clone(),
                account: props.account.clone(),
            },
            window,
            cx,
        ),
        AvatarEditorMethod::Draw => avatar_draw_studio(
            AvatarDrawStudioProps {
                rest: props.rest.clone(),
            },
            window,
            cx,
        ),
        AvatarEditorMethod::Avatars => avatar_defaults_studio(
            AvatarDefaultsStudioProps {
                rest: props.rest.clone(),
            },
            window,
            cx,
        ),
        AvatarEditorMethod::Previous => avatar_previous_studio(
            AvatarPreviousStudioProps {
                rest: props.rest.clone(),
                account: props.account.clone(),
                on_previous_removed: props.on_previous_removed.clone(),
            },
            window,
            cx,
        ),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_row()
                .size_full()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .gap(theme_spacing(1.0))
                .p(theme_spacing(1.0))
                .child(avatar_editor_rail(props.method, props.on_method_change, cx))
                .child(studio)
                .child(avatar_preview_panel(
                    &props.account,
                    &props.status,
                    &props.rest,
                    cx,
                )),
        )
        .into_any_element()
}
