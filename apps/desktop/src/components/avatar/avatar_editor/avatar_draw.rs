use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonGroup, ButtonGroupProps, ButtonProps, Modal, ModalCloseHandler, PaperProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Orientation, Responsive, Size, SizeValue, breakpoint_for_width,
    theme_spacing,
};

use crate::components::avatar::avatar_editor::avatar_draw_canvas::avatar_draw_canvas;
use crate::components::avatar::avatar_editor::avatar_draw_controls::avatar_draw_controls;
use crate::components::avatar::avatar_editor::avatar_draw_draft_picker::avatar_draw_draft_picker;
use crate::components::avatar::use_avatar_draw::use_avatar_draw;
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_CANVAS_SIZE: f32 = 512.0;
const MOBILE_CANVAS_SIZE: f32 = 256.0;
const HORIZONTAL_ACTION_SPACING: f32 = 1.0;
const VERTICAL_ACTION_SPACING: f32 = 10.0;
const MODAL_ELEVATION: i8 = 3;
const MODAL_WIDTH_FRACTION: f32 = 0.6;
const MODAL_DRAFTS_MIN_WIDTH: f32 = 250.0;
const MOBILE_DRAFTS_MIN_WIDTH: f32 = 200.0;
const MODAL_PADDING: Responsive<f32> = Responsive {
    xs: 8.0,
    sm: Some(16.0),
    md: Some(32.0),
    lg: None,
    xl: None,
};
const MODAL_RADIUS: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(24.0),
    md: None,
    lg: None,
    xl: None,
};

pub struct AvatarDrawProps {
    pub rest: RestClient,
    pub on_close: ModalCloseHandler,
    pub on_saved: FormDone,
}

pub fn avatar_draw(props: AvatarDrawProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = use_avatar_draw("avatar-draw-modal-state", window, cx);
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let mobile = matches!(breakpoint, Breakpoint::Xs | Breakpoint::Sm);
    let (empty_canvas, saving) = {
        let snapshot = state.read(cx);
        (snapshot.empty_canvas(), snapshot.saving)
    };
    let orientation = if mobile {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };
    let button_size = if mobile { Size::Sm } else { Size::Md };
    let canvas_size = if mobile {
        MOBILE_CANVAS_SIZE
    } else {
        MODAL_CANVAS_SIZE
    };
    let canvas = avatar_draw_canvas(&state, canvas_size, window, cx);

    let close_state = state.clone();
    let close_modal = props.on_close.clone();
    let on_cancel: ModalCloseHandler = Rc::new(move |window, cx| {
        close_state.update(cx, |state, cx| {
            state.reset();
            cx.notify();
        });
        close_modal(window, cx);
    });

    let button_props = |color: Color, disabled: bool| ButtonProps {
        color: color.into(),
        size: SizeValue::Size(button_size),
        disabled,
        ..ButtonProps::default()
    };
    let clear_state = state.clone();
    let undo_state = state.clone();
    let redo_state = state.clone();
    let save_state = state.clone();
    let draft_state = state.clone();
    let rest = props.rest.clone();
    let on_saved = props.on_saved.clone();
    let actions = ButtonGroup::new(ButtonGroupProps {
        orientation,
        spacing: match orientation {
            Orientation::Horizontal => HORIZONTAL_ACTION_SPACING,
            Orientation::Vertical => VERTICAL_ACTION_SPACING,
        },
        ..ButtonGroupProps::default()
    })
    .item(
        Button::new(
            "avatar-draw-clear",
            t("settings:profile.avatar.draw.clear"),
            button_props(Color::Danger, empty_canvas || saving),
        )
        .on_click(move |_event, _window, cx| {
            clear_state.update(cx, |state, cx| {
                state.clear();
                cx.notify();
            });
        }),
    )
    .item(
        ButtonGroup::new(ButtonGroupProps {
            orientation,
            color: Color::Warning.into(),
            disabled: saving,
            ..ButtonGroupProps::default()
        })
        .item(
            Button::new(
                "avatar-draw-undo",
                t("settings:profile.avatar.draw.undo"),
                button_props(Color::Warning, saving),
            )
            .on_click(move |_event, _window, cx| {
                undo_state.update(cx, |state, cx| {
                    state.undo();
                    cx.notify();
                });
            }),
        )
        .item(
            Button::new(
                "avatar-draw-redo",
                t("settings:profile.avatar.draw.redo"),
                button_props(Color::Warning, saving),
            )
            .on_click(move |_event, _window, cx| {
                redo_state.update(cx, |state, cx| {
                    state.redo();
                    cx.notify();
                });
            }),
        ),
    )
    .item(
        Button::new(
            "avatar-draw-save",
            t("common:save"),
            button_props(Color::Success, empty_canvas || saving),
        )
        .on_click(move |_event, window, cx| {
            let scale_factor = window.scale_factor();
            let rest = rest.clone();
            let on_saved = on_saved.clone();
            save_state.update(cx, |state, cx| {
                state.save(canvas_size, scale_factor, rest, on_saved, cx);
            });
        }),
    )
    .item(
        Button::new(
            "avatar-draw-save-draft",
            t("settings:profile.avatar.draw.saveDraft"),
            button_props(Color::Success, empty_canvas || saving),
        )
        .on_click(move |_event, _window, cx| {
            draft_state.update(cx, |state, cx| {
                state.save_draft(canvas_size, cx);
                cx.notify();
            });
        }),
    )
    .item(
        Button::new(
            "avatar-draw-cancel",
            t("common:cancel"),
            button_props(Color::Danger, false),
        )
        .on_click(move |_event, window, cx| on_cancel(window, cx)),
    );

    let drafts = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .justify_center()
        .items_center()
        .min_w(px(if mobile {
            MOBILE_DRAFTS_MIN_WIDTH
        } else {
            MODAL_DRAFTS_MIN_WIDTH
        }))
        .when(!mobile, |drafts| {
            drafts
                .absolute()
                .left(theme_spacing(5.0))
                .top(theme_spacing(5.0))
        })
        .child(avatar_draw_draft_picker(&state, mobile, false, cx));
    let viewport_width = f32::from(window.viewport_size().width);
    let content = paper(
        PaperProps {
            elevation: MODAL_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .relative()
    .map(|paper| {
        if mobile {
            paper.flex_col()
        } else {
            paper.flex_row()
        }
    })
    .justify_between()
    .items_center()
    .gap(theme_spacing(5.0))
    .w(px(viewport_width * MODAL_WIDTH_FRACTION))
    .p(px(MODAL_PADDING.resolve(breakpoint)))
    .rounded(px(MODAL_RADIUS.resolve(breakpoint)))
    .overflow_hidden()
    .child(drafts)
    .child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .when(mobile, |column| column.w_full())
            .child(avatar_draw_controls(&state, mobile, cx)),
    )
    .child(
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(canvas),
    )
    .child(actions);
    Modal::new("avatar-draw", props.on_close, content).into_any_element()
}
