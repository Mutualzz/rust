use mutualzz_i18n::t;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Entity, KeyBinding, Window, actions, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_protocol::{RELATIONSHIP_BLOCKED, RELATIONSHIP_FRIEND, RELATIONSHIP_OUTGOING_REQUEST};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerProps, Input, InputProps, InputState,
    StyledTypography, divider,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::friends::FriendsData;
use crate::stores::query_client;

actions!(add_friend, [SendFriendRequest]);

const KEY_CONTEXT: &str = "AddFriend";
pub(crate) const INVITE_URL_PREFIX: &str = "https://mutualzz.com/invite";
const COPIED_RESET: Duration = Duration::from_secs(2);
const INPUT_PADDING: f32 = 6.0;
const COPY_BUTTON_PADDING: f32 = 4.0;

pub type SendFriendRequestHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "enter",
        SendFriendRequest,
        Some(KEY_CONTEXT),
    )]);
}

pub struct AddFriendState {
    identifier_input: Entity<InputState>,
    invite_input: Entity<InputState>,
    copied: bool,
}

fn friend_invite_key() -> QueryKey {
    QueryKey::new(["friend-invite"])
}

fn request_invite(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure(
        &friend_invite_key(),
        QueryOptions::default(),
        move || {
            let rest = rest.clone();
            async move {
                let invite = match rest.friend_invite().await? {
                    Some(invite) => invite,
                    None => rest.create_friend_invite().await?,
                };
                Ok(format!("{INVITE_URL_PREFIX}/{}", invite.code))
            }
        },
        cx,
    );
}

pub fn add_friend_tab(
    data: &FriendsData,
    on_send: SendFriendRequestHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let invite_rest = data.rest.clone();
    let state = window.use_keyed_state("add-friend-state", cx, move |_window, cx| {
        request_invite(&invite_rest, cx);
        let identifier_input = cx
            .new(|cx| InputState::new(cx).with_placeholder(t("chat:friends.usernamePlaceholder")));
        cx.observe(&identifier_input, |_state, _input, cx| cx.notify())
            .detach();
        AddFriendState {
            identifier_input,
            invite_input: cx.new(|cx| InputState::new(cx).with_read_only(true)),
            copied: false,
        }
    });

    let text_colors = cx.theme().typography.colors;
    let identifier_input = state.read(cx).identifier_input.clone();
    let invite_input = state.read(cx).invite_input.clone();
    let invite_url = query_client::data::<String>(&friend_invite_key(), cx).cloned();
    let invite_loading = query_client::state(&friend_invite_key(), cx).is_loading();
    let copied = state.read(cx).copied;
    let identifier = identifier_input.read(cx).text().trim().to_owned();

    let matching = data.lookups.iter().find(|lookup| {
        lookup.username.as_deref() == Some(identifier.as_str())
            || lookup.other_user_id == identifier
    });
    let matching_type = matching.map(|lookup| lookup.relationship_type);
    let is_blocked = matching_type == Some(RELATIONSHIP_BLOCKED);
    let is_friend = matching_type == Some(RELATIONSHIP_FRIEND);
    let already_sent = matching_type == Some(RELATIONSHIP_OUTGOING_REQUEST);
    let button_label = if is_friend {
        t("chat:friends.alreadyFriends")
    } else if already_sent {
        t("chat:friends.alreadySent")
    } else {
        t("chat:friends.sendRequest")
    };
    let is_disabled = identifier.is_empty() || is_blocked || is_friend || already_sent;

    if let Some(url) = &invite_url
        && invite_input.read(cx).text() != url
    {
        let url = url.clone();
        invite_input.update(cx, |input, cx| input.set_content(url, window, cx));
    }

    let send_identifier = identifier.clone();
    let send_from_button = on_send.clone();
    let send_from_key = on_send;
    let key_identifier = identifier.clone();
    let copy_state = state.clone();

    let description = |text: &str| {
        div()
            .text_color(text_colors.secondary)
            .child(text.to_owned())
    };

    div()
        .key_context(KEY_CONTEXT)
        .on_action(move |_: &SendFriendRequest, window, cx| {
            if !is_disabled {
                send_from_key(key_identifier.clone(), window, cx);
            }
        })
        .flex()
        .flex_col()
        .flex_1()
        .gap(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyLg)
                        .child(t("chat:friends.addTitle")),
                )
                .child(description(&t("chat:friends.addDescription")))
                .child(
                    div().flex().child(
                        Input::new("add-friend-input", &identifier_input, InputProps::default())
                            .padding(px(INPUT_PADDING))
                            .end_decorator(
                                Button::new(
                                    "add-friend-send",
                                    button_label,
                                    ButtonProps {
                                        color: ButtonColor::from(Color::Primary),
                                        disabled: is_disabled,
                                        ..button::default_props()
                                    },
                                )
                                .on_click(
                                    move |_event, window, cx| {
                                        if !is_disabled {
                                            send_from_button(send_identifier.clone(), window, cx);
                                        }
                                    },
                                ),
                            ),
                    ),
                ),
        )
        .child(divider(DividerProps::default(), cx))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyLg)
                        .child(t("chat:friends.friendLinkTitle")),
                )
                .child(description(&t("chat:friends.friendLinkDescription")))
                .when(invite_loading, |section| {
                    section.child(description(&t("chat:friends.creatingLink")))
                })
                .when_some(invite_url, |section, url| {
                    section.child(
                        Input::new(
                            "friend-link-input",
                            &invite_input,
                            InputProps {
                                full_width: true,
                                read_only: true,
                                ..InputProps::default()
                            },
                        )
                        .end_decorator(
                            Button::new(
                                "friend-link-copy",
                                if copied {
                                    t("chat:friends.copied")
                                } else {
                                    t("chat:friends.copy")
                                },
                                ButtonProps {
                                    variant: Variant::Soft,
                                    color: ButtonColor::from(Color::Neutral),
                                    size: SizeValue::Size(Size::Sm),
                                    padding: Some(px(COPY_BUTTON_PADDING)),
                                    disabled: copied,
                                    ..button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Copy))
                            .on_click(move |_event, _window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                                copy_state.update(cx, |state, cx| {
                                    state.copied = true;
                                    cx.notify();
                                });
                                let reset_state = copy_state.clone();
                                cx.spawn(async move |cx| {
                                    cx.background_executor().timer(COPIED_RESET).await;
                                    reset_state.update(cx, |state, cx| {
                                        state.copied = false;
                                        cx.notify();
                                    });
                                })
                                .detach();
                            }),
                        ),
                    )
                }),
        )
        .into_any_element()
}
