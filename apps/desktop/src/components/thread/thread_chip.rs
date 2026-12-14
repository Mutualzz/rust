use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::ClientState;
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::Message;
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};

const CHIP_RADIUS: f32 = 8.0;
const CHIP_MAX_WIDTH: f32 = 480.0;
const CHIP_ELEVATION: i8 = 1;
const CHIP_ELEVATION_EMBOSSED: i8 = 3;
const THREAD_ICON_SIZE: f32 = 18.0;
const CARET_SIZE: f32 = 16.0;

pub fn thread_chip(
    message: &Message,
    client_state: &Entity<ClientState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let state = client_state.read(cx);
    let live_thread = state.thread_for_starter_message(&message.id);
    let summary = message.thread.as_ref();
    let thread_id = live_thread
        .map(|thread| thread.id.clone())
        .or_else(|| summary.map(|summary| summary.id.clone()))?;
    let name = live_thread
        .and_then(|thread| thread.name.clone())
        .or_else(|| summary.and_then(|summary| summary.name.clone()))
        .unwrap_or_default();
    let message_count = live_thread
        .and_then(|thread| thread.thread.as_ref())
        .map(|metadata| metadata.message_count)
        .or_else(|| summary.map(|summary| summary.message_count))
        .unwrap_or(0);
    let muted = cx.theme().typography.colors.muted;
    let focus = super::keyboard_focus(&format!("thread-chip-{}", message.id), window, cx);
    let key_thread_id = thread_id.clone();
    Some(
        paper(
            PaperProps {
                elevation: paper::embossed(CHIP_ELEVATION_EMBOSSED, CHIP_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .id(SharedString::from(format!("thread-chip-{}", message.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(t("chat:threads.open"))
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.5))
        .rounded(px(CHIP_RADIUS))
        .px(theme_spacing(2.0))
        .py(theme_spacing(1.25))
        .my(theme_spacing(0.5))
        .max_w(px(CHIP_MAX_WIDTH))
        .relative()
        .cursor_pointer()
        .track_focus(&focus.handle)
        .on_click(move |_event, window, cx| {
            crate::routes::authenticated::open_thread_panel(thread_id.clone(), window, cx);
        })
        .on_key_down(move |event, window, cx| {
            if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                return;
            }
            cx.stop_propagation();
            crate::routes::authenticated::open_thread_panel(key_thread_id.clone(), window, cx);
        })
        .when(focus.ring_visible, |chip| {
            chip.child(super::focus_ring(px(CHIP_RADIUS), cx))
        })
        .child(icon_slot(
            THREAD_ICON_SIZE,
            Icon::new(IconName::ChatsCircle).weight(Weight::Fill),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::BOLD)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t_count(
                            "chat:threads.messages",
                            i64::from(message_count),
                            &[],
                        )),
                ),
        )
        .child(icon_slot(
            CARET_SIZE,
            Icon::new(IconName::CaretRight).weight(Weight::Bold),
        ))
        .into_any_element(),
    )
}
