use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, IconButton, IconButtonProps, InputColor, InputColorProps, InputNumber,
    InputNumberProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use crate::components::avatar::avatar_editor::avatar_draw_canvas::avatar_draw_canvas;
use crate::components::avatar::avatar_editor::avatar_draw_draft_picker::avatar_draw_draft_picker;
use crate::components::avatar::avatar_editor::avatar_editor_workspace::{
    AvatarEditorWorkspaceProps, avatar_canvas_area, avatar_editor_workspace, avatar_toolbar_divider,
};
use crate::components::avatar::use_avatar_draw::{AvatarDrawState, size_text, use_avatar_draw};
use crate::components::icon_button;
use crate::components::modals::modal_form::FormDone;

const STUDIO_CANVAS_SIZE: f32 = 360.0;
const SIZE_INPUT_WIDTH: f32 = 76.0;
const COLOR_INPUT_WIDTH: f32 = 160.0;

fn with_tooltip(id: &'static str, label: String, child: impl IntoElement) -> AnyElement {
    mutualzz_ui::Tooltip::new(id, crate::components::tooltip::props(label))
        .child(child)
        .into_any_element()
}

fn tool_button(
    id: &'static str,
    label: String,
    icon: Icon,
    props: IconButtonProps,
    state: &Entity<AvatarDrawState>,
    action: impl Fn(&mut AvatarDrawState) + 'static,
) -> AnyElement {
    let click_state = state.clone();
    let aria_label = label.clone();
    with_tooltip(
        id,
        label,
        IconButton::new(SharedString::from(format!("{id}-button")), icon, props)
            .aria_label(aria_label)
            .on_click(move |_event, _window, cx| {
                click_state.update(cx, |state, cx| {
                    action(state);
                    cx.notify();
                });
            }),
    )
}

fn draw_toolbar(state: &Entity<AvatarDrawState>, cx: &App) -> Vec<AnyElement> {
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let eraser_mode = snapshot.eraser_mode;
    let empty_canvas = snapshot.empty_canvas();
    let size_value = size_text(snapshot.size);
    let brush_color = snapshot.brush_color.clone();
    let background_color = snapshot.background_color.clone();
    let base = IconButtonProps {
        size: SizeValue::Size(Size::Sm),
        disabled: saving,
        ..icon_button::default_props(cx)
    };
    let mode_props = |selected: bool| IconButtonProps {
        variant: if selected {
            Variant::Soft
        } else {
            Variant::Plain
        },
        color: if selected {
            Color::Primary.into()
        } else {
            base.color
        },
        ..base
    };
    let size_label = if eraser_mode {
        t("settings:profile.avatar.draw.eraserSize")
    } else {
        t("settings:profile.avatar.draw.brushSize")
    };

    let mut toolbar = vec![
        tool_button(
            "avatar-draw-undo",
            t("settings:profile.avatar.draw.undo"),
            Icon::new(IconName::ArrowUUpLeft),
            base,
            state,
            |state| state.undo(),
        ),
        tool_button(
            "avatar-draw-redo",
            t("settings:profile.avatar.draw.redo"),
            Icon::new(IconName::ArrowUUpRight),
            base,
            state,
            |state| state.redo(),
        ),
        tool_button(
            "avatar-draw-clear",
            t("settings:profile.avatar.draw.clear"),
            Icon::new(IconName::Trash),
            IconButtonProps {
                color: Color::Danger.into(),
                disabled: empty_canvas || saving,
                ..base
            },
            state,
            |state| state.clear(),
        ),
        avatar_toolbar_divider(cx),
        tool_button(
            "avatar-draw-brush",
            t("settings:profile.avatar.draw.brush"),
            Icon::new(IconName::PaintBrush).weight(if eraser_mode {
                Weight::Regular
            } else {
                Weight::Fill
            }),
            mode_props(!eraser_mode),
            state,
            |state| state.set_eraser_mode(false),
        ),
        tool_button(
            "avatar-draw-eraser",
            t("settings:profile.avatar.draw.eraser"),
            Icon::new(IconName::Eraser).weight(if eraser_mode {
                Weight::Fill
            } else {
                Weight::Regular
            }),
            mode_props(eraser_mode),
            state,
            |state| state.set_eraser_mode(true),
        ),
    ];

    let size_state = state.clone();
    toolbar.push(with_tooltip(
        "avatar-draw-size",
        size_label,
        div().w(px(SIZE_INPUT_WIDTH)).child(
            InputNumber::new(
                "avatar-draw-size-input",
                size_value,
                InputNumberProps {
                    size: SizeValue::Size(Size::Sm),
                    disabled: saving,
                    full_width: true,
                    ..InputNumberProps::default()
                },
            )
            .on_change(move |value, _window, cx| {
                let parsed = value.trim().parse::<f64>().unwrap_or(f64::NAN);
                size_state.update(cx, |state, cx| {
                    state.size = parsed;
                    cx.notify();
                });
            }),
        ),
    ));
    toolbar.push(avatar_toolbar_divider(cx));

    let color_props = InputColorProps {
        size: SizeValue::Size(Size::Sm),
        disabled: saving,
        full_width: true,
        show_random: true,
        ..InputColorProps::default()
    };
    if !eraser_mode {
        let brush_state = state.clone();
        toolbar.push(with_tooltip(
            "avatar-draw-brush-color",
            t("settings:profile.avatar.draw.brushColor"),
            div().w(px(COLOR_INPUT_WIDTH)).child(
                InputColor::new("avatar-draw-brush-color-input", brush_color, color_props)
                    .on_change(move |color, _window, cx| {
                        brush_state.update(cx, |state, cx| {
                            state.brush_color = color;
                            cx.notify();
                        });
                    }),
            ),
        ));
    }
    let background_state = state.clone();
    toolbar.push(with_tooltip(
        "avatar-draw-background-color",
        t("settings:profile.avatar.draw.backgroundColor"),
        div().w(px(COLOR_INPUT_WIDTH)).child(
            InputColor::new(
                "avatar-draw-background-color-input",
                background_color,
                color_props,
            )
            .on_change(move |color, _window, cx| {
                background_state.update(cx, |state, cx| {
                    state.background_color = color;
                    cx.notify();
                });
            }),
        ),
    ));
    toolbar.push(avatar_toolbar_divider(cx));
    toolbar.push(avatar_draw_draft_picker(state, true, true, cx));
    toolbar
}

fn draw_actions(state: &Entity<AvatarDrawState>, rest: RestClient, cx: &App) -> Vec<AnyElement> {
    let snapshot = state.read(cx);
    let saving = snapshot.saving;
    let empty_canvas = snapshot.empty_canvas();
    let small = |color: Color| ButtonProps {
        color: color.into(),
        variant: Variant::Solid,
        size: SizeValue::Size(Size::Sm),
        ..ButtonProps::default()
    };
    let draft_state = state.clone();
    let save_state = state.clone();
    let on_saved: FormDone = Rc::new(|_cx| {});
    vec![
        Button::new(
            "avatar-draw-studio-save-draft",
            t("settings:profile.avatar.draw.saveDraft"),
            ButtonProps {
                disabled: empty_canvas || saving,
                ..small(Color::Neutral)
            },
        )
        .on_click(move |_event, _window, cx| {
            draft_state.update(cx, |state, cx| {
                state.save_draft(STUDIO_CANVAS_SIZE, cx);
                cx.notify();
            });
        })
        .into_any_element(),
        Button::new(
            "avatar-draw-studio-save",
            t("common:save"),
            ButtonProps {
                loading: saving,
                disabled: empty_canvas,
                ..small(Color::Success)
            },
        )
        .on_click(move |_event, window, cx| {
            let scale_factor = window.scale_factor();
            let rest = rest.clone();
            let on_saved = on_saved.clone();
            save_state.update(cx, |state, cx| {
                state.save(STUDIO_CANVAS_SIZE, scale_factor, rest, on_saved, cx);
            });
        })
        .into_any_element(),
    ]
}

pub struct AvatarDrawStudioProps {
    pub rest: RestClient,
}

pub fn avatar_draw_studio(
    props: AvatarDrawStudioProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = use_avatar_draw("avatar-draw-studio-state", window, cx);
    let canvas = avatar_draw_canvas(&state, STUDIO_CANVAS_SIZE, window, cx);
    let toolbar = draw_toolbar(&state, cx);
    let actions = draw_actions(&state, props.rest, cx);
    avatar_editor_workspace(
        AvatarEditorWorkspaceProps {
            title: t("settings:profile.methodDraw").into(),
            toolbar,
            actions,
            canvas: avatar_canvas_area("avatar-draw-studio-canvas", canvas),
        },
        cx,
    )
}
