use gpui::{AnyElement, App, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonColor, ButtonProps, PaperProps, PaperVariant};
use mutualzz_ui_core::{Color, theme_spacing};

use super::{CallJoin, CallStageData, chat_click};
use crate::components::paper::{self, embossed, paper};
use crate::routes::authenticated::ChatView;

pub const BAR_RADIUS: f32 = 12.0;

fn join_button(
    id: &'static str,
    label: &str,
    icon: IconName,
    color: Color,
    data: &CallStageData,
    run: impl Fn(&mut ChatView, &str, &mut gpui::Context<ChatView>) + 'static,
) -> Button {
    let channel_id = data.channel_id.clone();
    Button::new(
        id,
        t(label),
        ButtonProps {
            color: ButtonColor::from(color),
            ..crate::components::button::default_props()
        },
    )
    .start_decorator(Icon::new(icon).weight(Weight::Fill))
    .on_click(chat_click(&data.chat, move |chat, _window, cx| {
        run(chat, &channel_id, cx)
    }))
}

pub fn call_join_controls(data: &CallStageData, join: CallJoin, cx: &App) -> AnyElement {
    let buttons = match join {
        CallJoin::Answer => vec![
            join_button(
                "call-decline",
                "chat:call.decline",
                IconName::PhoneSlash,
                Color::Danger,
                data,
                ChatView::decline_call,
            ),
            join_button(
                "call-accept",
                "chat:call.accept",
                IconName::Phone,
                Color::Success,
                data,
                ChatView::accept_call,
            ),
        ],
        CallJoin::JoinCall | CallJoin::JoinVoice => {
            let space_id = data.space_id.clone();
            vec![join_button(
                "call-join",
                if join == CallJoin::JoinVoice {
                    "chat:voice.joinVoice"
                } else {
                    "chat:call.join"
                },
                IconName::Phone,
                Color::Success,
                data,
                move |chat, channel_id, cx| {
                    chat.join_voice(space_id.clone(), channel_id.to_owned(), cx)
                },
            )]
        }
    };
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
    .gap(theme_spacing(1.5))
    .px(theme_spacing(1.5))
    .py(theme_spacing(1.5))
    .rounded(px(BAR_RADIUS))
    .children(buttons)
    .into_any_element()
}
