use gpui::App;
use mutualzz_client::ClientState;
use mutualzz_client::profile::space::{
    SpaceProfileMemberFields, has_space_profile_overrides, merge_space_profile,
};
use mutualzz_protocol::{Space, SpaceMember, UserProfile};

use crate::stores::profile_store;

pub struct SpaceProfileView {
    pub space: Option<Space>,
    pub member: Option<SpaceMember>,
    pub showing_space: bool,
    pub merged_profile: Option<UserProfile>,
}

impl SpaceProfileView {
    pub fn view_member(&self) -> Option<&SpaceMember> {
        self.member.as_ref().filter(|_| self.showing_space)
    }

    pub fn nickname(&self) -> Option<&str> {
        self.view_member()
            .and_then(|member| member.nickname.as_deref())
            .filter(|nickname| !nickname.is_empty())
    }

    pub fn avatar_hash(&self) -> Option<&str> {
        self.view_member()
            .and_then(|member| member.avatar.as_deref())
            .filter(|avatar| !avatar.is_empty())
    }
}

fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

pub fn space_profile_view(
    user_id: &str,
    space_id: Option<&str>,
    show_main: bool,
    main_profile: Option<&UserProfile>,
    client_state: &ClientState,
    cx: &App,
) -> SpaceProfileView {
    let space = space_id.and_then(|space_id| {
        client_state
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .cloned()
    });
    let member = space.as_ref().and_then(|space| {
        client_state
            .known_space_member(&space.id, user_id)
            .or_else(|| {
                profile_store::read(cx)
                    .space_member(&space.id, user_id)
                    .cloned()
            })
    });
    let space_profile = space
        .as_ref()
        .and_then(|space| profile_store::read(cx).space_profile(&space.id, user_id))
        .cloned();
    let member_fields = member.as_ref().map(SpaceProfileMemberFields::from_member);
    let has_customisations = space.is_some()
        && member.as_ref().is_some_and(|member| {
            is_filled(member.nickname.as_deref())
                || is_filled(member.avatar.as_deref())
                || has_space_profile_overrides(space_profile.as_ref(), member_fields.as_ref())
        });
    let showing_space = has_customisations && !show_main;
    let merged_profile = main_profile.filter(|_| showing_space).map(|main_profile| {
        merge_space_profile(main_profile, space_profile.as_ref(), member_fields.as_ref())
    });
    SpaceProfileView {
        space: space.filter(|_| has_customisations),
        member,
        showing_space,
        merged_profile,
    }
}
