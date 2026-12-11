use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::MarkdownRole;
use mutualzz_client::voice::{channel_occupied_at, format_voice_elapsed};
use mutualzz_i18n::t_args;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, DividerOrientation, DividerProps, IconButton, IconButtonProps, PaperProps,
    StyledNumerals, StyledTypography, divider,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use super::MessagePane;
use crate::components::channel::channel_list::{VoiceClock, now_millis};
use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::MarkdownLook;
use crate::components::paper::{self, paper};

const HEADER_MAX_HEIGHT: f32 = 47.2;
const HEADER_ICON_SIZE: f32 = 16.0;
const TOPIC_DIVIDER_MARGIN: f32 = 2.0;

impl MessagePane {
    pub(super) fn voice_chat_header(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.client_state.read(cx);
        let channel = state
            .channels
            .get(&self.channel_id)
            .filter(|channel| channel.channel_type == ChannelType::Voice)?;
        let name = channel.name.clone().unwrap_or_default();
        let topic = channel.topic.clone().filter(|topic| !topic.is_empty());
        let occupied_at = channel_occupied_at(state.voice_states.by_channel(&self.channel_id));
        let elapsed = occupied_at.map(|occupied_at| {
            let clock = window.use_keyed_state("voice-chat-header-clock", cx, |_window, cx| {
                VoiceClock::new(cx)
            });
            clock.read(cx);
            format_voice_elapsed(now_millis() - occupied_at)
        });
        let muted = cx.theme().typography.colors.muted;
        let name_element = self.header_markdown(
            "voice-chat-header-name",
            &name,
            MarkdownLook {
                role: MarkdownRole::Label,
                level: Some(TypographyLevel::LabelSm),
                text_color: cx.theme().typography.colors.primary,
            },
            window,
            cx,
        );
        let topic_element = topic.map(|topic| {
            self.header_markdown(
                "voice-chat-header-topic",
                &topic,
                MarkdownLook {
                    role: MarkdownRole::Channel,
                    level: Some(TypographyLevel::LabelSm),
                    text_color: muted,
                },
                window,
                cx,
            )
        });
        let close_chat = self.chat_view.clone();
        Some(
            paper(
                PaperProps {
                    elevation: paper::embossed(5, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .shadow_none()
            .border_l_0()
            .border_r_0()
            .border_t_0()
            .flex_none()
            .flex_row()
            .items_center()
            .justify_between()
            .p(theme_spacing(2.5))
            .h_full()
            .max_h(px(HEADER_MAX_HEIGHT))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .gap(theme_spacing(1.25))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(HEADER_ICON_SIZE))
                            .child(Icon::new(IconName::ChatCircle).weight(Weight::Bold)),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .min_w_0()
                            .child(name_element),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .items_center()
                            .min_w_0()
                            .when_some(topic_element, |row, topic| {
                                row.child(
                                    divider(
                                        DividerProps {
                                            orientation: DividerOrientation::Vertical,
                                            ..DividerProps::default()
                                        },
                                        cx,
                                    )
                                    .mx(theme_spacing(TOPIC_DIVIDER_MARGIN)),
                                )
                                .child(div().flex_1().min_w_0().child(topic))
                            }),
                    )
                    .children(elapsed.map(|elapsed| {
                        div()
                            .id("voice-chat-elapsed")
                            .flex_none()
                            .typography(TypographyLevel::LabelXs)
                            .text_color(muted)
                            .tabular_numbers()
                            .aria_label(t_args("chat:voice.channelOccupied", &[("time", &elapsed)]))
                            .child(elapsed)
                    })),
            )
            .child(
                IconButton::new(
                    "voice-chat-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(move |_event, _window, cx| {
                    let _ = close_chat.update(cx, |chat, cx| {
                        chat.voice_chat_open = false;
                        cx.notify();
                    });
                }),
            )
            .into_any_element(),
        )
    }
}
