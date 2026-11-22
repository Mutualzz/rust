use super::*;

impl ChatView {
    pub(crate) fn own_status(&self, cx: &App) -> String {
        self.state.read(cx).current_status().to_owned()
    }

    pub(crate) fn open_account_menu(
        &mut self,
        anchor: gpui::Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.account_menu.take().is_some() {
            cx.notify();
            return;
        }
        if let Some(user_id) = self
            .state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone())
        {
            crate::stores::profile_store::resolve(&user_id, &self.rest, cx);
        }
        let chat = cx.weak_entity();
        let menu = cx.new(|_cx| {
            crate::components::custom_status::account_menu::AccountMenu::new(chat, anchor)
        });
        let subscription = cx.subscribe(
            &menu,
            |chat,
             _menu,
             _event: &crate::components::custom_status::account_menu::AccountMenuClosed,
             cx| {
                chat.account_menu = None;
                cx.notify();
            },
        );
        self._overlay_subscriptions.push(subscription);
        self.account_menu = Some(menu);
        cx.notify();
    }

    pub(crate) fn open_custom_status_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(account) = self.state.read(cx).current_user.clone() else {
            return;
        };
        let status = self.own_status(cx);
        let banner_url = self.own_banner_url(cx);
        let chat = cx.weak_entity();
        let modal = cx.new(|cx| {
            crate::components::custom_status::modal::CustomStatusModal::new(
                chat, account, status, banner_url, window, cx,
            )
        });
        let subscription = cx.subscribe(
            &modal,
            |chat,
             _modal,
             _event: &crate::components::custom_status::modal::CustomStatusModalClosed,
             cx| {
                chat.custom_status_modal = None;
                cx.notify();
            },
        );
        self._overlay_subscriptions.push(subscription);
        self.custom_status_modal = Some(modal);
        cx.notify();
    }

    pub(crate) fn set_status(&mut self, status: &str, persist: bool, cx: &mut Context<Self>) {
        let status = status.to_owned();
        self.state.update(cx, |state, cx| {
            state.set_own_status(&status);
            cx.notify();
        });
        self.send_presence(true, persist, cx);
        cx.notify();
    }

    pub(crate) fn choose_status(
        &mut self,
        status: &str,
        duration_ms: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        match duration_ms {
            Some(duration_ms) => {
                let _ = self
                    .gateway_commands
                    .send(GatewayCommand::SchedulePresence {
                        status: status.to_owned(),
                        duration_ms,
                    });
            }
            None => {
                let _ = self
                    .gateway_commands
                    .send(GatewayCommand::ClearPresenceSchedule);
                self.set_status(status, true, cx);
            }
        }
    }

    pub(crate) fn set_custom_status(
        &mut self,
        text: &str,
        emoji: Option<mutualzz_client::custom_status::StatusEmoji>,
        duration_ms: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        match duration_ms {
            Some(duration_ms) => {
                let _ = self
                    .gateway_commands
                    .send(GatewayCommand::ScheduleCustomStatus {
                        text: text.to_owned(),
                        emoji: emoji.and_then(|emoji| serde_json::to_value(emoji).ok()),
                        duration_ms,
                    });
            }
            None => {
                let _ = self
                    .gateway_commands
                    .send(GatewayCommand::ClearCustomStatusSchedule);
                let text = text.to_owned();
                cx.update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
                    |store, _cx| store.update(|state| state.set(&text, Some(emoji))),
                );
                self.send_presence(true, true, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn clear_custom_status(&mut self, cx: &mut Context<Self>) {
        let now_ms = chrono::Utc::now().timestamp_millis();
        cx.update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
            |store, _cx| store.update(|state| state.clear(now_ms)),
        );
        let _ = self
            .gateway_commands
            .send(GatewayCommand::ClearCustomStatusSchedule);
        self.send_presence(true, true, cx);
        cx.notify();
    }

    pub(crate) fn set_sync_lyrics(&mut self, sync_lyrics: bool, cx: &mut Context<Self>) {
        cx.update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
            |store, _cx| store.update(|state| state.sync_lyrics = sync_lyrics),
        );
        self.send_presence(true, false, cx);
        cx.notify();
    }

    pub(super) fn apply_status_events(&mut self, cx: &mut Context<Self>) {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let (schedule_update, own_custom, presence_schedule_changed) =
            self.state.update(cx, |state, _cx| {
                (
                    state.take_custom_status_schedule_update(),
                    state.take_own_custom_activity_update(),
                    state.take_presence_schedule_changed(),
                )
            });
        let mut changed = presence_schedule_changed;
        if let Some(schedule) = schedule_update {
            cx.update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
                |store, _cx| store.update(|state| state.set_scheduled(schedule, now_ms)),
            );
            changed = true;
        }
        if let Some(activity) = own_custom {
            cx.update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
                |store, _cx| {
                    store.update(|state| {
                        state.sync_from_presence_activity(activity.as_ref(), now_ms)
                    })
                },
            );
        }
        if changed {
            self.last_presence_hash = None;
            cx.notify();
        }
    }

    pub(super) fn check_status_schedules(&mut self, cx: &mut Context<Self>) {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let expired_presence = self.state.update(cx, |state, _cx| {
            let expired = state
                .presence_schedule
                .as_ref()
                .is_some_and(|schedule| schedule.until <= now_ms);
            if expired {
                state.presence_schedule.take()
            } else {
                None
            }
        });
        if let Some(schedule) = expired_presence {
            let revert_to = if schedule.revert_to.is_empty() {
                "online".to_owned()
            } else {
                schedule.revert_to
            };
            let _ = self
                .gateway_commands
                .send(GatewayCommand::ClearPresenceSchedule);
            self.set_status(&revert_to, false, cx);
        }
        let expired_custom = cx
            .update_global::<crate::stores::custom_status_store::CustomStatusStore, _>(
                |store, _cx| {
                    let mut expired = None;
                    store.update(|state| {
                        expired = state.take_expired_schedule(now_ms);
                        if let Some(schedule) = &expired {
                            match &schedule.revert_to {
                                Some(snapshot) => state.set_snapshot(snapshot),
                                None => state.clear(now_ms),
                            }
                        }
                    });
                    expired
                },
            );
        if expired_custom.is_some() {
            let _ = self
                .gateway_commands
                .send(GatewayCommand::ClearCustomStatusSchedule);
            self.send_presence(true, false, cx);
            cx.notify();
        }
    }
}
