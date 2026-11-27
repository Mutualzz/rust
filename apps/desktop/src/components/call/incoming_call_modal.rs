use std::rc::Rc;

use gpui::{App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, Modal, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SizeValue, SurfaceRole, TypographyLevel, Variant, dynamic_elevation,
    theme_spacing,
};

use crate::components::call::ringing_avatar::{RingingAvatarProps, ringing_avatar};
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 340.0;
const MODAL_RADIUS: f32 = 16.0;
const AVATAR_SIZE: f32 = 112.0;
const ACTION_SIZE: f32 = 56.0;
const ACTION_ICON_SIZE: f32 = 26.0;

pub type CallAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct IncomingCallProps<'a> {
    pub initiator: Option<&'a User>,
    pub rest: &'a RestClient,
    pub on_accept: CallAction,
    pub on_decline: CallAction,
}

fn action(
    id: &'static str,
    icon: IconName,
    color: Color,
    label: String,
    on_click: CallAction,
    cx: &App,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.0))
        .child(
            IconButton::new(
                id,
                Icon::new(icon).weight(Weight::Fill),
                IconButtonProps {
                    variant: Variant::Solid,
                    color: ButtonColor::from(color),
                    size: SizeValue::Pixels(ACTION_ICON_SIZE),
                    ..IconButtonProps::default()
                },
            )
            .fixed_size(px(ACTION_SIZE))
            .on_click(move |_event, window, cx| on_click(window, cx)),
        )
        .child(
            div()
                .typography(TypographyLevel::LabelSm)
                .text_color(cx.theme().typography.colors.secondary)
                .child(label),
        )
}

pub fn incoming_call_modal(
    props: IncomingCallProps<'_>,
    window: &mut Window,
    cx: &mut App,
) -> Modal {
    let theme = cx.theme().clone();
    let name: SharedString = props
        .initiator
        .map(|user| user.display_name().to_owned())
        .unwrap_or_else(|| t("chat:deletedUser"))
        .into();
    let avatar = ringing_avatar(
        RingingAvatarProps {
            id: "incoming-call-avatar",
            user: props.initiator,
            size: AVATAR_SIZE,
            pulsing: true,
            dimmed: Some(true),
        },
        props.rest,
        window,
        cx,
    );
    let content = paper(
        PaperProps {
            elevation: paper::embossed(6, 3),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .items_center()
    .gap(theme_spacing(2.5))
    .px(theme_spacing(5.0))
    .pt(theme_spacing(4.0))
    .pb(theme_spacing(4.0))
    .rounded(px(MODAL_RADIUS))
    .w(px(MODAL_WIDTH))
    .bg(dynamic_elevation(
        theme.colors.surface.solid(),
        paper::embossed(5, 3),
    ))
    .child(avatar)
    .child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme_spacing(0.5))
            .child(
                div()
                    .typography(TypographyLevel::TitleLg)
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.typography.colors.primary)
                    .text_center()
                    .child(name),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .text_color(theme.typography.colors.secondary)
                    .child(t("chat:call.incoming")),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_start()
            .justify_center()
            .gap(theme_spacing(5.0))
            .pt(theme_spacing(1.0))
            .child(action(
                "incoming-call-decline",
                IconName::PhoneSlash,
                Color::Danger,
                t("chat:call.decline"),
                props.on_decline,
                cx,
            ))
            .child(action(
                "incoming-call-accept",
                IconName::Phone,
                Color::Success,
                t("chat:call.accept"),
                props.on_accept,
                cx,
            )),
    );
    Modal::new("incoming-call", Rc::new(|_window, _cx| {}), content)
        .show_close_button(false)
        .disable_backdrop_click(true)
        .disable_escape_key_down(true)
}
