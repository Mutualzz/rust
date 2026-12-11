use super::*;

fn registered_application_key(application_id: &str) -> mutualzz_client::query::QueryKey {
    mutualzz_client::query::QueryKey::new(["rpc-application", application_id])
}

fn registered_application_options() -> mutualzz_client::query::QueryOptions {
    mutualzz_client::query::QueryOptions {
        retry: 0,
        ..mutualzz_client::query::QueryOptions::stale_after(REGISTERED_APPLICATION_TTL)
    }
}

fn registered_application_fetcher(
    rest: RestClient,
    application_id: String,
) -> impl Fn() -> std::pin::Pin<
    Box<dyn std::future::Future<Output = anyhow::Result<Option<String>>> + Send>,
> + 'static {
    move || {
        let rest = rest.clone();
        let application_id = application_id.clone();
        Box::pin(async move {
            Ok(rest
                .public_application_name(&application_id)
                .await
                .ok()
                .flatten())
        })
    }
}

impl ChatView {
    pub(super) fn start_presence_loop(&mut self, cx: &mut Context<Self>) {
        if self.presence_started {
            self.refresh_presence(true, cx);
            return;
        }
        self.presence_started = true;
        let rest = self.rest.clone();
        let catalog_request = Tokio::spawn_result(cx, async move { rest.game_catalog().await });
        let catalog_task = cx.spawn(async move |chat, cx| {
            let Ok(payload) = catalog_request.await else {
                return;
            };
            let _ = chat.update(cx, |chat, cx| {
                cx.update_global::<GameStore, _>(|store, _cx| store.set_remote_catalog(payload));
                chat.refresh_presence(true, cx);
            });
        });
        let tick_task = cx.spawn(async move |chat, cx| {
            loop {
                let Ok(filter) = chat.update(cx, |_chat, cx| {
                    catalog_exe_filter(&cx.global::<GameStore>().catalog())
                }) else {
                    break;
                };
                let processes = cx
                    .background_spawn(async move {
                        crate::main_process::process_cache::scan_named_processes(&filter)
                    })
                    .await;
                let keep_going = chat
                    .update(cx, |chat, cx| {
                        chat.apply_processes(&processes, cx);
                        chat.refresh_presence(false, cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
                cx.background_executor().timer(PRESENCE_LOOP_INTERVAL).await;
            }
        });
        let mut media_updates = crate::main_process::media::start_media_watcher();
        let media_task = cx.spawn(async move |chat, cx| {
            while let Some(update) = media_updates.recv().await {
                let applied = chat.update(cx, |chat, cx| chat.apply_media_update(update, cx));
                if applied.is_err() {
                    break;
                }
            }
        });
        let rpc = crate::main_process::rpc::server(cx);
        self.rpc_server = rpc.as_ref().map(|(server, _updates)| server.clone());
        let rpc_task = cx.spawn(async move |chat, cx| {
            let Some((_server, mut rpc_updates)) = rpc else {
                return;
            };
            while rpc_updates.changed().await.is_ok() {
                if chat
                    .update(cx, |chat, cx| chat.refresh_presence(true, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let refresh_updates = crate::stores::presence_refresh::subscribe(cx);
        let refresh_task = cx.spawn(async move |chat, cx| {
            let Some(mut refresh_updates) = refresh_updates else {
                return;
            };
            while refresh_updates.changed().await.is_ok() {
                if chat
                    .update(cx, |chat, cx| chat.refresh_presence(true, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let schedule_task = cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor()
                    .timer(SCHEDULE_CHECK_INTERVAL)
                    .await;
                if chat
                    .update(cx, |chat, cx| chat.check_status_schedules(cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        self._presence_tasks = vec![
            catalog_task,
            tick_task,
            media_task,
            rpc_task,
            refresh_task,
            schedule_task,
        ];
    }

    pub(super) fn apply_processes(&mut self, processes: &[ProcessInfo], cx: &mut Context<Self>) {
        let catalog = cx.global::<GameStore>().catalog();
        let matched = match_games(processes, &catalog);
        let played = matched
            .iter()
            .map(|game| PlayedUpdate {
                id: game.id.clone(),
                exe_path: find_matching_process(game, processes)
                    .and_then(|process| process.path.clone()),
            })
            .collect();
        cx.update_global::<GameStore, _>(|store, _cx| store.touch_played(played));
        let store = cx.global::<GameStore>();
        let overlay_process_ids = matched
            .iter()
            .filter(|game| store.is_overlay_enabled(&game.id))
            .flat_map(|game| {
                processes
                    .iter()
                    .filter(|process| mutualzz_client::games::process_matches_game(process, game))
                    .map(|process| process.pid)
            })
            .collect();
        self.game_activities = matched
            .iter()
            .filter(|game| store.is_shared(&game.id))
            .map(playing_activity)
            .collect();
        crate::main_process::overlay::set_game_process_ids(overlay_process_ids, cx);
    }

    pub(super) fn normalized_rpc_activities(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<PresenceActivity> {
        let Some(server) = &self.rpc_server else {
            return Vec::new();
        };
        let raw = server.activities();
        let catalog = cx.global::<GameStore>().catalog();
        let mut normalized = Vec::new();
        for activity in raw {
            let application_id = activity
                .application_id
                .as_deref()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            if let Some(id) = &application_id
                && !cx.global::<GameStore>().is_shared(id)
            {
                continue;
            }
            let registered_name = match application_id
                .as_deref()
                .filter(|id| is_registered_application_id(id))
            {
                Some(id) => {
                    let key = registered_application_key(id);
                    match crate::stores::query_client::data::<Option<String>>(&key, cx).cloned() {
                        Some(name) => {
                            crate::stores::query_client::ensure(
                                &key,
                                registered_application_options(),
                                registered_application_fetcher(self.rest.clone(), id.to_owned()),
                                cx,
                            );
                            name
                        }
                        None => {
                            self.lookup_registered_application(id.to_owned(), cx);
                            continue;
                        }
                    }
                }
                None => None,
            };
            let name = registered_name.unwrap_or_else(|| {
                resolve_rpc_activity_name(
                    &catalog,
                    application_id.as_deref(),
                    activity.name.as_deref(),
                )
            });
            normalized.push(PresenceActivity {
                name: Some(name),
                application_id,
                ..activity
            });
        }
        normalized
    }

    pub(super) fn lookup_registered_application(
        &mut self,
        application_id: String,
        cx: &mut Context<Self>,
    ) {
        let key = registered_application_key(&application_id);
        let already_fetching = crate::stores::query_client::state(&key, cx).is_fetching;
        let settled = crate::stores::query_client::fetch_query(
            &key,
            registered_application_options(),
            registered_application_fetcher(self.rest.clone(), application_id),
            cx,
        );
        if already_fetching {
            return;
        }
        cx.spawn(async move |chat, cx| {
            settled.await;
            let _ = chat.update(cx, |chat, cx| chat.refresh_presence(true, cx));
        })
        .detach();
    }

    pub(super) fn apply_media_update(
        &mut self,
        update: crate::main_process::media::MediaUpdate,
        cx: &mut Context<Self>,
    ) {
        match update {
            crate::main_process::media::MediaUpdate::Snapshot(snapshot) => {
                self.media_snapshot = snapshot;
            }
            crate::main_process::media::MediaUpdate::Artwork { track_key, jpeg } => {
                self.media_artwork = Some((track_key, jpeg));
            }
        }
        self.refresh_presence(true, cx);
    }

    pub(super) fn resolve_media_artwork(&mut self, track_key: &str) -> Option<String> {
        if let Some((cached_key, url)) = &self.artwork_url
            && cached_key == track_key
        {
            return url.clone();
        }
        if self
            .pending_artwork
            .as_ref()
            .is_some_and(|(_nonce, pending_key)| pending_key == track_key)
        {
            return None;
        }
        let (artwork_key, jpeg) = self.media_artwork.as_ref()?;
        if artwork_key != track_key {
            return None;
        }
        use base64::Engine;
        let image = base64::engine::general_purpose::STANDARD.encode(jpeg);
        let nonce = mutualzz_client::generate_snowflake();
        self.pending_artwork = Some((nonce.clone(), track_key.to_owned()));
        let _ = self
            .gateway_commands
            .send(GatewayCommand::UploadActivityArt { nonce, image });
        None
    }

    pub(super) fn apply_activity_art_result(
        &mut self,
        data: &serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let nonce = data.get("nonce").and_then(serde_json::Value::as_str);
        let Some((pending_nonce, track_key)) = self.pending_artwork.clone() else {
            return;
        };
        if nonce != Some(pending_nonce.as_str()) {
            return;
        }
        self.pending_artwork = None;
        let ok = data
            .get("ok")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let url = ok
            .then(|| data.get("url").and_then(serde_json::Value::as_str))
            .flatten()
            .map(str::to_owned);
        let resolved = url.is_some();
        self.artwork_url = Some((track_key, url));
        if resolved {
            self.refresh_presence(true, cx);
        }
    }

    pub(super) fn refresh_presence(&mut self, force: bool, cx: &mut Context<Self>) {
        self.send_presence(force, false, cx);
    }

    pub(super) fn send_presence(&mut self, force: bool, persist: bool, cx: &mut Context<Self>) {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let state = self.state.read(cx);
        let Some(user_id) = state.current_user.as_ref().map(|user| user.id.clone()) else {
            return;
        };
        let status = mutualzz_client::custom_status::effective_status(
            state.presence_schedule.as_ref(),
            state.current_status(),
            now_ms,
        );
        let share_activity = state.notification_preferences.share_activity;
        let previous: Vec<PresenceActivity> = state
            .presences
            .get(&user_id)
            .map(|presence| {
                presence
                    .activities
                    .iter()
                    .filter_map(|value| serde_json::from_value(value.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        let custom_status = crate::stores::custom_status_store::state(cx);
        let custom_activity = custom_status.activity(now_ms);
        let sync_lyrics = custom_status.sync_lyrics;
        let store = cx.global::<AppStore>();
        let share_music = share_activity && store.share_music_activity;
        let disabled_music_apps = store.disabled_music_apps.clone();
        let media = self
            .media_snapshot
            .clone()
            .filter(|_| share_music)
            .and_then(|snapshot| {
                let artwork_url = self.resolve_media_artwork(&snapshot.track_key);
                media_activity(
                    &snapshot,
                    &disabled_music_apps,
                    sync_lyrics,
                    artwork_url.as_deref(),
                )
            });
        let process_activities = if share_activity {
            self.game_activities.clone()
        } else {
            Vec::new()
        };
        let rpc_activities = if share_activity && cx.global::<AppStore>().share_rpc_presence {
            self.normalized_rpc_activities(cx)
        } else {
            Vec::new()
        };
        let merged = merge_activities(MergeInput {
            process_activities: &process_activities,
            rpc_activities: &rpc_activities,
            media_activity: media.as_ref(),
            custom_activity: custom_activity.as_ref(),
            previous_activities: if share_activity { &previous } else { &[] },
            now_ms,
        });
        let activities: Vec<serde_json::Value> = merged
            .iter()
            .filter_map(|activity| serde_json::to_value(activity).ok())
            .collect();
        let hash = serde_json::json!({ "status": status, "activities": activities }).to_string();
        if !force && self.last_presence_hash.as_deref() == Some(hash.as_str()) {
            return;
        }
        self.last_presence_hash = Some(hash);
        let _ = self.gateway_commands.send(GatewayCommand::UpdatePresence {
            status,
            activities,
            persist,
        });
    }

    pub(super) fn check_idle(&mut self, cx: &mut Context<Self>) {
        let threshold_ms = cx.global::<AppStore>().idle_threshold_ms;
        let reading = cx.background_spawn(async move { system_idle_state(threshold_ms) });
        cx.spawn(async move |chat, cx| {
            let idle_state = reading.await;
            let _ = chat.update(cx, |chat, cx| chat.apply_idle_state(idle_state, cx));
        })
        .detach();
    }

    fn apply_idle_state(&mut self, idle_state: IdleState, cx: &mut Context<Self>) {
        let current_status = self.state.read(cx).current_status().to_owned();
        let status = match self.auto_idle.observe(idle_state, &current_status) {
            Some(IdleTransition::GoIdle) => "idle",
            Some(IdleTransition::ComeBack) => "online",
            None => return,
        };
        let activities = self.state.update(cx, |state, cx| {
            cx.notify();
            state.set_own_status(status)
        });
        let _ = self.gateway_commands.send(GatewayCommand::UpdatePresence {
            status: status.to_owned(),
            activities,
            persist: false,
        });
        cx.notify();
    }
}
