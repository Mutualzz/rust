use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, FontWeight, SharedString, div, prelude::*, px,
    relative,
};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_undecorated;
use crate::main_process::overlay::{TOAST_EXIT_DURATION, run_action};
use crate::overlay::types::{OverlayAction, OverlayToast};

const AVATAR_SIZE: f32 = 40.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 2;
const BODY_LINE_CLAMP: usize = 3;
const AUTHOR_MAX_WIDTH: f32 = 0.6;
const ENTER_DURATION: Duration = Duration::from_millis(250);
const SLIDE_DISTANCE: f32 = 8.0;
const START_SCALE: f32 = 0.98;

pub fn overlay_toast_card(toast: &OverlayToast, rest: &RestClient, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let channel_id = toast.channel_id.clone();
    let message_id = toast.message_id.clone();
    let leaving = toast.leaving;

    let title = div()
        .flex()
        .flex_row()
        .items_baseline()
        .min_w_0()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex_none()
                .max_w(relative(AUTHOR_MAX_WIDTH))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .typography(TypographyLevel::LabelSm)
                .font_weight(FontWeight::BOLD)
                .child(toast.author_name.clone()),
        )
        .children(toast.location.clone().map(|location| {
            div()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .typography(TypographyLevel::LabelXs)
                .text_color(text_colors.muted)
                .child(location)
        }));

    let open_link = message_id.map(|message_id| {
        div().flex().flex_row().mt(theme_spacing(0.5)).child(
            div()
                .id(SharedString::from(format!(
                    "overlay-toast-open-{}",
                    toast.id
                )))
                .cursor_pointer()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.accent)
                .hover(|link| link.underline())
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
    });

    let card = paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: CARD_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(2.0))
    .flex_row()
    .items_start()
    .gap(theme_spacing(1.75))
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
            .gap(theme_spacing(0.5))
            .child(title)
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .line_clamp(BODY_LINE_CLAMP)
                    .child(toast.body.clone()),
            )
            .children(open_link),
    );

    let card = div().relative().child(card);
    if mutualzz_ui::reduced_motion() {
        return card.into_any_element();
    }
    let phase = if leaving { "leaving" } else { "entering" };
    let duration = if leaving {
        TOAST_EXIT_DURATION
    } else {
        ENTER_DURATION
    };
    card.with_animation(
        SharedString::from(format!("overlay-toast-{phase}-{}", toast.id)),
        Animation::new(duration).with_easing(gpui::css_ease),
        move |card, delta| {
            let shown = if leaving { 1.0 - delta } else { delta };
            card.opacity(shown)
                .top(px(-SLIDE_DISTANCE * (1.0 - shown)))
                .scale(START_SCALE + (1.0 - START_SCALE) * shown)
        },
    )
    .into_any_element()
}
