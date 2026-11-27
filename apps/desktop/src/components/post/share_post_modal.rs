use mutualzz_i18n::t;
use std::collections::HashSet;

use gpui::{AnyElement, Context, Entity, EventEmitter, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::{RestClient, generate_snowflake};
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerProps, PaperProps, StyledTypography, divider,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::dm_channel::dm_group_avatar::dm_group_avatar;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::stores::post_store::{self, PostToggle};

const MODAL_WIDTH: f32 = 384.0;
const LIST_MAX_HEIGHT: f32 = 320.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const SMALL_AVATAR_SIZE: f32 = 28.0;
const GROUP_AVATAR_SIZE: f32 = 36.0;

pub struct ShareClosed;

enum ShareTarget {
    Channel(String),
    Friend(String),
}

struct ShareRowData {
    key: String,
    avatar: AnyElement,
    name: String,
    target: ShareTarget,
}

pub struct SharePostModal {
    post_id: String,
    rest: RestClient,
    client_state: Entity<mutualzz_client::ClientState>,
    sent_to: HashSet<String>,
    sending_to: HashSet<String>,
}

impl EventEmitter<ShareClosed> for SharePostModal {}

impl SharePostModal {
    pub fn new(
        post_id: String,
        rest: RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
    ) -> Self {
        Self {
            post_id,
            rest,
            client_state,
            sent_to: HashSet::new(),
            sending_to: HashSet::new(),
        }
    }

    fn send(&mut self, key: String, target: ShareTarget, cx: &mut Context<Self>) {
        if self.sent_to.contains(&key) || self.sending_to.contains(&key) {
            return;
        }
        self.sending_to.insert(key.clone());
        cx.notify();
        let rest = self.rest.clone();
        let post_id = self.post_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let channel_id = match target {
                ShareTarget::Channel(channel_id) => channel_id,
                ShareTarget::Friend(user_id) => rest.open_direct_message(&user_id).await?.id,
            };
            rest.send_shared_post(&channel_id, &post_id, &generate_snowflake())
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.sending_to.remove(&key);
                if result.is_ok() {
                    modal.sent_to.insert(key);
                    let shared =
                        post_store::post(&modal.post_id, cx).is_some_and(|post| post.shared);
                    if !shared {
                        post_store::toggle(&modal.post_id, PostToggle::Share, &modal.rest, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn rows(&self, cx: &Context<Self>) -> (Vec<ShareRowData>, Vec<ShareRowData>) {
        let state = self.client_state.read(cx);
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let mut dm_user_ids: HashSet<String> = HashSet::new();
        let channels: Vec<ShareRowData> = state
            .direct_message_channels()
            .into_iter()
            .map(|channel| {
                let recipients: Vec<User> = channel
                    .recipients
                    .iter()
                    .flatten()
                    .filter(|user| Some(&user.id) != current_user_id.as_ref())
                    .cloned()
                    .collect();
                let is_group = channel.channel_type == ChannelType::GroupDm;
                if !is_group && let Some(recipient) = recipients.first() {
                    dm_user_ids.insert(recipient.id.clone());
                }
                let name = if is_group {
                    channel.name.clone().unwrap_or_else(|| {
                        recipients
                            .iter()
                            .map(|user| user.display_name().to_owned())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                } else {
                    recipients
                        .first()
                        .map(|user| user.display_name().to_owned())
                        .unwrap_or_default()
                };
                let avatar = if is_group {
                    dm_group_avatar(&recipients, GROUP_AVATAR_SIZE, &self.rest, cx)
                } else {
                    user_avatar(recipients.first(), &self.rest, SMALL_AVATAR_SIZE, false, cx)
                        .into_any_element()
                };
                ShareRowData {
                    key: channel.id.clone(),
                    avatar,
                    name,
                    target: ShareTarget::Channel(channel.id.clone()),
                }
            })
            .collect();
        let friends: Vec<ShareRowData> = state
            .friends()
            .into_iter()
            .filter_map(|relationship| state.relationship_user(relationship).cloned())
            .filter(|user| !dm_user_ids.contains(&user.id))
            .map(|user| ShareRowData {
                key: format!("friend:{}", user.id),
                avatar: user_avatar(Some(&user), &self.rest, SMALL_AVATAR_SIZE, false, cx)
                    .into_any_element(),
                name: user.display_name().to_owned(),
                target: ShareTarget::Friend(user.id.clone()),
            })
            .collect();
        (channels, friends)
    }

    fn share_row(&self, row: ShareRowData, cx: &mut Context<Self>) -> AnyElement {
        let sent = self.sent_to.contains(&row.key);
        let sending = self.sending_to.contains(&row.key);
        let key = row.key.clone();
        let target = std::cell::RefCell::new(Some(row.target));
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
                    .child(row.avatar)
                    .child(div().typography(TypographyLevel::BodyMd).child(row.name)),
            )
            .child(
                Button::new(
                    SharedString::from(format!("share-send-{}", row.key)),
                    if sending {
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
                .when(sent, |button| button.content(Icon::new(IconName::Check)))
                .on_click(cx.listener(move |modal, _event, _window, cx| {
                    if let Some(target) = target.borrow_mut().take() {
                        modal.send(key.clone(), target, cx);
                    }
                })),
            )
            .into_any_element()
    }
}

impl Render for SharePostModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (channels, friends) = self.rows(cx);
        let nothing = channels.is_empty() && friends.is_empty();
        let show_divider = !channels.is_empty() && !friends.is_empty();
        let secondary = cx.theme().typography.colors.secondary;
        let channel_rows: Vec<AnyElement> = channels
            .into_iter()
            .map(|row| self.share_row(row, cx))
            .collect();
        let friend_rows: Vec<AnyElement> = friends
            .into_iter()
            .map(|row| self.share_row(row, cx))
            .collect();
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(mutualzz_ui_core::SurfaceRole::Overlay(
                    mutualzz_ui_core::OverlaySurfaceRole::Modal,
                )),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(3.0))
        .p(theme_spacing(3.0))
        .w(px(MODAL_WIDTH))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .child(t("chat:feed.share.title")),
        )
        .child(
            div()
                .id("share-post-list")
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .when(nothing, |list| {
                    list.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(secondary)
                            .child(t("chat:feed.empty.shareTargets")),
                    )
                })
                .children(channel_rows)
                .when(show_divider, |list| {
                    list.child(divider(DividerProps::default(), cx))
                })
                .children(friend_rows),
        )
        .child(
            Button::new(
                "share-post-done",
                t("chat:feed.share.done"),
                ButtonProps {
                    variant: Variant::Soft,
                    full_width: true,
                    ..ButtonProps::default()
                },
            )
            .on_click(cx.listener(|_modal, _event, _window, cx| cx.emit(ShareClosed))),
        )
    }
}
