pub mod add_friend_tab;
pub mod all_tab;
pub mod online_tab;
pub mod pending_tab;
pub mod user_item;

use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use user_item::user_item;

#[derive(Clone)]
pub struct FriendEntry {
    pub user: User,
    pub relationship_type: u8,
    pub status: String,
    pub summary: Option<crate::components::presence::ActivitySummary>,
}

#[derive(Clone)]
pub struct RelationshipLookup {
    pub other_user_id: String,
    pub username: Option<String>,
    pub relationship_type: u8,
}

#[derive(Clone)]
pub struct FriendsData {
    pub lookups: Vec<RelationshipLookup>,
    pub online: Vec<FriendEntry>,
    pub all: Vec<FriendEntry>,
    pub incoming: Vec<FriendEntry>,
    pub outgoing: Vec<FriendEntry>,
    pub rest: RestClient,
}

impl FriendsData {
    pub fn has_pending(&self) -> bool {
        !self.incoming.is_empty() || !self.outgoing.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendAction {
    Message,
    Accept,
    Decline,
    Cancel,
}

pub type FriendActionHandler = Rc<dyn Fn(FriendAction, &str, &mut Window, &mut App)>;

pub fn empty_tab(message: &str, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .justify_center()
        .items_center()
        .gap(theme_spacing(2.5))
        .child(
            div()
                .typography(TypographyLevel::BodyLg)
                .text_color(cx.theme().typography.colors.muted)
                .child(message.to_owned()),
        )
        .into_any_element()
}

pub fn friend_section(
    title: String,
    entries: &[FriendEntry],
    data: &FriendsData,
    on_action: &FriendActionHandler,
    grow: bool,
    window: &mut Window,
    cx: &mut App,
) -> [AnyElement; 2] {
    let mut items = Vec::new();
    for entry in entries {
        items.push(user_item(entry, &data.rest, on_action.clone(), window, cx).into_any_element());
    }
    [
        div().child(title).into_any_element(),
        div()
            .flex()
            .flex_col()
            .when(grow, |list| list.flex_1())
            .gap(theme_spacing(2.5))
            .children(items)
            .into_any_element(),
    ]
}

pub fn tab_column(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(theme_spacing(2.5))
        .children(children)
        .into_any_element()
}
