use std::time::Duration;

use gpui::{App, Entity};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::RecentActivity;
use mutualzz_client::{ClientState, ProfileFetch, RestClient};
use mutualzz_protocol::{ProfileConnection, SpaceMember, SpaceMemberProfile, UserProfile};

use crate::stores::query_client;

const SIXTY_SECONDS: Duration = Duration::from_secs(60);
const SPACE_PROFILE_STALE_TIME: Duration = Duration::from_secs(30);
const OWN_SPACE_PROFILE_RETRY: u32 = 1;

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

pub fn space_profile_key(space_id: &str, user_id: &str) -> QueryKey {
    QueryKey::new(["space-profile", space_id, user_id])
}

pub fn own_space_profile_key(space_id: &str, user_id: &str) -> QueryKey {
    QueryKey::new(["space-profile", space_id, user_id, "edit"])
}

pub fn space_member_key(space_id: &str, user_id: &str) -> QueryKey {
    QueryKey::new(["space-profile", space_id, user_id, "member"])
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

    pub fn space_profile(&self, space_id: &str, user_id: &str) -> Option<&'app SpaceMemberProfile> {
        query_client::data::<SpaceMemberProfile>(&space_profile_key(space_id, user_id), self.cx)
            .or_else(|| {
                query_client::data::<SpaceMemberProfile>(
                    &own_space_profile_key(space_id, user_id),
                    self.cx,
                )
            })
    }

    pub fn space_member(&self, space_id: &str, user_id: &str) -> Option<&'app SpaceMember> {
        query_client::data::<SpaceMember>(&space_member_key(space_id, user_id), self.cx)
    }

    pub fn own_space_profile(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Option<&'app SpaceMemberProfile> {
        query_client::data::<SpaceMemberProfile>(&own_space_profile_key(space_id, user_id), self.cx)
            .or_else(|| {
                query_client::data::<SpaceMemberProfile>(
                    &space_profile_key(space_id, user_id),
                    self.cx,
                )
            })
    }

    pub fn own_space_profile_loaded(&self, space_id: &str, user_id: &str) -> bool {
        query_client::state(&own_space_profile_key(space_id, user_id), self.cx).is_settled()
            && !self.own_space_profile_failed(space_id, user_id)
    }

    pub fn own_space_profile_failed(&self, space_id: &str, user_id: &str) -> bool {
        query_client::state(&own_space_profile_key(space_id, user_id), self.cx).is_error()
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

pub fn resolve_space_profile(space_id: &str, user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    let request_user_id = user_id.to_owned();
    query_client::ensure(
        &space_profile_key(space_id, user_id),
        QueryOptions {
            stale_time: SPACE_PROFILE_STALE_TIME,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let request_space_id = request_space_id.clone();
            let request_user_id = request_user_id.clone();
            async move {
                rest.member_space_profile(&request_space_id, &request_user_id)
                    .await
            }
        },
        cx,
    );
}

pub fn resolve_space_member(space_id: &str, user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    let request_user_id = user_id.to_owned();
    query_client::ensure(
        &space_member_key(space_id, user_id),
        QueryOptions {
            stale_time: SPACE_PROFILE_STALE_TIME,
            retry: 0,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let request_space_id = request_space_id.clone();
            let request_user_id = request_user_id.clone();
            async move { rest.space_member(&request_space_id, &request_user_id).await }
        },
        cx,
    );
}

pub fn resolve_space_view(
    space_id: &str,
    user_id: &str,
    client_state: &Entity<ClientState>,
    rest: &RestClient,
    cx: &mut App,
) {
    let member_known = client_state
        .read(cx)
        .known_space_member(space_id, user_id)
        .is_some()
        || read(cx).space_member(space_id, user_id).is_some();
    if member_known {
        resolve_space_profile(space_id, user_id, rest, cx);
    } else {
        resolve_space_member(space_id, user_id, rest, cx);
    }
}

pub fn store_space_member(member: &SpaceMember, cx: &mut App) {
    let Some(space_id) = member.space_id.as_deref() else {
        return;
    };
    let fresh = member.clone();
    query_client::update_data::<SpaceMember>(
        &space_member_key(space_id, &member.user_id),
        move |cached| *cached = fresh,
        cx,
    );
}

pub fn resolve_own_space_profile(space_id: &str, user_id: &str, rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    let request_space_id = space_id.to_owned();
    query_client::ensure(
        &own_space_profile_key(space_id, user_id),
        QueryOptions {
            retry: OWN_SPACE_PROFILE_RETRY,
            ..QueryOptions::default()
        },
        move || {
            let rest = rest.clone();
            let request_space_id = request_space_id.clone();
            async move { rest.own_space_profile(&request_space_id).await }
        },
        cx,
    );
}

pub fn store_space_profile(space_profile: SpaceMemberProfile, cx: &mut App) {
    let space_id = space_profile.space_id.clone();
    let user_id = space_profile.user_id.clone();
    query_client::set_data(
        &own_space_profile_key(&space_id, &user_id),
        space_profile.clone(),
        QueryOptions::default(),
        cx,
    );
    query_client::set_data(
        &space_profile_key(&space_id, &user_id),
        space_profile,
        QueryOptions {
            stale_time: SPACE_PROFILE_STALE_TIME,
            ..QueryOptions::default()
        },
        cx,
    );
}

pub fn forget_space_profile(space_id: &str, user_id: &str, cx: &mut App) {
    query_client::remove(&["space-profile", space_id, user_id], cx);
}

pub fn own_profile_or_default(owner_id: &str, cx: &App) -> UserProfile {
    read(cx)
        .own_profile()
        .cloned()
        .flatten()
        .unwrap_or_else(|| UserProfile {
            user_id: owner_id.to_owned(),
            ..UserProfile::default()
        })
}
