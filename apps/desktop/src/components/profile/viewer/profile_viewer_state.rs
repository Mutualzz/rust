use gpui::{AppContext, Context, Entity, Pixels, Size};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, GatewayCommand, RestClient};
use mutualzz_protocol::User;

use crate::components::profile::shared::profile_music_player::ProfileMusicPlayer;
use tokio::sync::mpsc::UnboundedSender;

pub enum ViewerUser {
    Loading,
    Found(Box<User>),
    Missing,
}

pub struct ProfileViewerState {
    pub username: String,
    pub user: ViewerUser,
    pub viewport: Option<Size<Pixels>>,
    pub opened_at: std::time::Instant,
    pub music_player: Option<(
        mutualzz_client::profile::music::ProfileMusic,
        bool,
        Entity<ProfileMusicPlayer>,
    )>,
    pub space_id: Option<String>,
    pub show_main: bool,
    pub view_switch_focus: gpui::FocusHandle,
    rest: RestClient,
    gateway_commands: UnboundedSender<GatewayCommand>,
    subscribed_user_id: Option<String>,
}

fn user_lookup_key(identifier: &str) -> QueryKey {
    QueryKey::new(["user", identifier])
}

fn find_cached(state: &ClientState, identifier: &str) -> Option<User> {
    let matches = |user: &User| user.id == identifier || user.username.to_lowercase() == identifier;
    state
        .users
        .values()
        .find(|user| matches(user))
        .or_else(|| state.current_user.as_ref().filter(|user| matches(user)))
        .cloned()
}

impl ProfileViewerState {
    pub fn with_space(mut self, space_id: Option<String>) -> Self {
        self.space_id = space_id;
        self
    }

    pub fn set_space(&mut self, space_id: Option<String>, cx: &mut Context<Self>) {
        if self.space_id == space_id {
            return;
        }
        self.space_id = space_id;
        self.show_main = false;
        cx.notify();
    }

    pub fn new(
        username: String,
        rest: RestClient,
        gateway_commands: UnboundedSender<GatewayCommand>,
        client_state: &Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let identifier = username.trim().to_lowercase();
        let cached = find_cached(client_state.read(cx), &identifier);
        let own_id = client_state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone());
        let mut viewer = Self {
            username,
            user: ViewerUser::Loading,
            viewport: None,
            opened_at: std::time::Instant::now(),
            music_player: None,
            space_id: None,
            show_main: false,
            view_switch_focus: cx.focus_handle().tab_stop(true),
            rest,
            gateway_commands,
            subscribed_user_id: None,
        };
        let previously_looked_up =
            crate::stores::query_client::data::<Option<User>>(&user_lookup_key(&identifier), cx)
                .cloned()
                .flatten();
        match cached.or(previously_looked_up) {
            Some(user) => viewer.found(user, own_id.as_deref(), cx),
            None => viewer.fetch_user(identifier, own_id, cx),
        }
        viewer
    }

    fn fetch_user(&mut self, identifier: String, own_id: Option<String>, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request_identifier = identifier.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.user_by_identifier(&request_identifier).await
        });
        cx.spawn(async move |viewer, cx| {
            let result = request.await;
            let _ = viewer.update(cx, |viewer, cx| {
                if let Ok(lookup) = &result {
                    crate::stores::query_client::set_data(
                        &user_lookup_key(&identifier),
                        lookup.clone(),
                        QueryOptions::default(),
                        cx,
                    );
                }
                match result {
                    Ok(Some(user)) => viewer.found(user, own_id.as_deref(), cx),
                    _ => viewer.user = ViewerUser::Missing,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn found(&mut self, user: User, own_id: Option<&str>, cx: &mut Context<Self>) {
        let is_self = own_id == Some(user.id.as_str());
        if is_self {
            crate::stores::profile_store::resolve_own(&self.rest, cx);
        } else {
            crate::stores::profile_store::resolve(&user.id, &self.rest, cx);
        }
        let _ = self.gateway_commands.send(GatewayCommand::SubscribeUser {
            user_id: user.id.clone(),
        });
        self.subscribed_user_id = Some(user.id.clone());
        self.user = ViewerUser::Found(Box::new(user));
    }

    pub fn sync_music_player(
        &mut self,
        music: Option<&serde_json::Value>,
        owner_id: &str,
        cx: &mut Context<Self>,
    ) {
        let parsed = music.and_then(mutualzz_client::profile::music::ProfileMusic::parse);
        self.sync_parsed_music(parsed, owner_id, true, cx);
    }

    pub fn sync_parsed_music(
        &mut self,
        music: Option<mutualzz_client::profile::music::ProfileMusic>,
        owner_id: &str,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        let unchanged = match (&music, &self.music_player) {
            (Some(music), Some((current, current_autoplay, _player))) => {
                music == current && autoplay == *current_autoplay
            }
            (None, None) => true,
            _ => false,
        };
        if unchanged {
            return;
        }
        let rest = self.rest.clone();
        let owner_id = owner_id.to_owned();
        self.music_player = music.map(|parsed| {
            let player_music = parsed.clone();
            let player =
                cx.new(|cx| ProfileMusicPlayer::new(player_music, owner_id, rest, autoplay, cx));
            (parsed, autoplay, player)
        });
        cx.notify();
    }

    pub fn set_viewport(&mut self, size: Size<Pixels>, cx: &mut Context<Self>) {
        if self.viewport != Some(size) {
            self.viewport = Some(size);
            cx.notify();
        }
    }
}

impl Drop for ProfileViewerState {
    fn drop(&mut self) {
        if let Some(user_id) = self.subscribed_user_id.take() {
            let _ = self
                .gateway_commands
                .send(GatewayCommand::UnsubscribeUser { user_id });
        }
    }
}
