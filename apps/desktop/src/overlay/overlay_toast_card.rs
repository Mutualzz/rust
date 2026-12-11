use gpui::{AnyElement, App, BoxShadow, SharedString, div, point, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, darken, dynamic_elevation, lighten, theme_spacing};

use crate::components::user::user_avatar::user_avatar_undecorated;
use crate::main_process::overlay::run_action;
use crate::overlay::types::{OverlayAction, OverlayToast};

const AVATAR_SIZE: f32 = 48.0;
const CARD_MIN_HEIGHT: f32 = 64.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const BORDER_LIGHTEN_RATIO: f32 = 0.35;
const SHADOW_DARKEN_RATIO: f32 = 0.7;
const SHADOW_OFFSET_Y: f32 = 10.0;
const SHADOW_BLUR: f32 = 30.0;

pub fn overlay_toast_card(toast: &OverlayToast, rest: &RestClient, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    let background = dynamic_elevation(theme.colors.surface.solid(), CARD_ELEVATION);
    let border_color = lighten(theme.colors.neutral, BORDER_LIGHTEN_RATIO);
    let shadow = BoxShadow {
        color: darken(theme.colors.primary, SHADOW_DARKEN_RATIO),
        offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
        blur_radius: px(SHADOW_BLUR),
        spread_radius: px(0.0),
        inset: false,
    };
    let channel_id = toast.channel_id.clone();
    let message_id = toast.message_id.clone();

    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.25))
        .p(theme_spacing(3.5))
        .min_h(px(CARD_MIN_HEIGHT))
        .rounded(px(CARD_RADIUS))
        .bg(background)
        .border_1()
        .border_color(border_color)
        .shadow(vec![shadow])
        .text_color(text_colors.primary)
        .overflow_hidden()
        .child(div().flex_none().child(user_avatar_undecorated(
            toast.author.as_ref(),
            rest,
            AVATAR_SIZE,
            toast.member_avatar.as_deref(),
            cx,
        )))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .typography(TypographyLevel::LabelSm)
                        .child(toast.author_name.clone()),
                )
                .child(
                    div()
                        .mt(theme_spacing(1.5))
                        .typography(TypographyLevel::BodySm)
                        .child(toast.body.clone()),
                )
                .children(message_id.map(|message_id| {
                    div().flex().flex_row().mt(theme_spacing(2.0)).child(
                        div()
                            .id(SharedString::from(format!(
                                "overlay-toast-open-{}",
                                toast.id
                            )))
                            .cursor_pointer()
                            .text_color(text_colors.accent)
                            .underline()
                            .child(t("chat:toast.openChannel"))
                            .on_click(move |_event, _window, cx| {
                                run_action(
                                    OverlayAction::OpenMessage {
                                        channel_id: channel_id.clone(),
                                        message_id: message_id.clone(),
                                    },
                                    cx,
                                );
                            }),
                    )
                })),
        )
        .into_any_element()
}
