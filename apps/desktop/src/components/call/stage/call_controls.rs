use gpui::{AnyElement, App, Hsla, WeakEntity, Window, div, prelude::*, px, svg};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::{VoiceConnectionStatus, format_voice_elapsed};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, PaperProps, PaperVariant,
    StyledNumerals, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::call_join_controls::BAR_RADIUS;
use super::{CallControlsData, chat_click};
use crate::components::call::camera_menu_button::camera_menu_button;
use crate::components::channel::channel_list::{VoiceClock, now_millis};
use crate::components::icon_button;
use crate::components::paper::{self, embossed, paper};
use crate::components::voice::headphones_off_icon;
use crate::routes::authenticated::ChatView;

const ELAPSED_MIN_WIDTH: f32 = 48.0;
const CONTROL_ICON_SIZE: f32 = 24.0;

enum ControlIcon {
    Phosphor(IconName),
    HeadphonesOff,
    HangUp,
}

struct Control {
    id: &'static str,
    label: String,
    icon: ControlIcon,
    color: Option<Color>,
    solid: bool,
    disabled: bool,
}

impl Control {
    fn new(id: &'static str, label: &str, icon: ControlIcon) -> Self {
        Self {
            id,
            label: t(label),
            icon,
            color: None,
            solid: false,
            disabled: false,
        }
    }

    fn color(mut self, active: bool, color: Color) -> Self {
        self.color = active.then_some(color);
        self
    }

    fn render(
        self,
        chat: &WeakEntity<ChatView>,
        run: impl Fn(&mut ChatView, &mut gpui::Context<ChatView>) + 'static,
        cx: &App,
    ) -> AnyElement {
        let defaults = icon_button::default_props(cx);
        let props = IconButtonProps {
            size: SizeValue::Size(Size::Lg),
            variant: match (self.solid, self.color) {
                (true, _) => Variant::Solid,
                (false, Some(_)) => Variant::Soft,
                (false, None) => Variant::Plain,
            },
            color: self.color.map_or(defaults.color, ButtonColor::from),
            disabled: self.disabled,
            ..defaults
        };
        let icon_color: Hsla = match self.color {
            _ if self.solid => gpui::white(),
            Some(Color::Danger) => cx.theme().colors.danger,
            _ => cx.theme().typography.colors.primary,
        };
        let button = match self.icon {
            ControlIcon::Phosphor(name) => {
                IconButton::new(self.id, Icon::new(name).weight(Weight::Fill), props)
            }
            ControlIcon::HeadphonesOff => IconButton::with_content(
                self.id,
                headphones_off_icon(CONTROL_ICON_SIZE, icon_color),
                props,
            ),
            ControlIcon::HangUp => IconButton::with_content(
                self.id,
                svg()
                    .path(crate::assets::VOICE_PHONE_HANGUP_ICON)
                    .size(px(CONTROL_ICON_SIZE))
                    .text_color(icon_color),
                props,
            ),
        };
        Tooltip::new(
            format!("{}-tooltip", self.id),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..crate::components::tooltip::props(&self.label)
            },
        )
        .child(
            button
                .aria_label(self.label)
                .on_click(chat_click(chat, move |chat, _window, cx| run(chat, cx))),
        )
        .into_any_element()
    }
}

pub fn call_controls(
    data: &CallControlsData,
    chat: &WeakEntity<ChatView>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let connected = data.status == VoiceConnectionStatus::Connected;
    let elapsed = data
        .joined_at
        .filter(|_joined_at| connected)
        .map(|joined_at| {
            let clock = window
                .use_keyed_state("call-controls-clock", cx, |_window, cx| VoiceClock::new(cx));
            clock.read(cx);
            format_voice_elapsed(now_millis() - joined_at)
        })
        .unwrap_or_else(|| "0:00".to_owned());

    let mute_label = if data.space_muted {
        "chat:voice.controls.spaceMuted"
    } else if data.muted {
        "chat:voice.controls.unmute"
    } else {
        "chat:voice.controls.mute"
    };
    let deafen_label = if data.space_deafened {
        "chat:voice.controls.spaceDeafened"
    } else if data.deafened {
        "chat:voice.controls.undeafen"
    } else {
        "chat:voice.controls.deafen"
    };
    let mut buttons = vec![
        Control::new(
            "call-mute",
            mute_label,
            ControlIcon::Phosphor(if data.muted {
                IconName::MicrophoneSlash
            } else {
                IconName::Microphone
            }),
        )
        .color(data.muted, Color::Danger)
        .render(chat, |chat, cx| chat.toggle_voice_mute(cx), cx),
        Control::new(
            "call-deafen",
            deafen_label,
            if data.deafened {
                ControlIcon::HeadphonesOff
            } else {
                ControlIcon::Phosphor(IconName::Headphones)
            },
        )
        .color(data.deafened, Color::Danger)
        .render(chat, |chat, cx| chat.toggle_voice_deafen(cx), cx),
    ];
    let camera = Control::new(
        "call-camera",
        if data.camera_on {
            "chat:voice.controls.disableCamera"
        } else {
            "chat:voice.controls.enableCamera"
        },
        ControlIcon::Phosphor(if data.camera_on {
            IconName::VideoCamera
        } else {
            IconName::VideoCameraSlash
        }),
    )
    .color(data.camera_on, Color::Success)
    .render(chat, |chat, cx| chat.toggle_camera(cx), cx);
    buttons.push(
        div()
            .flex()
            .flex_row()
            .items_center()
            .child(camera)
            .children(camera_menu_button(
                "call-camera-menu",
                Variant::Plain,
                ChatView::camera_menu_opener(chat.clone()),
                cx,
            ))
            .into_any_element(),
    );
    let mut share = Control::new(
        "call-screen-share",
        if data.sharing {
            "chat:voice.controls.stopSharing"
        } else {
            "chat:voice.controls.shareScreen"
        },
        ControlIcon::Phosphor(IconName::MonitorArrowUp),
    )
    .color(data.sharing, Color::Success);
    share.disabled = !connected;
    buttons.push(share.render(chat, |chat, cx| chat.toggle_screen_share(cx), cx));
    if data.sharing && data.stream_supports_audio {
        buttons.push(
            Control::new(
                "call-stream-audio",
                if data.stream_audio_on {
                    "chat:voice.controls.muteStreamAudio"
                } else {
                    "chat:voice.controls.unmuteStreamAudio"
                },
                ControlIcon::Phosphor(if data.stream_audio_on {
                    IconName::SpeakerHigh
                } else {
                    IconName::SpeakerSlash
                }),
            )
            .color(data.stream_audio_on, Color::Success)
            .render(chat, |chat, cx| chat.toggle_screen_share_audio(cx), cx),
        );
    }
    buttons.push(super::soundboard_picker::soundboard_picker(
        super::soundboard_picker::SoundboardPlacement::Call,
        !connected || data.deafened,
        &data.soundboard,
        window,
        cx,
    ));
    let mut hang_up = Control::new(
        "call-hang-up",
        "chat:voice.connection.disconnect",
        ControlIcon::HangUp,
    )
    .color(true, Color::Danger);
    hang_up.solid = true;
    buttons.push(hang_up.render(chat, |chat, cx| chat.leave_voice(cx), cx));

    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.0))
    .px(theme_spacing(1.5))
    .py(theme_spacing(1.0))
    .rounded(px(BAR_RADIUS))
    .child(
        div()
            .min_w(px(ELAPSED_MIN_WIDTH))
            .typography(TypographyLevel::LabelSm)
            .text_color(cx.theme().typography.colors.secondary)
            .text_center()
            .tabular_numbers()
            .child(elapsed),
    )
    .children(buttons)
    .into_any_element()
}
