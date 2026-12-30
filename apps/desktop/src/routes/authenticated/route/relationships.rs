use super::*;
use crate::stores::query_client;
use mutualzz_i18n::t;

impl ChatView {
    pub(super) fn open_dm_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::components::dm_channel::dm_channel_create::{
            DmChannelCreate, DmChannelCreateEvent,
        };
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| DmChannelCreate::new(rest, client_state, cx));
        let subscription = cx.subscribe_in(
            &modal,
            window,
            |chat, _modal, event: &DmChannelCreateEvent, window, cx| {
                if let DmChannelCreateEvent::Opened(channel_id, channel) = event {
                    if let Some(channel) = channel.clone() {
                        chat.state
                            .update(cx, |state, _cx| state.add_channel(*channel));
                    }
                    chat.open_channel_by_id(channel_id, window, cx);
                }
                chat.dm_create = None;
                cx.notify();
            },
        );
        self.dm_create = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn dm_create_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (modal, _subscription) = self.dm_create.as_ref()?;
        let close = cx.weak_entity();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("dm-create-modal"),
                Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |chat, cx| {
                        chat.dm_create = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }

    pub(super) fn open_friends(&mut self, cx: &mut Context<Self>) {
        self.friends_open = true;
        self.selected_channel_id = None;
        self.stash_open_channel(cx);
        cx.notify();
    }

    pub(super) fn fetch_missing_users(&mut self, user_ids: Vec<String>, cx: &mut Context<Self>) {
        for user_id in user_ids {
            let rest = self.rest.clone();
            let request =
                Tokio::spawn_result(cx, async move { rest.user_by_identifier(&user_id).await });
            cx.spawn(async move |chat, cx| {
                let Ok(Some(user)) = request.await else {
                    return;
                };
                let _ = chat.update(cx, |chat, cx| {
                    chat.state
                        .update(cx, |state, _cx| state.add_users(vec![user]));
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(super) fn friends_data(&self, cx: &App) -> FriendsData {
        let state = self.state.read(cx);
        let entries = |relationships: Vec<&Relationship>| -> Vec<FriendEntry> {
            relationships
                .into_iter()
                .filter_map(|relationship| {
                    let user = state.relationship_user(relationship)?.clone();
                    Some(FriendEntry {
                        status: state.presence_status_for_user(&user.id).to_owned(),
                        summary: summarize(state.presences.get(&user.id), false, &self.rest, cx),
                        user,
                        relationship_type: relationship.relationship_type,
                    })
                })
                .collect()
        };
        let lookups = state
            .relationships
            .iter()
            .filter_map(|relationship| {
                let other_user_id = state.relationship_other_user_id(relationship)?.to_owned();
                Some(RelationshipLookup {
                    username: state
                        .users
                        .get(&other_user_id)
                        .map(|user| user.username.clone()),
                    other_user_id,
                    relationship_type: relationship.relationship_type,
                })
            })
            .collect();
        FriendsData {
            lookups,
            online: entries(state.online_friends()),
            all: entries(state.friends()),
            incoming: entries(state.incoming_requests()),
            outgoing: entries(state.outgoing_requests()),
            rest: self.rest.clone(),
        }
    }

    pub(super) fn handle_friend_action(
        &mut self,
        action: FriendAction,
        user_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        if action == FriendAction::Message {
            if let Some(channel_id) = self
                .state
                .read(cx)
                .direct_message_channel_with(&user_id)
                .map(|channel| channel.id.clone())
            {
                self.open_channel_by_id(&channel_id, window, cx);
                return;
            }
            let request =
                Tokio::spawn_result(cx, async move { rest.open_direct_message(&user_id).await });
            cx.spawn_in(window, async move |chat, cx| {
                let Ok(channel) = request.await else {
                    return;
                };
                let _ = chat.update_in(cx, |chat, window, cx| {
                    let channel_id = channel.id.clone();
                    chat.state
                        .update(cx, |state, _cx| state.add_channel(channel));
                    chat.open_channel_by_id(&channel_id, window, cx);
                });
            })
            .detach();
            return;
        }
        let request = Tokio::spawn_result(cx, async move {
            match action {
                FriendAction::Accept => rest.accept_friend_request(&user_id).await,
                FriendAction::Decline => rest.decline_friend_request(&user_id).await,
                FriendAction::Cancel => rest.cancel_friend_request(&user_id).await,
                FriendAction::Message => Ok(()),
            }
        });
        cx.spawn(async move |_chat, _cx| {
            let _ = request.await;
        })
        .detach();
    }

    pub(super) fn send_friend_request(&mut self, identifier: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            Ok(rest.send_friend_request(&identifier).await)
        });
        cx.spawn(async move |chat, cx| {
            let Ok(Err(error)) = request.await else {
                return;
            };
            let message = match error {
                FriendRequestError::UnknownUsername => t("chat:friends.unknownUsername"),
                FriendRequestError::Other(message) => message,
            };
            let _ = chat.update(cx, |chat, cx| {
                chat.toast_host
                    .update(cx, |host, cx| host.show_error(message, cx));
            });
        })
        .detach();
    }

    pub(crate) fn accept_friend_invite(
        &mut self,
        code: String,
        on_done: FriendInviteDone,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.accept_friend_invite(&code).await });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                let succeeded = match result {
                    Ok(relationship) => {
                        chat.state
                            .update(cx, |state, _cx| state.upsert_relationship(relationship));
                        true
                    }
                    Err(error) => {
                        eprintln!("failed to accept friend invite: {error:#}");
                        false
                    }
                };
                on_done(succeeded, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_invite(&mut self, code: String, cx: &mut Context<Self>) {
        self.show_invite(code, false, cx);
    }

    pub(crate) fn open_invite_from_link(&mut self, code: String, cx: &mut Context<Self>) {
        query_client::remove(&["invite", &code], cx);
        self.show_invite(code, true, cx);
    }

    fn show_invite(&mut self, code: String, deep_link: bool, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let chat = cx.weak_entity();
        self.invite_page = Some(cx.new(|cx| InvitePage::new(code, rest, chat, deep_link, cx)));
        self.user_settings_open = false;
        cx.notify();
    }

    pub(crate) fn close_invite(&mut self, cx: &mut Context<Self>) {
        self.invite_page = None;
        cx.notify();
    }

    pub(crate) fn finish_invite_join(
        &mut self,
        space_id: String,
        channel_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.needs_onboarding(cx) {
            self.invite_page = None;
            cx.update_global::<AppStore, _>(|store, _cx| {
                store.set_onboarding_space(Some(space_id));
            });
            cx.notify();
            return;
        }
        let Some(channel_id) = channel_id else {
            return;
        };
        self.invite_page = None;
        self.pending_join = Some((space_id, Some(channel_id)));
        cx.notify();
    }

    pub(crate) fn finish_friend_invite(&mut self, cx: &mut Context<Self>) {
        self.invite_page = None;
        self.set_section(Section::DirectMessages);
        self.open_friends(cx);
        cx.update_global::<NavigationStore, _>(|store, _cx| {
            store.record(&AppRoute::Friends.to_path())
        });
    }
}
