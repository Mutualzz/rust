use std::time::Duration;

use gpui::App;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::RecentActivity;
use mutualzz_client::{ProfileFetch, RestClient};
use mutualzz_protocol::{ProfileConnection, UserProfile};

use crate::stores::query_client;

const SIXTY_SECONDS: Duration = Duration::from_secs(60);

pub enum ProfileView<'store> {
    Loading,
    Loaded(&'store UserProfile),
    Restricted,
}

pub fn profile_key(user_id: &str) -> QueryKey {
    QueryKey::new(["profile", user_id])
}

pub fn own_profile_key() -> QueryKey {
    QueryKey::new(["own-profile"])
}

fn connections_key(user_id: &str) -> QueryKey {
    QueryKey::new(["user-connections-public", user_id])
}

fn recent_activities_key(user_id: &str) -> QueryKey {
    QueryKey::new(["user-recent-activities", user_id])
}

fn sixty_second_options() -> QueryOptions {
    QueryOptions {
        stale_time: SIXTY_SECONDS,
        ..QueryOptions::default()
    }
}

fn no_retry_options() -> QueryOptions {
    QueryOptions {
        retry: 0,
        ..QueryOptions::default()
    }
}

pub struct ProfileStoreRead<'app> {
    cx: &'app App,
}

pub fn read(cx: &App) -> ProfileStoreRead<'_> {
    ProfileStoreRead { cx }
}

impl<'app> ProfileStoreRead<'app> {
    pub fn view(&self, user_id: &str) -> ProfileView<'app> {
        match query_client::data::<ProfileFetch>(&profile_key(user_id), self.cx) {
            Some(ProfileFetch::Found(profile)) => ProfileView::Loaded(profile),
            Some(ProfileFetch::Restricted) => ProfileView::Restricted,
            None => ProfileView::Loading,
        }
    }

    pub fn fetch_done(&self, user_id: &str) -> bool {
        query_client::state(&profile_key(user_id), self.cx).is_settled()
    }

    pub fn own_profile(&self) -> Option<&'app Option<UserProfile>> {
        query_client::data::<Option<UserProfile>>(&own_profile_key(), self.cx)
    }

    pub fn own_profile_loading(&self) -> bool {
        query_client::state(&own_profile_key(), self.cx).is_loading()
    }

    pub fn own_profile_failed(&self) -> bool {
        query_client::state(&own_profile_key(), self.cx).is_error()
    }

    pub fn recent_activities(&self, user_id: &str) -> Option<Vec<RecentActivity>> {
        query_client::data::<Vec<RecentActivity>>(&recent_activities_key(user_id), self.cx).cloned()
    }

    pub fn connections(&self, user_id: &str) -> Vec<ProfileConnection> {
        query_client::data::<Vec<ProfileConnection>>(&connections_key(user_id), self.cx)
            .cloned()
            .unwrap_or_default()
    }
}

pub fn resolve(user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_id = user_id.to_owned();
    query_client::ensure(
        &profile_key(user_id),
        no_retry_options(),
        move || {
            let rest = rest.clone();
            let request_id = request_id.clone();
            async move { rest.user_profile(&request_id).await }
        },
        cx,
    );
}

pub fn resolve_own(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure(
        &own_profile_key(),
        no_retry_options(),
        move || {
            let rest = rest.clone();
            async move { rest.own_profile().await }
        },
        cx,
    );
}

pub fn resolve_connections(user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_id = user_id.to_owned();
    query_client::ensure(
        &connections_key(user_id),
        sixty_second_options(),
        move || {
            let rest = rest.clone();
            let request_id = request_id.clone();
            async move { Ok(rest.user_connections(&request_id).await.unwrap_or_default()) }
        },
        cx,
    );
}

pub fn resolve_recent_activities(user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_id = user_id.to_owned();
    query_client::ensure(
        &recent_activities_key(user_id),
        sixty_second_options(),
        move || {
            let rest = rest.clone();
            let request_id = request_id.clone();
            async move {
                Ok(rest
                    .recent_activities(&request_id)
                    .await
                    .unwrap_or_default())
            }
        },
        cx,
    );
}
