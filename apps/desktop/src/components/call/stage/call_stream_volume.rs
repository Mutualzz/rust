use gpui::{AnyElement, App, SharedString, WeakEntity, div, prelude::*, px, rems};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::MAX_USER_VOICE_VOLUME;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, Popover, PopoverPlacement, PopoverProps, Slider,
    SliderProps, StyledNumerals, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, TypographyLevel, theme_spacing};

use super::chat_click;
use crate::components::icon_button;
use crate::components::paper::embossed;
use crate::routes::authenticated::ChatView;
use crate::stores::voice_store::VoiceStore;

const PANEL_WIDTH_REMS: f32 = 14.0;
const VALUE_MIN_WIDTH: f32 = 36.0;

pub fn call_stream_volume(user_id: &str, chat: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let mixes = &cx.global::<VoiceStore>().screen_mixes;
    let muted = mixes.is_muted(user_id);
    let volume = mixes.volume(user_id);
    let label = t("chat:voice.controls.streamVolume");
    let icon = || {
        Icon::new(if muted {
            IconName::SpeakerSlash
        } else {
            IconName::SpeakerHigh
        })
        .weight(Weight::Fill)
    };
    let button_props = || IconButtonProps {
        size: SizeValue::Size(Size::Sm),
        ..icon_button::default_props(cx)
    };
    let mute_user = user_id.to_owned();
    let change_chat = chat.clone();
    let change_user = user_id.to_owned();
    let commit_chat = chat.clone();
    let commit_user = user_id.to_owned();

    Popover::new(
        SharedString::from(format!("call-stream-volume-{user_id}")),
        PopoverProps {
            placement: Some(PopoverPlacement::Bottom),
            elevation: embossed(5, 2),
            padding: theme_spacing(2.5),
            ..PopoverProps::default()
        },
    )
    .trigger(
        Tooltip::new(
            SharedString::from(format!("call-stream-volume-{user_id}-tooltip")),
            crate::components::tooltip::props(&label),
        )
        .child(
            IconButton::new(
                SharedString::from(format!("call-stream-volume-{user_id}-trigger")),
                icon(),
                button_props(),
            )
            .aria_label(label),
        ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .w(rems(PANEL_WIDTH_REMS))
            .gap(theme_spacing(2.0))
            .child(
                IconButton::new(
                    SharedString::from(format!("call-stream-mute-{user_id}")),
                    icon(),
                    button_props(),
                )
                .aria_label(t("chat:voice.controls.muteStream"))
                .on_click(chat_click(chat, move |chat, _window, cx| {
                    chat.toggle_screen_stream_muted(&mute_user, cx);
                    chat.notify_call_stage(cx);
                })),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(
                        SharedString::from(format!("call-stream-slider-{user_id}")),
                        SliderProps {
                            color: ColorValue::Theme(Color::Neutral),
                            max: MAX_USER_VOICE_VOLUME as f32,
                            disabled: muted,
                            ..SliderProps::default()
                        },
                        volume as f32,
                    )
                    .on_change(move |value, _window, cx| {
                        let _ = change_chat.update(cx, |chat, cx| {
                            chat.set_screen_stream_volume(&change_user, value, false, cx);
                            chat.notify_call_stage(cx);
                        });
                    })
                    .on_change_committed(move |value, _window, cx| {
                        let _ = commit_chat.update(cx, |chat, cx| {
                            chat.set_screen_stream_volume(&commit_user, value, true, cx)
                        });
                    }),
                ),
            )
            .child(
                div()
                    .min_w(px(VALUE_MIN_WIDTH))
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().typography.colors.muted)
                    .text_right()
                    .tabular_numbers()
                    .child(format!("{volume}%")),
            ),
    )
    .into_any_element()
}
