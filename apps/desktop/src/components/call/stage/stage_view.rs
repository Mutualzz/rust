use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Task, Window, anchored, deferred, div, point, prelude::*, px,
};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::theme_spacing;

use super::CallStageData;
use super::call_controls::call_controls;
use super::call_focus::call_focus;
use super::call_grid::call_grid;
use super::call_join_controls::call_join_controls;

const POINTER_IDLE: Duration = Duration::from_millis(2500);
const FULLSCREEN_PRIORITY: usize = 1;
const FULLSCREEN_BAR_BOTTOM: f32 = 16.0;
pub const CONTROLS_FADE: Duration = Duration::from_millis(160);

#[derive(Default)]
struct PointerActivity {
    active: bool,
    fullscreen: bool,
    idle: Option<Task<()>>,
}

impl PointerActivity {
    fn moved(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            self.active = true;
            cx.notify();
        }
        self.idle = Some(cx.spawn(async move |activity, cx| {
            cx.background_executor().timer(POINTER_IDLE).await;
            let _ = activity.update(cx, |activity, cx| {
                activity.left(cx);
                activity.hide_idle_cursor(cx);
            });
        }));
    }

    fn set_fullscreen(&mut self, fullscreen: bool, cx: &App) {
        let entered = fullscreen && !self.fullscreen;
        self.fullscreen = fullscreen;
        if entered {
            self.hide_idle_cursor(cx);
        }
    }

    fn hide_idle_cursor(&self, cx: &App) {
        if self.fullscreen && !self.active {
            cx.hide_cursor_until_mouse_moves();
        }
    }

    fn left(&mut self, cx: &mut Context<Self>) {
        self.idle = None;
        if self.active {
            self.active = false;
            cx.notify();
        }
    }
}

pub fn call_stage(data: &CallStageData, window: &mut Window, cx: &mut App) -> AnyElement {
    let activity = window.use_keyed_state("call-stage-pointer", cx, |_window, _cx| {
        PointerActivity::default()
    });
    let active = activity.read(cx).active;
    let moving = activity.clone();
    let fullscreen = data.fullscreen;
    activity.update(cx, |activity, cx| activity.set_fullscreen(fullscreen, cx));
    let background = cx.theme().colors.background.solid();

    let focused = data
        .focused
        .as_ref()
        .and_then(|focused| data.tiles.iter().find(|tile| tile.tile == *focused));
    let content = match focused {
        Some(focused) => call_focus(data, focused, active, window, cx),
        None => call_grid(data, active, window, cx),
    };
    let controls = match (&data.controls, data.join) {
        (Some(controls), _) => Some(call_controls(controls, &data.chat, window, cx)),
        (None, Some(join)) => Some(call_join_controls(data, join, cx)),
        (None, None) => None,
    };
    let controls = controls.map(|controls| {
        div()
            .flex()
            .flex_row()
            .flex_none()
            .justify_center()
            .map(|row| {
                if fullscreen {
                    row.absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(FULLSCREEN_BAR_BOTTOM))
                } else {
                    row.relative().pt(theme_spacing(2.0))
                }
            })
            .child(
                div()
                    .id("call-stage-controls")
                    .opacity(if active || !fullscreen { 1.0 } else { 0.0 })
                    .hover(|style| style.opacity(1.0))
                    .transition_properties(
                        &[gpui::TransitionProperty::Opacity],
                        CONTROLS_FADE,
                        gpui::css_ease,
                    )
                    .child(controls),
            )
    });

    let stage = div()
        .id("call-stage")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .w_full()
        .min_w_0()
        .min_h_0()
        .p(theme_spacing(2.0))
        .on_mouse_move(move |_event, _window, cx| {
            moving.update(cx, |activity, cx| activity.moved(cx));
        })
        .on_hover(move |hovered, _window, cx| {
            if !hovered {
                activity.update(cx, |activity, cx| activity.left(cx));
            }
        })
        .child(content)
        .children(controls);

    if !fullscreen {
        return stage.into_any_element();
    }

    let viewport = window.viewport_size();
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .child(
            deferred(
                anchored().position(point(px(0.0), px(0.0))).child(
                    div()
                        .id("call-stage-fullscreen")
                        .flex()
                        .w(viewport.width)
                        .h(viewport.height)
                        .bg(background)
                        .occlude()
                        .child(mutualzz_ui::occluder())
                        .child(stage),
                ),
            )
            .with_priority(FULLSCREEN_PRIORITY),
        )
        .into_any_element()
}
