use mutualzz_i18n::t;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, ClipboardItem, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::{ClientState, Invite, RestClient};
use mutualzz_ui::{ActiveTheme, DividerColor, DividerProps, IconButton, IconButtonProps, Tooltip};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyColor, TypographyLevel, Variant, dynamic_elevation,
    theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::components::user::user_avatar::user_avatar;
use crate::fonts::monospace_font;

pub const INVITE_URL_PREFIX: &str = "https://mutualzz.com/invite";
pub const COPIED_RESET: Duration = Duration::from_secs(2);
pub const INVITE_TICK: Duration = Duration::from_secs(1);
const ROW_PADDING: f32 = 16.0;
const AVATAR_SIZE: f32 = 36.0;
const HOVER_ELEVATION: i8 = 5;
const HOVER_ALPHA: u8 = 50;
const DIVIDER_OPACITY: f32 = 0.25;
const COPY_MARGIN_LEFT: f32 = 8.0;
pub const EMPTY_PADDING_Y: f32 = 64.0;

pub type InviteAction = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type InviteHoverAction = Rc<dyn Fn(String, bool, &mut Window, &mut App)>;

pub struct InviteRowProps {
    pub id_prefix: &'static str,
    pub invite: Invite,
    pub channel_name: Option<String>,
    pub last: bool,
    pub hovered: bool,
    pub copied: bool,
    pub monospace_expiry_column: bool,
    pub on_hover: InviteHoverAction,
    pub on_copy: InviteAction,
    pub on_delete: InviteAction,
}

pub fn ensure_space_invites(
    rest: &RestClient,
    client_state: &gpui::Entity<ClientState>,
    space_id: &str,
    cx: &mut App,
) {
    if client_state.read(cx).space_invites.contains_key(space_id) {
        return;
    }
    let rest = rest.clone();
    let fetch_space_id = space_id.to_owned();
    let request = Tokio::spawn_result(cx, async move { rest.space_invites(&fetch_space_id).await });
    let client_state = client_state.clone();
    let space_id = space_id.to_owned();
    cx.spawn(async move |cx| {
        let Ok(invites) = request.await else {
            return;
        };
        cx.update(|cx| {
            client_state.update(cx, |state, cx| {
                state.set_space_invites(&space_id, invites);
                cx.notify();
            })
        });
    })
    .detach();
}

pub fn copy_invite_url(code: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(format!(
        "{INVITE_URL_PREFIX}/{code}"
    )));
}

pub fn delete_invite(rest: &RestClient, space_id: &str, code: String, cx: &mut App) {
    let rest = rest.clone();
    let space_id = space_id.to_owned();
    Tokio::spawn_result(cx, async move {
        rest.delete_space_invite(&space_id, &code).await
    })
    .detach();
}

pub fn format_countdown(expires_at: &str) -> Option<String> {
    let expires_at = chrono::DateTime::parse_from_rfc3339(expires_at).ok()?;
    let remaining = expires_at.with_timezone(&chrono::Utc) - chrono::Utc::now();
    if remaining.num_milliseconds() <= 0 {
        return Some(t("space:invites.expired").to_owned());
    }
    let seconds = remaining.num_seconds();
    let days = seconds / 86_400 % 30;
    let hours = seconds / 3_600 % 24;
    let minutes = seconds / 60 % 60;
    let secs = seconds % 60;
    Some(format!("{days:02}:{hours:02}:{minutes:02}:{secs:02}"))
}

fn muted_divider(cx: &App) -> gpui::Div {
    mutualzz_ui::divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .opacity(DIVIDER_OPACITY)
}

pub fn invite_table_header(cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .items_center()
                .gap(theme_spacing(2.0))
                .px(px(ROW_PADDING))
                .child(div().flex_1().child(t("space:invites.columns.inviter")))
                .child(div().flex_1().child(t("space:invites.columns.inviteCode")))
                .child(div().flex_1().child(t("space:invites.columns.uses")))
                .child(div().flex_1().child(t("space:invites.columns.expires"))),
        )
        .child(muted_divider(cx))
        .into_any_element()
}

pub fn invite_row(
    props: InviteRowProps,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let InviteRowProps {
        id_prefix,
        invite,
        channel_name,
        last,
        hovered,
        copied,
        monospace_expiry_column,
        on_hover,
        on_copy,
        on_delete,
    } = props;
    let theme = cx.theme().clone();
    let hover = with_alpha(
        dynamic_elevation(theme.colors.surface.solid(), HOVER_ELEVATION),
        HOVER_ALPHA,
    );
    let muted = theme.typography.colors.muted;
    let code = invite.code.clone();
    let hover_code = invite.code.clone();
    let copy_code = invite.code.clone();
    let delete_code = invite.code.clone();
    let uses = format!(
        "{}{}",
        invite.uses.unwrap_or_default(),
        match invite.max_uses.unwrap_or_default() {
            0 => String::new(),
            max_uses => format!(" / {max_uses}"),
        }
    );
    let expires = invite
        .expires_at
        .as_deref()
        .and_then(format_countdown)
        .unwrap_or_else(|| "∞".to_owned());
    let channel_name_element = channel_name.map(|channel_name| {
        div()
            .min_w_0()
            .child(crate::components::channel::channel_name::channel_name(
                &format!("{id_prefix}-invite-channel-{code}"),
                &channel_name,
                crate::components::channel::channel_name::ChannelNameLook {
                    level: Some(TypographyLevel::BodyXs),
                    text_color: muted,
                    hash: true,
                },
                window,
                cx,
            ))
    });
    let inviter = invite.inviter.clone().map(|inviter| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(user_avatar(Some(&inviter), rest, AVATAR_SIZE, false, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().child(inviter.display_name().to_owned()))
                    .children(channel_name_element),
            )
    });
    let row = div()
        .id(SharedString::from(format!("{id_prefix}-invite-{code}")))
        .flex()
        .flex_row()
        .flex_1()
        .items_center()
        .gap(theme_spacing(2.0))
        .p(px(ROW_PADDING))
        .when(last, |row| {
            row.rounded_b(px(
                crate::components::settings::settings_card::CARD_INNER_RADIUS,
            ))
        })
        .hover(move |style| style.bg(hover))
        .on_hover(move |hovered: &bool, window, cx| {
            on_hover(hover_code.clone(), *hovered, window, cx)
        })
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .items_center()
                .gap(theme_spacing(2.0))
                .children(inviter),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .items_center()
                .child(div().font_family(monospace_font()).child(code.clone()))
                .child(
                    div().ml(px(COPY_MARGIN_LEFT)).child(
                        Tooltip::new(
                            SharedString::from(format!("{id_prefix}-invite-copy-tooltip-{code}")),
                            crate::components::tooltip::props(if copied {
                                t("space:invites.copiedToClipboard")
                            } else {
                                t("space:invites.copyInviteUrl")
                            }),
                        )
                        .child(
                            IconButton::new(
                                SharedString::from(format!("{id_prefix}-invite-copy-{code}")),
                                Icon::new(IconName::Clipboard).weight(Weight::Fill),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    size: SizeValue::Size(Size::Sm),
                                    padding: px(0.0),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .on_click(move |_event, window, cx| {
                                on_copy(copy_code.clone(), window, cx)
                            }),
                        ),
                    ),
                ),
        )
        .child(div().flex_1().font_family(monospace_font()).child(uses))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .justify_between()
                .when(monospace_expiry_column, |column| {
                    column.font_family(monospace_font())
                })
                .child(div().font_family(monospace_font()).child(expires))
                .when(hovered, |column| {
                    column.child(
                        IconButton::new(
                            SharedString::from(format!("{id_prefix}-invite-delete-{code}")),
                            Icon::new(IconName::Trash).weight(Weight::Fill),
                            IconButtonProps {
                                color: Color::Danger.into(),
                                size: SizeValue::Size(Size::Sm),
                                ..IconButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            on_delete(delete_code.clone(), window, cx)
                        }),
                    )
                }),
        );
    div()
        .flex()
        .flex_col()
        .child(row)
        .when(!last, |column| column.child(muted_divider(cx)))
        .into_any_element()
}

pub fn invites_empty(text: &str, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .justify_center()
        .items_center()
        .py(px(EMPTY_PADDING_Y))
        .child(div().text_center().text_color(muted).child(text.to_owned()))
        .into_any_element()
}
