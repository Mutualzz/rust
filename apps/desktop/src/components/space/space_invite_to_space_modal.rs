use mutualzz_i18n::{t, t_args, t_count};
use std::collections::HashSet;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::space_flags::active_vanity_code;
use mutualzz_client::{ClientState, Invite, RestClient};
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerProps, Input, InputProps, InputState, InputStateEvent,
    PaperProps, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::channel::channel_name::{ChannelNameInTextLook, channel_name_in_text};
use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::friends::add_friend_tab::INVITE_URL_PREFIX;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_MIN_HEIGHT: f32 = 300.0;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const MODAL_PADDING_INLINE: f32 = 24.0;
const MODAL_PADDING_BLOCK: f32 = 16.0;
const USER_AVATAR_SIZE: f32 = 28.0;
const GROUP_AVATAR_SIZE: f32 = 36.0;
const COPY_RESET: Duration = Duration::from_secs(2);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(12);
const SPACE_INVITE_TYPE: u8 = 0;
const DEFAULT_EXPIRY_INDEX: usize = 5;
const NEVER: &str = "never";
const EXPIRATION_OPTIONS: [(&str, Option<u64>); 7] = [
    ("space:invites.expiry.30minutes", Some(1800)),
    ("space:invites.expiry.1hour", Some(3600)),
    ("space:invites.expiry.6hours", Some(21600)),
    ("space:invites.expiry.12hours", Some(43200)),
    ("space:invites.expiry.1day", Some(86400)),
    ("space:invites.expiry.7days", Some(604800)),
    ("space:invites.expiry.never", None),
];
const MAX_USE_OPTIONS: [(&str, u32); 7] = [
    ("space:invites.maxUses.noLimit", 0),
    ("space:invites.maxUses.1use", 1),
    ("space:invites.maxUses.5uses", 5),
    ("space:invites.maxUses.10uses", 10),
    ("space:invites.maxUses.25uses", 25),
    ("space:invites.maxUses.50uses", 50),
    ("space:invites.maxUses.100uses", 100),
];

pub struct SpaceInviteToSpaceModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    space_name: String,
    channel_id: Option<String>,
    channel_name: Option<String>,
    invite: Option<Invite>,
    loading: bool,
    temporary: bool,
    error: Option<String>,
    editing: bool,
    edit_session_id: Option<String>,
    expires_after: Option<u64>,
    max_uses: u32,
    copied: bool,
    search: Entity<InputState>,
    link: Entity<InputState>,
    sent_to: HashSet<String>,
    sending_to: HashSet<String>,
    _keepalive: Option<Task<()>>,
    _subscription: Subscription,
}

fn expiry_value(expires_after: Option<u64>) -> SharedString {
    expires_after.map_or(SharedString::from(NEVER), |seconds| {
        SharedString::from(seconds.to_string())
    })
}

impl SpaceInviteToSpaceModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        channel_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = client_state.read(cx);
        let space_name = state
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .map(|space| space.name.clone())
            .unwrap_or_else(|| t("chat:unknownSpace").to_owned());
        let landing = channel_id
            .clone()
            .or_else(|| mutualzz_client::navigation::first_navigable_channel(state, &space_id));
        let channel_name = landing
            .as_ref()
            .and_then(|channel_id| state.channels.get(channel_id))
            .and_then(|channel| channel.name.clone());
        let search = cx
            .new(|cx| InputState::new(cx).with_placeholder(t("space:invites.modal.searchFriends")));
        let link = cx.new(|cx| InputState::new(cx).with_read_only(true));
        let subscription = cx.subscribe(&search, |_modal, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        let mut modal = Self {
            rest,
            client_state,
            space_id,
            space_name,
            channel_id: landing,
            channel_name,
            invite: None,
            loading: false,
            temporary: false,
            error: None,
            editing: false,
            edit_session_id: None,
            expires_after: EXPIRATION_OPTIONS[DEFAULT_EXPIRY_INDEX].1,
            max_uses: 0,
            copied: false,
            search,
            link,
            sent_to: HashSet::new(),
            sending_to: HashSet::new(),
            _keepalive: None,
            _subscription: subscription,
        };
        modal.ensure_invite(cx);
        modal
    }

    fn active_vanity_code(&self, cx: &App) -> Option<String> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(active_vanity_code)
            .map(str::to_owned)
    }

    fn shown_vanity_code(&self, cx: &App) -> Option<String> {
        self.active_vanity_code(cx).filter(|_| !self.temporary)
    }

    fn invite_code(&self, cx: &App) -> Option<String> {
        self.shown_vanity_code(cx)
            .or_else(|| self.invite.as_ref().map(|invite| invite.code.clone()))
    }

    fn ensure_invite(&mut self, cx: &mut Context<Self>) {
        if self.shown_vanity_code(cx).is_none()
            && self.invite.is_none()
            && self.error.is_none()
            && !self.loading
        {
            self.create_invite(cx);
        }
    }

    fn toggle_temporary(&mut self, cx: &mut Context<Self>) {
        self.temporary = !self.temporary;
        self.ensure_invite(cx);
        cx.notify();
    }

    fn create_invite(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.create_space_invite(&space_id, channel_id.as_deref())
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.loading = false;
                match result {
                    Ok(invite) => {
                        modal.edit_session_id = invite.edit_session_id.clone();
                        modal.invite = Some(invite);
                    }
                    Err(error) => modal.error = Some(error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn invite_url(&self, cx: &App) -> String {
        format!(
            "{INVITE_URL_PREFIX}/{}",
            self.invite_code(cx).unwrap_or_default()
        )
    }

    fn start_editing(&mut self, cx: &mut Context<Self>) {
        self.editing = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let code = self.invite.as_ref().map(|invite| invite.code.clone());
        let session = self.edit_session_id.clone();
        self._keepalive = code.zip(session).map(|(code, session)| {
            cx.spawn(async move |modal, cx| {
                loop {
                    cx.background_executor().timer(KEEPALIVE_INTERVAL).await;
                    if modal.upgrade().is_none() {
                        break;
                    }
                    let rest = rest.clone();
                    let space_id = space_id.clone();
                    let code = code.clone();
                    let session = session.clone();
                    let request = cx.update(|cx| {
                        Tokio::spawn_result(cx, async move {
                            rest.keep_invite_alive(&space_id, &code, &session).await
                        })
                    });
                    let _ = request.await;
                }
            })
        });
        cx.notify();
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        self.editing = false;
        self.edit_session_id = None;
        self._keepalive = None;
        cx.notify();
    }

    fn save_invite(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.invite.as_ref().map(|invite| invite.code.clone()) else {
            return;
        };
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let max_uses = self.max_uses;
        let expires_after = self.expires_after;
        let session = self.edit_session_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_space_invite(
                &space_id,
                &code,
                max_uses,
                expires_after,
                session.as_deref(),
            )
            .await
        });
        cx.spawn(async move |modal, cx| {
            let Ok(invite) = request.await else {
                return;
            };
            let _ = modal.update(cx, |modal, cx| {
                modal.invite = Some(invite);
                modal.stop_editing(cx);
            });
        })
        .detach();
    }

    fn copy_link(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.invite_url(cx)));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |modal, cx| {
            cx.background_executor().timer(COPY_RESET).await;
            let _ = modal.update(cx, |modal, cx| {
                modal.copied = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn send(&mut self, key: String, target: SendTarget, cx: &mut Context<Self>) {
        let Some(code) = self.invite_code(cx) else {
            return;
        };
        if self.sent_to.contains(&key) || self.sending_to.contains(&key) {
            return;
        }
        self.sending_to.insert(key.clone());
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let (channel_id, opened) = match target {
                SendTarget::Channel(channel_id) => (channel_id, None),
                SendTarget::Friend(user_id) => {
                    let channel = rest.open_direct_message(&user_id).await?;
                    (channel.id.clone(), Some(channel))
                }
            };
            let nonce = mutualzz_client::generate_snowflake();
            rest.send_coded_links(&channel_id, &nonce, &[(SPACE_INVITE_TYPE, &code)])
                .await?;
            Ok(opened)
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.sending_to.remove(&key);
                if let Ok(opened) = result {
                    if let Some(channel) = opened {
                        modal
                            .client_state
                            .update(cx, |state, _cx| state.add_channel(channel));
                    }
                    modal.sent_to.insert(key);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

enum SendTarget {
    Channel(String),
    Friend(String),
}

struct SuggestedRow {
    key: String,
    avatar: AnyElement,
    name: String,
    target: Option<SendTarget>,
}

impl SpaceInviteToSpaceModal {
    fn is_space_member(&self, user_id: &str, cx: &App) -> bool {
        let state = self.client_state.read(cx);
        state
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.members.as_ref())
            .is_some_and(|members| members.iter().any(|member| member.user_id == user_id))
            || state
                .searched_members
                .get(&self.space_id)
                .is_some_and(|members| members.contains_key(user_id))
            || state
                .member_list_windows
                .get(&self.space_id)
                .is_some_and(|window| {
                    window.rows.iter().flatten().any(|row| {
                        matches!(row, mutualzz_client::MemberListRow::Member(member) if member.user_id == user_id)
                    })
                })
    }

    fn suggested_rows(&self, cx: &App) -> (Vec<SuggestedRow>, Vec<SuggestedRow>) {
        let search = self.search.read(cx).text().trim().to_lowercase();
        let matches = |user: &User| {
            search.is_empty()
                || user.display_name().to_lowercase().contains(&search)
                || user.username.to_lowercase().contains(&search)
        };
        let state = self.client_state.read(cx);
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let mut dm_user_ids = HashSet::new();
        let mut channel_rows = Vec::new();
        for channel in state.direct_message_channels() {
            let recipients: Vec<User> = channel
                .recipients
                .iter()
                .flatten()
                .filter(|user| Some(&user.id) != current_user_id.as_ref())
                .cloned()
                .collect();
            if channel.channel_type == ChannelType::Dm {
                let Some(recipient) = recipients.first() else {
                    continue;
                };
                dm_user_ids.insert(recipient.id.clone());
                if self.is_space_member(&recipient.id, cx) || !matches(recipient) {
                    continue;
                }
                channel_rows.push(SuggestedRow {
                    key: channel.id.clone(),
                    avatar: user_avatar(Some(recipient), &self.rest, USER_AVATAR_SIZE, false, cx)
                        .into_any_element(),
                    name: recipient.display_name().to_owned(),
                    target: Some(SendTarget::Channel(channel.id.clone())),
                });
                continue;
            }
            let outside: Vec<&User> = recipients
                .iter()
                .filter(|user| !self.is_space_member(&user.id, cx))
                .collect();
            if outside.is_empty()
                || !(search.is_empty() || outside.iter().any(|user| matches(user)))
            {
                continue;
            }
            channel_rows.push(SuggestedRow {
                key: channel.id.clone(),
                avatar: dm_group_avatar(&recipients, GROUP_AVATAR_SIZE, &self.rest, cx),
                name: channel.name.clone().unwrap_or_else(|| {
                    recipients
                        .iter()
                        .map(User::display_name)
                        .collect::<Vec<_>>()
                        .join(", ")
                }),
                target: Some(SendTarget::Channel(channel.id.clone())),
            });
        }
        let friend_rows = state
            .friends()
            .into_iter()
            .filter_map(|relationship| state.relationship_user(relationship).cloned())
            .filter(|user| !dm_user_ids.contains(&user.id))
            .filter(|user| !self.is_space_member(&user.id, cx))
            .filter(|user| matches(user))
            .map(|user| SuggestedRow {
                key: format!("friend:{}", user.id),
                avatar: user_avatar(Some(&user), &self.rest, USER_AVATAR_SIZE, false, cx)
                    .into_any_element(),
                name: user.display_name().to_owned(),
                target: Some(SendTarget::Friend(user.id.clone())),
            })
            .collect();
        (channel_rows, friend_rows)
    }

    fn send_row(&self, mut row: SuggestedRow, cx: &mut Context<Self>) -> AnyElement {
        let sent = self.sent_to.contains(&row.key);
        let sending = self.sending_to.contains(&row.key);
        let key = row.key.clone();
        let target = row.target.take();
        let button = Button::new(
            SharedString::from(format!("invite-send-{}", row.key)),
            if sent {
                String::new()
            } else if sending {
                t("chat:feed.share.sending")
            } else {
                t("chat:feed.share.send")
            },
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: if sent { Variant::Soft } else { Variant::Solid },
                disabled: sent || sending,
                ..ButtonProps::default()
            },
        )
        .when(sent, |button| {
            button.start_decorator(Icon::new(IconName::Check))
        });
        let target = std::cell::RefCell::new(target);
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(2.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .min_w_0()
                    .child(row.avatar)
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .truncate()
                            .child(row.name),
                    ),
            )
            .child(
                button.on_click(cx.listener(move |modal, _event, _window, cx| {
                    if let Some(target) = target.borrow_mut().take() {
                        modal.send(key.clone(), target, cx);
                    }
                })),
            )
            .into_any_element()
    }

    fn render_editing(&self, cx: &mut Context<Self>) -> AnyElement {
        let expiry_options: Vec<SelectOption> = EXPIRATION_OPTIONS
            .iter()
            .map(|(label_key, value)| SelectOption {
                value: expiry_value(*value),
                label: t(label_key).into(),
                variant: None,
                content: None,
            })
            .collect();
        let use_options: Vec<SelectOption> = MAX_USE_OPTIONS
            .iter()
            .map(|(label_key, value)| SelectOption {
                value: value.to_string().into(),
                label: t(label_key).into(),
                variant: None,
                content: None,
            })
            .collect();
        let expiry_entity = cx.weak_entity();
        let uses_entity = cx.weak_entity();
        let neutral = SelectProps {
            color: ColorValue::Theme(Color::Neutral),
            ..SelectProps::default()
        };
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .w_full()
                    .mt(theme_spacing(2.5))
                    .mb(theme_spacing(4.0))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:invites.modal.editTitle")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(5.0))
                    .py(theme_spacing(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .child(t("space:invites.modal.expireAfter")),
                            )
                            .child(
                                Select::new(
                                    "invite-expire-after",
                                    neutral,
                                    expiry_options,
                                    Some(expiry_value(self.expires_after)),
                                )
                                .on_change(
                                    move |value, _window, cx| {
                                        let _ = expiry_entity.update(cx, |modal, cx| {
                                            modal.expires_after = value.parse().ok();
                                            cx.notify();
                                        });
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .child(t("space:invites.modal.maxUses")),
                            )
                            .child(
                                Select::new(
                                    "invite-max-uses",
                                    neutral,
                                    use_options,
                                    Some(self.max_uses.to_string().into()),
                                )
                                .on_change(
                                    move |value, _window, cx| {
                                        let _ = uses_entity.update(cx, |modal, cx| {
                                            modal.max_uses = value.parse().unwrap_or_default();
                                            cx.notify();
                                        });
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_center()
                            .items_center()
                            .gap(theme_spacing(10.0))
                            .w_full()
                            .child(
                                Button::new(
                                    "invite-edit-cancel",
                                    t("common:cancel"),
                                    ButtonProps {
                                        variant: Variant::Soft,
                                        color: Color::Neutral.into(),
                                        expand: true,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    cx.listener(|modal, _event, _window, cx| {
                                        modal.stop_editing(cx)
                                    }),
                                ),
                            )
                            .child(
                                Button::new(
                                    "invite-edit-save",
                                    t("common:save"),
                                    ButtonProps {
                                        variant: Variant::Solid,
                                        color: Color::Success.into(),
                                        expand: true,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    cx.listener(|modal, _event, _window, cx| modal.save_invite(cx)),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_main(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let muted = theme.typography.colors.muted;
        let secondary = theme.typography.colors.secondary;
        let vanity_code = self.shown_vanity_code(cx);
        let uses_vanity = vanity_code.is_some();
        let has_vanity = self.active_vanity_code(cx).is_some();
        let invite = self.invite.as_ref().filter(|_| !uses_vanity);
        let loading = self.loading && !uses_vanity;
        let error = self.error.clone().filter(|_| !uses_vanity);
        let ready = !loading && error.is_none() && self.invite_code(cx).is_some();
        let channel_name = if uses_vanity {
            let state = self.client_state.read(cx);
            mutualzz_client::navigation::vanity_landing_channel(state, &self.space_id)
                .and_then(|channel_id| state.channels.get(&channel_id))
                .and_then(|channel| channel.name.clone())
        } else {
            self.channel_name.clone()
        };
        let landing_line = match channel_name.filter(|name| !name.is_empty()) {
            Some(name) => channel_name_in_text(
                "invite-to-space-landing",
                |channel| {
                    t_args(
                        "space:invites.modal.landingChannel",
                        &[("channelName", &channel)],
                    )
                },
                &name,
                ChannelNameInTextLook {
                    level: Some(TypographyLevel::BodySm),
                    text_color: theme.typography.colors.primary,
                    bold: false,
                },
                window,
                cx,
            ),
            None => div()
                .typography(TypographyLevel::BodySm)
                .child(t_args(
                    "space:invites.modal.landingChannel",
                    &[("channelName", &t("chat:unknown"))],
                ))
                .into_any_element(),
        };
        let link_text = error.clone().unwrap_or_else(|| self.invite_url(cx));
        if self.link.read(cx).text() != link_text {
            self.link
                .update(cx, |input, cx| input.set_content(link_text, window, cx));
        }
        let suggestions = ready.then(|| {
            let (channel_rows, friend_rows) = self.suggested_rows(cx);
            let has_suggested = !channel_rows.is_empty() || !friend_rows.is_empty();
            let searching = !self.search.read(cx).text().trim().is_empty();
            let show_divider = !channel_rows.is_empty() && !friend_rows.is_empty();
            let channel_elements: Vec<AnyElement> = channel_rows
                .into_iter()
                .map(|row| self.send_row(row, cx))
                .collect();
            let friend_elements: Vec<AnyElement> = friend_rows
                .into_iter()
                .map(|row| self.send_row(row, cx))
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.5))
                .flex_1()
                .min_h_0()
                .child(Input::new(
                    "invite-search",
                    &self.search,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                ))
                .child(
                    div()
                        .id("invite-suggestions")
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.5))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .pr(theme_spacing(0.5))
                        .when(!has_suggested, |list| {
                            list.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(if searching {
                                        t("space:invites.modal.noResults")
                                    } else {
                                        t("space:invites.modal.noFriends")
                                    }),
                            )
                        })
                        .children(channel_elements)
                        .when(show_divider, |list| {
                            list.child(mutualzz_ui::divider(DividerProps::default(), cx))
                        })
                        .children(friend_elements),
                )
        });
        let expires_text = invite
            .and_then(|invite| invite.expires_at.as_deref())
            .and_then(|expires_at| chrono::DateTime::parse_from_rfc3339(expires_at).ok())
            .map(|expires_at| {
                mutualzz_client::recent_activity::relative_time_from_now(
                    expires_at.timestamp_millis(),
                    chrono::Utc::now().timestamp_millis(),
                )
            })
            .unwrap_or_else(|| t("space:invites.modal.expiresNever"));
        let uses_text = invite
            .and_then(|invite| invite.max_uses)
            .filter(|max_uses| *max_uses > 0)
            .map(|max_uses| t_count("space:invites.modal.expiresAfterUses", max_uses as i64, &[]));
        let copy_disabled = !ready || self.copied;
        let info = theme.colors.info;
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(2.5))
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_weight(FontWeight::BOLD)
                            .child(t_args(
                                "space:invites.modal.title",
                                &[("spaceName", &self.space_name)],
                            )),
                    )
                    .child(landing_line),
            )
            .children(suggestions)
            .child(mutualzz_ui::divider(DividerProps::default(), cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(t("space:invites.modal.inviteLink")),
                    )
                    .child(
                        Input::new(
                            "invite-link",
                            &self.link,
                            InputProps {
                                full_width: true,
                                read_only: true,
                                error: error.is_some(),
                                ..InputProps::default()
                            },
                        )
                        .end_decorator(
                            Button::new(
                                "invite-copy",
                                if self.copied {
                                    t("space:invites.copiedToClipboard")
                                } else {
                                    t("space:invites.copyInviteUrl")
                                },
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    color: if error.is_some() {
                                        Color::Danger.into()
                                    } else {
                                        Color::Neutral.into()
                                    },
                                    disabled: copy_disabled,
                                    ..ButtonProps::default()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Copy))
                            .on_click(
                                cx.listener(|modal, _event, _window, cx| modal.copy_link(cx)),
                            ),
                        ),
                    )
                    .when(!loading && error.is_none(), |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .justify_between()
                                .mt(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_baseline()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(t("space:invites.modal.expiresPrefix"))
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyMd)
                                                .child(expires_text),
                                        )
                                        .children(uses_text.map(|uses| {
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .child(uses)
                                        }))
                                        .child("."),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(theme_spacing(2.0))
                                        .when(has_vanity, |links| {
                                            links.child(
                                                div()
                                                    .id("invite-toggle-vanity")
                                                    .typography(TypographyLevel::BodyXs)
                                                    .text_color(info)
                                                    .underline()
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(
                                                        |modal, _event, _window, cx| {
                                                            modal.toggle_temporary(cx)
                                                        },
                                                    ))
                                                    .child(if uses_vanity {
                                                        t("space:invites.modal.createTemporary")
                                                    } else {
                                                        t("space:invites.modal.useVanity")
                                                    }),
                                            )
                                        })
                                        .when(!uses_vanity, |links| {
                                            links.child(
                                                div()
                                                    .id("invite-edit-link")
                                                    .typography(TypographyLevel::BodyXs)
                                                    .text_color(info)
                                                    .underline()
                                                    .when(ready, |link| {
                                                        link.cursor_pointer().on_click(cx.listener(
                                                            |modal, _event, _window, cx| {
                                                                modal.start_editing(cx)
                                                            },
                                                        ))
                                                    })
                                                    .when(!ready, |link| link.opacity(0.5))
                                                    .child(t("space:actions.editInviteLink")),
                                            )
                                        }),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
}

impl Render for SpaceInviteToSpaceModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_width = f32::from(viewport.width);
        let width = if viewport_width >= 1200.0 {
            500.0
        } else if viewport_width >= 900.0 {
            420.0
        } else if viewport_width >= 600.0 {
            340.0
        } else {
            viewport_width * 0.9
        };
        let editing = self.editing;
        let body = if editing {
            self.render_editing(cx)
        } else {
            self.render_main(window, cx)
        };
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .items_center()
        .when(editing, |card| card.justify_center())
        .w(px(width))
        .min_h(px(MODAL_MIN_HEIGHT))
        .max_h(px(f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION))
        .px(px(MODAL_PADDING_INLINE))
        .py(px(MODAL_PADDING_BLOCK))
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(body)
    }
}
