use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{SpaceBan, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Modal, ModalCloseHandler, PaperProps, StyledTypography,
    Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::space_action_confirm::ConfirmAction;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const MODAL_RADIUS: f32 = 12.0;
const AVATAR_SIZE: f32 = 36.0;

pub struct SpaceMemberUnbanProps {
    pub ban: SpaceBan,
    pub revoking: bool,
    pub on_revoke: ConfirmAction,
    pub on_close: ModalCloseHandler,
}

fn user_block(user: Option<&User>, rest: &RestClient, cx: &App) -> gpui::Div {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.25))
        .child(user_avatar(user, rest, AVATAR_SIZE, false, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .children(
                    user.and_then(|user| user.global_name.clone())
                        .map(|global_name| div().child(global_name)),
                )
                .child(
                    div()
                        .text_color(muted)
                        .child(user.map(|user| user.username.clone()).unwrap_or_default()),
                ),
        )
}

fn banned_at_labels(created_at: &str) -> (String, String) {
    let Ok(created_at) = chrono::DateTime::parse_from_rfc3339(created_at) else {
        return (String::new(), String::new());
    };
    let utc = created_at.with_timezone(&chrono::Utc);
    let relative = mutualzz_client::recent_activity::relative_time_from_now(
        utc.timestamp_millis(),
        chrono::Utc::now().timestamp_millis(),
    );
    (
        relative,
        utc.format("%a, %d %b %Y %H:%M:%S GMT").to_string(),
    )
}

fn detail_column(label: &str, cx: &App) -> gpui::Div {
    let secondary = cx.theme().typography.colors.secondary;
    div().flex().flex_col().gap(theme_spacing(1.25)).child(
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(secondary)
            .child(label.to_owned()),
    )
}

pub fn space_member_unban(
    props: SpaceMemberUnbanProps,
    rest: &RestClient,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let SpaceMemberUnbanProps {
        ban,
        revoking,
        on_revoke,
        on_close,
    } = props;
    let (relative, absolute) = banned_at_labels(&ban.created_at);
    let close = on_close.clone();
    Modal::new(
        SharedString::from(format!("space-ban-{}", ban.user_id)),
        on_close.clone(),
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .gap(theme_spacing(5.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .child(user_block(ban.user.as_ref(), rest, cx).flex_1())
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .justify_between()
                .gap(theme_spacing(10.0))
                .child(
                    detail_column(&t("space:bans.reason"), cx).child(
                        div().typography(TypographyLevel::BodyXs).child(
                            ban.reason
                                .clone()
                                .filter(|reason| !reason.is_empty())
                                .unwrap_or_else(|| t("space:bans.noReason").to_owned()),
                        ),
                    ),
                )
                .child(
                    detail_column(&t("space:bans.bannedBy"), cx).child(user_block(
                        ban.banned_by.as_ref(),
                        rest,
                        cx,
                    )),
                )
                .child(
                    detail_column(&t("space:bans.bannedAt"), cx).child(
                        Tooltip::new(
                            SharedString::from(format!("space-ban-at-{}", ban.user_id)),
                            crate::components::tooltip::props(absolute),
                        )
                        .child(div().typography(TypographyLevel::BodyXs).child(relative)),
                    ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(2.5))
                .child(
                    Button::new(
                        "space-ban-revoke",
                        t("space:actions.revokeBan"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Lg),
                            disabled: revoking,
                            expand: true,
                            variant: Variant::Soft,
                            color: Color::Danger.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| on_revoke(window, cx)),
                )
                .child(
                    Button::new(
                        "space-ban-done",
                        t("settings:profile.done"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Lg),
                            disabled: revoking,
                            expand: true,
                            color: Color::Primary.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| close(window, cx)),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
