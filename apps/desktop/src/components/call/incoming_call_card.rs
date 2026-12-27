use std::time::Duration;

use gpui::{
    Anchor, Animation, AnimationExt, AnyElement, App, FontWeight, SharedString, WeakEntity, Window,
    anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{DisplayNameStyle, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use super::stage::chat_click;
use crate::components::paper::{self, embossed, paper};
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::routes::authenticated::ChatView;

const CARD_TOP: f32 = 88.0;
const CARD_RIGHT: f32 = 16.0;
const CARD_WIDTH: f32 = 300.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_PRIORITY: usize = 3;
const AVATAR_SIZE: f32 = 48.0;
const SLIDE_DISTANCE: f32 = 24.0;
pub const SLIDE_DURATION: Duration = Duration::from_millis(160);

#[derive(Clone)]
pub struct IncomingCallCardData {
    pub channel_id: String,
    pub caller: Option<User>,
    pub group_name: Option<String>,
    pub rest: RestClient,
    pub chat: WeakEntity<ChatView>,
}

fn caller_name_style(caller: Option<&User>) -> Option<&DisplayNameStyle> {
    caller?.display_name_style.as_ref()
}

fn card_button(
    id: &'static str,
    label: String,
    icon: IconName,
    color: Color,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    div().flex_1().child(
        Button::new(
            id,
            label,
            ButtonProps {
                color: ButtonColor::from(color),
                full_width: true,
                ..crate::components::button::default_props()
            },
        )
        .start_decorator(Icon::new(icon).weight(Weight::Fill))
        .on_click(on_click),
    )
}

pub fn incoming_call_card(
    data: IncomingCallCardData,
    leaving: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    let caller_name = data
        .caller
        .as_ref()
        .map(|caller| caller.display_name().to_owned())
        .unwrap_or_else(|| t("chat:deletedUser"));
    let name = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("incoming-call-name-{}", data.channel_id)),
            text: &caller_name,
            user_id: data.caller.as_ref().map(|caller| caller.id.as_str()),
            style: caller_name_style(data.caller.as_ref()),
            fallback_color: None,
        },
        div,
        window,
        cx,
    );
    let incoming = t("chat:call.incoming");
    let subtitle = match &data.group_name {
        Some(group_name) => format!("{incoming} · {group_name}"),
        None => incoming,
    };
    let decline_channel = data.channel_id.clone();
    let accept_channel = data.channel_id.clone();
    let card = paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: embossed(6, 3),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .occlude()
    .flex_col()
    .gap(theme_spacing(3.0))
    .p(theme_spacing(3.0))
    .rounded(px(CARD_RADIUS))
    .w(px(CARD_WIDTH))
    .child(mutualzz_ui::occluder())
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .gap(theme_spacing(2.5))
            .child(user_avatar_without_menu(
                data.caller.as_ref(),
                &data.rest,
                AVATAR_SIZE,
                false,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .name_clip_room(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .truncate()
                            .child(subtitle),
                    ),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(2.0))
            .child(card_button(
                "incoming-call-decline",
                t("chat:call.decline"),
                IconName::PhoneSlash,
                Color::Danger,
                chat_click(&data.chat, move |chat, _window, cx| {
                    chat.decline_call(&decline_channel, cx)
                }),
            ))
            .child(card_button(
                "incoming-call-accept",
                t("chat:call.accept"),
                IconName::Phone,
                Color::Success,
                chat_click(&data.chat, move |chat, window, cx| {
                    chat.open_channel_by_id(&accept_channel, window, cx);
                    chat.accept_call(&accept_channel, cx);
                }),
            )),
    );
    let card = div().relative().child(card);
    let card = if mutualzz_ui::reduced_motion() {
        card.into_any_element()
    } else {
        let phase = if leaving { "leaving" } else { "entering" };
        card.with_animation(
            SharedString::from(format!("incoming-call-{phase}-{}", data.channel_id)),
            Animation::new(SLIDE_DURATION).with_easing(gpui::css_ease),
            move |card, delta| {
                let shown = if leaving { 1.0 - delta } else { delta };
                card.opacity(shown).left(px(SLIDE_DISTANCE * (1.0 - shown)))
            },
        )
        .into_any_element()
    };
    deferred(
        anchored()
            .position(point(
                window.viewport_size().width - px(CARD_RIGHT),
                px(CARD_TOP),
            ))
            .anchor(Anchor::TopRight)
            .child(card),
    )
    .with_priority(CARD_PRIORITY)
    .into_any_element()
}
