use super::*;
use mutualzz_i18n::{t, t_args};

impl ChatView {
    pub(crate) fn open_profile_popout(
        &mut self,
        user: User,
        display_name: Option<String>,
        anchor: gpui::Bounds<Pixels>,
        placement: PopoverPlacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same_user = self
            .profile_popout
            .as_ref()
            .is_some_and(|popout| popout.user.id == user.id);
        let just_closed = self
            .popout_closed
            .as_ref()
            .is_some_and(|(closed_id, closed_at)| {
                *closed_id == user.id && closed_at.elapsed() < POPOUT_REOPEN_GUARD
            });
        self.close_profile_popout(cx);
        if same_user || just_closed {
            return;
        }
        let display_name = display_name.unwrap_or_else(|| user.display_name().to_owned());
        let (i_blocked, _they_blocked) = self.state.read(cx).block_direction(&user.id);
        let placeholder = if i_blocked {
            t("chat:composer.placeholder.blocked").to_owned()
        } else {
            t_args("chat:composer.placeholder.dm", &[("name", &display_name)])
        };
        let composer = cx.new(|cx| mutualzz_ui::InputState::new(cx).with_placeholder(placeholder));
        let is_self = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == user.id);
        if !is_self {
            let _ = self.gateway_commands.send(GatewayCommand::SubscribeUser {
                user_id: user.id.clone(),
            });
        }
        crate::stores::profile_store::resolve(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_connections(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_recent_activities(&user.id, &self.rest, cx);
        let tick = cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor().timer(POPOUT_TICK).await;
                if chat.update(cx, |_chat, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        if !is_self {
            window.focus(&composer.focus_handle(cx), cx);
        }
        self.profile_popout = Some(ProfilePopoutState {
            user,
            display_name,
            anchor,
            placement,
            composer,
            opened_at: std::time::Instant::now(),
            expanded: false,
            recent_expanded: false,
            sending: false,
            _tick: tick,
        });
        cx.notify();
    }

    pub(super) fn close_profile_popout(&mut self, cx: &mut Context<Self>) {
        let Some(popout) = self.profile_popout.take() else {
            return;
        };
        self.popout_closed = Some((popout.user.id.clone(), std::time::Instant::now()));
        let is_self = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == popout.user.id);
        if !is_self {
            let _ = self.gateway_commands.send(GatewayCommand::UnsubscribeUser {
                user_id: popout.user.id,
            });
        }
        cx.notify();
    }

    pub(super) fn send_popout_message(
        &mut self,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(popout) = self.profile_popout.as_mut() else {
            return;
        };
        if popout.sending {
            return;
        }
        let user_id = popout.user.id.clone();
        let (_i_blocked, they_blocked) = self.state.read(cx).block_direction(&user_id);
        if they_blocked {
            self.toast_host.update(cx, |host, cx| {
                host.show_error(t("chat:cannotMessagePerson"), cx)
            });
            return;
        }
        popout.sending = true;
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let channel = rest.open_direct_message(&user_id).await?;
            let nonce = mutualzz_client::generate_snowflake();
            rest.send_message_reply(&channel.id, &content, &nonce, None, false, &[])
                .await?;
            anyhow::Ok(channel)
        });
        cx.spawn_in(window, async move |chat, cx| {
            let result = request.await;
            let _ = chat.update_in(cx, |chat, window, cx| match result {
                Ok(channel) => {
                    let channel_id = channel.id.clone();
                    chat.state
                        .update(cx, |state, _cx| state.add_channel(channel));
                    chat.close_profile_popout(cx);
                    chat.navigate(AppRoute::DirectMessage(channel_id), window, cx);
                }
                Err(error) => {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.sending = false;
                    }
                    let message = format!("{}: {error}", t("chat:cannotMessagePerson"));
                    chat.toast_host
                        .update(cx, |host, cx| host.show_error(message, cx));
                }
            });
        })
        .detach();
    }

    pub(super) fn profile_popout_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let popout = self.profile_popout.as_ref()?;
        let user = popout.user.clone();
        let state = self.state.read(cx);
        let is_self = state
            .current_user
            .as_ref()
            .is_some_and(|account| account.id == user.id);
        let (i_blocked, _they_blocked) = state.block_direction(&user.id);
        let profile_store = crate::stores::profile_store::read(cx);
        let profile_view = profile_store.view(&user.id);
        let restricted = !is_self
            && matches!(
                profile_view,
                crate::stores::profile_store::ProfileView::Restricted
            );
        let connections = profile_store.connections(&user.id);
        let recent = profile_store.recent_activities(&user.id);
        let scoped_theme = match &profile_view {
            crate::stores::profile_store::ProfileView::Loaded(profile) if !restricted => profile
                .theme
                .as_ref()
                .and_then(crate::contexts::profile_theme::build_profile_theme),
            _ => None,
        };
        let profile = match profile_view {
            crate::stores::profile_store::ProfileView::Loaded(profile) => {
                PopoutProfile::Loaded(Box::new(profile.clone()))
            }
            crate::stores::profile_store::ProfileView::Restricted if !is_self => {
                PopoutProfile::Restricted
            }
            _ if profile_store.fetch_done(&user.id) => PopoutProfile::Restricted,
            _ => PopoutProfile::Loading,
        };
        let summary = if restricted {
            None
        } else {
            summarize(state.presences.get(&user.id), false, &self.rest, cx)
        };
        let anchor = popout.anchor;
        let placement = popout.placement;
        let weak = cx.weak_entity();
        let toggle_weak = weak.clone();
        let recent_weak = weak.clone();
        let send_weak = weak.clone();
        let open_page_weak = weak.clone();
        let open_page_user_id = user.id.clone();
        let open_page_username = user.username.clone();
        let props = PopoutProps {
            user: &user,
            display_name: popout.display_name.clone(),
            profile,
            summary,
            is_self,
            deny_messaging: i_blocked || popout.sending,
            composer: popout.composer.clone(),
            connections,
            recent,
            recent_expanded: popout.recent_expanded,
            on_toggle_recent: Rc::new(move |_window, cx| {
                let _ = recent_weak.update(cx, |chat, cx| {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.recent_expanded = !popout.recent_expanded;
                    }
                    cx.notify();
                });
            }),
            opened_at: popout.opened_at,
            expanded: popout.expanded,
            now_ms: chrono::Utc::now().timestamp_millis(),
            on_toggle_expanded: Rc::new(move |_window, cx| {
                let _ = toggle_weak.update(cx, |chat, cx| {
                    if let Some(popout) = chat.profile_popout.as_mut() {
                        popout.expanded = !popout.expanded;
                    }
                    cx.notify();
                });
            }),
            on_send: Rc::new(move |content, window, cx| {
                let _ =
                    send_weak.update(cx, |chat, cx| chat.send_popout_message(content, window, cx));
            }),
            on_open_profile_page: Some(Rc::new(move |window, cx| {
                crate::stores::query_client::invalidate(&["profile", &open_page_user_id], cx);
                let username = open_page_username.clone();
                let _ = open_page_weak.update(cx, |chat, cx| {
                    chat.close_profile_popout(cx);
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::UserProfile(username),
                        window,
                        cx,
                    );
                });
            })),
        };
        let rest = self.rest.clone();
        let card = mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let primary_text = cx.theme().typography.colors.primary;
            div()
                .text_color(primary_text)
                .child(user_profile_popout(props, &rest, window, cx))
                .into_any_element()
        });
        let (position, corner) = match placement {
            PopoverPlacement::Right => (
                gpui::point(anchor.right() + px(POPOUT_OFFSET), anchor.center().y),
                gpui::Anchor::LeftCenter,
            ),
            PopoverPlacement::Left => (
                gpui::point(anchor.left() - px(POPOUT_OFFSET), anchor.center().y),
                gpui::Anchor::RightCenter,
            ),
        };
        let close_weak = weak;
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(position)
                    .anchor(corner)
                    .snap_to_window()
                    .child(
                        div()
                            .on_mouse_down_out(move |_event, _window, cx| {
                                let _ =
                                    close_weak.update(cx, |chat, cx| chat.close_profile_popout(cx));
                            })
                            .child(card),
                    ),
            )
            .with_priority(POPOUT_PRIORITY)
            .into_any_element(),
        )
    }
}
