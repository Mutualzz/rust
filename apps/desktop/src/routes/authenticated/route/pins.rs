use mutualzz_i18n::t;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, FontWeight, Window, anchored, deferred, div, point, prelude::*, px,
    rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_protocol::Message;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    Color, ColorValue, SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing,
};

use super::ChatView;
use crate::stores::query_client;

const PINS_QUERY: &str = "channel-pins";
const PANEL_WIDTH: f32 = 432.0;
const PANEL_MAX_HEIGHT: f32 = 640.0;
const PANEL_MAX_HEIGHT_FRACTION: f32 = 0.7;
const PANEL_ELEVATION: u8 = 8;
const PANEL_RADIUS: f32 = 4.0;
const PANEL_OFFSET: f32 = 10.0;
const VIEWPORT_MARGIN: f32 = 16.0;
const HEADER_ICON_SIZE: f32 = 18.0;
const HEADER_BORDER: u32 = 0xFFFF_FF0F;
const EMPTY_ICON_SIZE: f32 = 28.0;
const EMPTY_ICON_OPACITY: f32 = 0.4;
const POPOVER_PRIORITY: usize = 3;
const REOPEN_GUARD: Duration = Duration::from_millis(250);

fn pins_key(channel_id: &str) -> QueryKey {
    QueryKey::new([PINS_QUERY, channel_id])
}

pub fn ensure_channel_pins(rest: &RestClient, channel_id: &str, cx: &mut App) {
    let rest = rest.clone();
    let fetch_channel_id = channel_id.to_owned();
    query_client::ensure(
        &pins_key(channel_id),
        QueryOptions {
            stale_time: Duration::ZERO,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let channel_id = fetch_channel_id.clone();
            async move { rest.channel_pins(&channel_id).await }
        },
        cx,
    );
}

pub fn invalidate_channel_pins(channel_id: &str, cx: &mut App) {
    query_client::invalidate(&[PINS_QUERY, channel_id], cx);
}

impl ChatView {
    pub(crate) fn toggle_pins(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if self.pins_channel_id.is_some() {
            self.close_pins(cx);
            return;
        }
        if self
            .pins_closed_at
            .is_some_and(|closed_at| closed_at.elapsed() < REOPEN_GUARD)
        {
            return;
        }
        ensure_channel_pins(&self.rest, &channel_id, cx);
        self.pins_channel_id = Some(channel_id);
        cx.notify();
    }

    fn close_pins(&mut self, cx: &mut Context<Self>) {
        if self.pins_channel_id.take().is_some() {
            self.pins_closed_at = Some(Instant::now());
            cx.notify();
        }
    }

    pub(super) fn pins_popover(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let channel_id = self.pins_channel_id.clone()?;
        if self.selected_channel_id.as_deref() != Some(channel_id.as_str()) {
            self.pins_channel_id = None;
            return None;
        }
        let trigger = self.pins_trigger_bounds.get()?;
        let viewport = window.viewport_size();
        let width = PANEL_WIDTH.min(f32::from(viewport.width) - VIEWPORT_MARGIN);
        let max_height =
            (f32::from(viewport.height) * PANEL_MAX_HEIGHT_FRACTION).min(PANEL_MAX_HEIGHT);
        let mut pins: Vec<Message> = query_client::data::<Vec<Message>>(&pins_key(&channel_id), cx)
            .cloned()
            .unwrap_or_default();
        pins.reverse();
        let muted = cx.theme().typography.colors.muted;
        let body = if pins.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px(theme_spacing(3.0))
                .py(theme_spacing(5.0))
                .child(
                    icon_slot(
                        EMPTY_ICON_SIZE,
                        Icon::new(IconName::PushPin).weight(Weight::Fill),
                    )
                    .opacity(EMPTY_ICON_OPACITY),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .text_center()
                        .pt(theme_spacing(1.0))
                        .child(t("chat:pins.empty")),
                )
                .into_any_element()
        } else {
            let messages: Vec<&Message> = pins.iter().collect();
            let handlers = self.preview_handlers(&messages, cx);
            let cards: Vec<AnyElement> = pins
                .iter()
                .map(|message| {
                    self.pinned_card(
                        &format!("channel-pin-{}", message.id),
                        &channel_id,
                        message,
                        &handlers,
                        window,
                        cx,
                    )
                })
                .collect();
            div()
                .id("channel-pins-list")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .pb(theme_spacing(0.5))
                .children(cards)
                .into_any_element()
        };
        let close_outside = cx.weak_entity();
        let close_escape = cx.weak_entity();
        let content = mutualzz_ui::paper(
            PaperProps {
                color: ColorValue::Theme(Color::Primary),
                variant: PaperVariant::Elevation,
                elevation: PANEL_ELEVATION,
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)),
                ..PaperProps::default()
            },
            cx,
        )
        .id("channel-pins-popover")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .occlude()
        .flex_col()
        .w(px(width))
        .max_h(px(max_height))
        .rounded(px(PANEL_RADIUS))
        .overflow_hidden()
        .on_mouse_down_out(move |_event, _window, cx| {
            let _ = close_outside.update(cx, |chat, cx| chat.close_pins(cx));
        })
        .on_key_down(move |event: &gpui::KeyDownEvent, _window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                let _ = close_escape.update(cx, |chat, cx| chat.close_pins(cx));
            }
        })
        .child(mutualzz_ui::occluder())
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(theme_spacing(0.75))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.75))
                .border_b_1()
                .border_color(rgba(HEADER_BORDER))
                .child(icon_slot(
                    HEADER_ICON_SIZE,
                    Icon::new(IconName::PushPin).weight(Weight::Fill),
                ))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .child(t("chat:header.pins")),
                ),
        )
        .child(body);
        let center = trigger.center().x;
        Some(
            deferred(
                anchored()
                    .position(point(
                        center - px(width / 2.0),
                        trigger.bottom() + px(PANEL_OFFSET),
                    ))
                    .snap_to_window()
                    .child(content),
            )
            .with_priority(POPOVER_PRIORITY)
            .into_any_element(),
        )
    }
}
