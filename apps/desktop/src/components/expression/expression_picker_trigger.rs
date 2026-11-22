use mutualzz_i18n::t;
use std::time::{Duration, Instant};

use gpui::{
    Context, Entity, EventEmitter, Focusable, Point, SharedString, Subscription, Window, anchored,
    deferred, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::Expression;
use mutualzz_ui::{IconButton, InputState, Tooltip};
use mutualzz_ui_core::theme_spacing;

use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::icon_button;
use crate::components::tooltip;
use crate::components::trigger_bounds::{TriggerBounds, track_trigger_bounds, trigger_bounds};
use crate::utils::emojis::composer_shortcode;

const PICKER_LEFT_OFFSET: f32 = 350.0;
const PICKER_SIZE: f32 = 500.0;
const PICKER_MARGIN: f32 = 8.0;
const PICKER_PRIORITY: usize = 2;
const PICKER_REOPEN_GUARD: Duration = Duration::from_millis(200);
const KLIPY_GIF_PREFIX: &str = "https://klipy.com/gifs/";

pub enum ExpressionPickerTriggerEvent {
    Gif(String),
    Sticker(Expression),
    ToggleFavoriteGif(String),
}

struct OpenPicker {
    position: Point<gpui::Pixels>,
    picker: Entity<EmojiPicker>,
    _subscription: Subscription,
}

pub struct ExpressionPickerTrigger {
    id: SharedString,
    input: Entity<InputState>,
    rest: RestClient,
    client_state: Entity<mutualzz_client::ClientState>,
    picker: Option<OpenPicker>,
    closed_at: Option<Instant>,
    trigger_bounds: [TriggerBounds; 3],
}

impl EventEmitter<ExpressionPickerTriggerEvent> for ExpressionPickerTrigger {}

impl ExpressionPickerTrigger {
    pub fn new(
        id: impl Into<SharedString>,
        input: Entity<InputState>,
        rest: RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
    ) -> Self {
        Self {
            id: id.into(),
            input,
            rest,
            client_state,
            picker: None,
            closed_at: None,
            trigger_bounds: [trigger_bounds(), trigger_bounds(), trigger_bounds()],
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.picker.take().is_some() {
            self.closed_at = Some(Instant::now());
            cx.notify();
        }
    }

    fn toggle(
        &mut self,
        tab: PickerTab,
        trigger: Option<gpui::Bounds<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recently_closed = self
            .closed_at
            .is_some_and(|closed_at| closed_at.elapsed() < PICKER_REOPEN_GUARD);
        if self.picker.is_some() || recently_closed {
            self.close(cx);
            return;
        }
        let Some(trigger) = trigger else {
            return;
        };
        let viewport = window.viewport_size();
        let trigger_left = f32::from(trigger.left());
        let trigger_top = f32::from(trigger.top());
        let trigger_bottom = f32::from(trigger.bottom());
        let mut top = trigger_top - PICKER_SIZE - PICKER_MARGIN;
        let mut left = trigger_left - PICKER_LEFT_OFFSET;
        if top < PICKER_MARGIN {
            top = trigger_bottom + PICKER_MARGIN;
        }
        if left + PICKER_SIZE > f32::from(viewport.width) - PICKER_MARGIN {
            left = f32::from(viewport.width) - PICKER_SIZE - PICKER_MARGIN;
        }
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let custom_channel = crate::routes::authenticated::custom_emoji_context(cx)
            .and_then(|(_, _, channel)| channel);
        let picker = cx.new(|cx| {
            EmojiPicker::new(tab, window, cx)
                .with_custom_emojis(rest.clone(), client_state.clone(), custom_channel, cx)
                .with_media(rest, client_state, cx)
        });
        let subscription = cx.subscribe_in(
            &picker,
            window,
            |trigger, _picker, event: &EmojiPickerEvent, window, cx| match event {
                EmojiPickerEvent::Selected { emoji, tone } => {
                    if let Some(shortcode) = composer_shortcode(emoji, *tone) {
                        trigger.input.update(cx, |input, cx| {
                            input.insert_text(&shortcode, window, cx);
                        });
                    }
                    window.focus(&trigger.input.focus_handle(cx), cx);
                    trigger.close(cx);
                }
                EmojiPickerEvent::SelectedCustom(expression) => {
                    let token = if expression.animated {
                        format!("<a:{}:{}>", expression.name, expression.id)
                    } else {
                        format!("<:{}:{}>", expression.name, expression.id)
                    };
                    trigger.input.update(cx, |input, cx| {
                        input.insert_text(&token, window, cx);
                    });
                    window.focus(&trigger.input.focus_handle(cx), cx);
                    trigger.close(cx);
                }
                EmojiPickerEvent::Gif(gif) => {
                    let send_url = if gif.url.contains("klipy.com") {
                        format!("{KLIPY_GIF_PREFIX}{}", gif.slug)
                    } else {
                        gif.url.clone()
                    };
                    trigger.close(cx);
                    cx.emit(ExpressionPickerTriggerEvent::Gif(send_url));
                }
                EmojiPickerEvent::ToggleFavoriteGif(entry) => {
                    cx.emit(ExpressionPickerTriggerEvent::ToggleFavoriteGif(
                        entry.clone(),
                    ));
                }
                EmojiPickerEvent::Sticker(sticker) => {
                    cx.emit(ExpressionPickerTriggerEvent::Sticker(sticker.clone()));
                    trigger.close(cx);
                }
                EmojiPickerEvent::Dismissed => trigger.close(cx),
            },
        );
        self.picker = Some(OpenPicker {
            position: gpui::point(px(left), px(top)),
            picker,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn button(
        &self,
        suffix: &str,
        label: &str,
        icon: IconName,
        tab: PickerTab,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let bounds = self.trigger_bounds[picker_tab_index(tab)].clone();
        let click_bounds = bounds.clone();
        let button = Tooltip::new(
            SharedString::from(format!("{}-{suffix}-tooltip", self.id)),
            tooltip::props(label),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("{}-{suffix}", self.id)),
                Icon::new(icon).weight(Weight::Fill),
                icon_button::default_props(cx),
            )
            .on_click(cx.listener(
                move |trigger, _event: &gpui::ClickEvent, window, cx| {
                    trigger.toggle(tab, click_bounds.get(), window, cx);
                },
            )),
        );
        track_trigger_bounds(&bounds, button).into_any_element()
    }
}

fn picker_tab_index(tab: PickerTab) -> usize {
    match tab {
        PickerTab::Emoji => 0,
        PickerTab::Gifs => 1,
        PickerTab::Stickers => 2,
    }
}

impl Render for ExpressionPickerTrigger {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = self.picker.as_ref().map(|open| {
            deferred(
                anchored().position(open.position).child(
                    div()
                        .relative()
                        .on_mouse_down_out(cx.listener(|trigger, _event, _window, cx| {
                            trigger.close(cx);
                        }))
                        .child(open.picker.clone())
                        .child(mutualzz_ui::occluder()),
                ),
            )
            .with_priority(PICKER_PRIORITY)
        });
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .self_center()
            .gap(theme_spacing(0.75))
            .child(self.button(
                "sticker-picker",
                &t("chat:composer.stickerPicker"),
                IconName::Sticker,
                PickerTab::Stickers,
                cx,
            ))
            .child(self.button(
                "gif-picker",
                &t("chat:composer.gifPicker"),
                IconName::Gif,
                PickerTab::Gifs,
                cx,
            ))
            .child(self.button(
                "emoji-picker",
                &t("chat:composer.emojiPicker"),
                IconName::Smiley,
                PickerTab::Emoji,
                cx,
            ))
            .children(picker)
    }
}
