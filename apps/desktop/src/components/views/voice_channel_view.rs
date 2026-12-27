use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, IconButton, PaperProps, PaperVariant,
    StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::call::stage::CallStageData;
use crate::components::call::stage::stage_view::call_stage;
use crate::components::channel::channel_icon::{
    CHANNEL_ICON_SIZE, ChannelCustomIcon, channel_icon, channel_icon_or_glyph,
};
use crate::components::channel::channel_name::{ChannelNameLook, channel_name};
use crate::components::icon_button;
use crate::components::paper::{self, embossed, paper};

const HEADER_HEIGHT: f32 = 47.2;
const NOTICE_RADIUS: f32 = 8.0;
const JOIN_PADDING: f32 = 12.0;

pub type ViewAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct VoiceViewData {
    pub channel_name: String,
    pub channel_type: ChannelType,
    pub custom_icon: Option<ChannelCustomIcon>,
    pub stage: CallStageData,
    pub self_on_minecraft: bool,
    pub live_event_bar: Option<AnyElement>,
    pub show_chat: bool,
    pub on_join: ViewAction,
    pub on_invite: ViewAction,
    pub on_open_chat: ViewAction,
}

fn header_button(
    id: &'static str,
    label: String,
    icon: IconName,
    on_click: ViewAction,
    cx: &App,
) -> AnyElement {
    Tooltip::new(
        format!("{id}-tooltip"),
        TooltipProps {
            placement: TooltipPlacement::Bottom,
            ..crate::components::tooltip::props(&label)
        },
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Fill),
            icon_button::default_props(cx),
        )
        .aria_label(label)
        .on_click(move |_event, window, cx| on_click(window, cx)),
    )
    .into_any_element()
}

fn header(data: &VoiceViewData, name: AnyElement, cx: &App) -> AnyElement {
    let mut buttons = vec![header_button(
        "voice-invite",
        t("chat:voice.invite"),
        IconName::UserPlus,
        data.on_invite.clone(),
        cx,
    )];
    if !data.show_chat {
        buttons.push(header_button(
            "voice-open-chat",
            t("chat:voice.openChat"),
            IconName::ChatCircle,
            data.on_open_chat.clone(),
            cx,
        ));
    }
    paper(
        PaperProps {
            elevation: embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .shadow_none()
    .border_l_0()
    .border_r_0()
    .border_t_0()
    .flex_row()
    .flex_none()
    .items_center()
    .justify_between()
    .h(px(HEADER_HEIGHT))
    .px(theme_spacing(2.5))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .gap(theme_spacing(1.25))
            .children(channel_icon_or_glyph(
                data.custom_icon.as_ref(),
                channel_icon(data.channel_type),
                CHANNEL_ICON_SIZE,
            ))
            .child(div().font_weight(FontWeight::BOLD).min_w_0().child(name)),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .children(buttons),
    )
    .into_any_element()
}

fn minecraft_notice(cx: &App) -> AnyElement {
    mutualzz_ui::paper(
        PaperProps {
            variant: PaperVariant::Soft,
            color: Color::Neutral.into(),
            ..PaperProps::default()
        },
        cx,
    )
    .flex_row()
    .flex_none()
    .items_center()
    .gap(theme_spacing(1.0))
    .px(theme_spacing(2.0))
    .py(theme_spacing(1.0))
    .mx(theme_spacing(2.0))
    .mt(theme_spacing(2.0))
    .rounded(px(NOTICE_RADIUS))
    .child(crate::components::voice::member_row::voice_minecraft_badge(
        "voice-view-minecraft".to_owned(),
    ))
    .child(
        div()
            .typography(TypographyLevel::LabelSm)
            .text_color(cx.theme().typography.colors.muted)
            .child(t("chat:voice.controls.audioInMinecraft")),
    )
    .into_any_element()
}

fn empty_channel(data: &VoiceViewData, name: AnyElement) -> AnyElement {
    let on_join = data.on_join.clone();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(theme_spacing(2.5))
        .child(div().max_w_full().font_weight(FontWeight::BOLD).child(name))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .child(t("chat:voice.noOneInVoice")),
        )
        .child(
            Button::new(
                "voice-view-join",
                t("chat:voice.joinVoice"),
                ButtonProps {
                    color: ButtonColor::from(Color::Neutral),
                    padding: Some(px(JOIN_PADDING)),
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, window, cx| on_join(window, cx)),
        )
        .into_any_element()
}

pub fn voice_channel_view(
    mut data: VoiceViewData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let primary_text = cx.theme().typography.colors.primary;
    let header_name = channel_name(
        &format!("voice-view-header-name-{}", data.stage.channel_id),
        &data.channel_name,
        ChannelNameLook {
            level: Some(TypographyLevel::LabelSm),
            text_color: primary_text,
            hash: false,
        },
        window,
        cx,
    );
    let content = if data.stage.tiles.is_empty() {
        let empty_name = channel_name(
            &format!("voice-view-empty-name-{}", data.stage.channel_id),
            &data.channel_name,
            ChannelNameLook {
                level: Some(TypographyLevel::H2),
                text_color: primary_text,
                hash: false,
            },
            window,
            cx,
        );
        empty_channel(&data, empty_name)
    } else {
        call_stage(&data.stage, window, cx)
    };
    div()
        .id(gpui::SharedString::from(format!(
            "voice-view-{}",
            data.stage.channel_id
        )))
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .min_w_0()
        .min_h_0()
        .child(header(&data, header_name, cx))
        .children(data.live_event_bar.take())
        .when(data.self_on_minecraft, |view| {
            view.child(minecraft_notice(cx))
        })
        .child(content)
        .into_any_element()
}
