use std::rc::Rc;

use gpui::{AnyElement, App, Context, Empty, Entity, Global, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::changelogs::{
    CHANGELOG_PLATFORM, is_newer_changelog, next_changelog_history_before,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{Changelog, ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{Color, ColorValue, theme_spacing};

use crate::components::changelog::changelog_copy_link_button::changelog_copy_link_button;
use crate::components::changelog::changelog_detail::{ChangelogDetailProps, changelog_detail};
use crate::components::changelog::changelog_row::{ChangelogRowProps, changelog_row};
use crate::components::changelog::{changelog_key, ensure_changelog};
use crate::components::paper::{self, paper};
use crate::components::support::SupportAction;
use crate::components::support::ticket_list::{TicketListProps, ticket_list};
use crate::components::support::ticket_pane_header::support_icon_button;
use crate::components::support::ticket_split_view::{is_ticket_view_narrow, ticket_split_view};
use crate::stores::query_client;

pub const WHATS_NEW_ADDRESS: &str = "whats-new";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const DETAIL_PADDING: f32 = 5.0;
const DETAIL_GAP: f32 = 3.0;
const DETAIL_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 20.0;

type ChangelogPages = Vec<Vec<Changelog>>;

#[derive(Default)]
pub struct LinkedChangelog(Option<String>);

impl Global for LinkedChangelog {}

pub fn set_linked_changelog(changelog_id: String, cx: &mut App) {
    cx.set_global(LinkedChangelog(Some(changelog_id)));
}

pub fn has_linked_changelog(cx: &App) -> bool {
    cx.try_global::<LinkedChangelog>()
        .is_some_and(|linked| linked.0.is_some())
}

fn take_linked_changelog(cx: &mut App) -> Option<String> {
    cx.try_global::<LinkedChangelog>()?.0.as_ref()?;
    cx.global_mut::<LinkedChangelog>().0.take()
}

fn history_key() -> QueryKey {
    QueryKey::new([
        "changelogs".to_owned(),
        CHANGELOG_PLATFORM.query_value().to_owned(),
        APP_VERSION.to_owned(),
    ])
}

struct WhatsNewState {
    seen_watermark: Option<String>,
    selected_id: Option<String>,
    requested_id: Option<String>,
    fetching_next: bool,
}

impl WhatsNewState {
    fn select(&mut self, changelog_id: Option<String>, cx: &mut Context<Self>) {
        self.selected_id = changelog_id;
        cx.notify();
    }

    fn fetch_next_page(&mut self, rest: RestClient, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.changelogs(CHANGELOG_PLATFORM, APP_VERSION, Some(&before))
                .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.fetching_next = false;
                if let Ok(next) = result {
                    query_client::update_data::<ChangelogPages>(
                        &history_key(),
                        |pages| pages.push(next),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn ensure_history(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure_finished(
        &history_key(),
        QueryOptions::default(),
        move || {
            let rest = rest.clone();
            async move { rest.changelogs(CHANGELOG_PLATFORM, APP_VERSION, None).await }
        },
        |page, _cx| vec![page],
        cx,
    );
}

fn select_action(state: &Entity<WhatsNewState>, changelog_id: Option<String>) -> SupportAction {
    let state = state.clone();
    Rc::new(move |_window, cx| {
        let changelog_id = changelog_id.clone();
        state.update(cx, |state, cx| state.select(changelog_id, cx));
    })
}

fn detail(
    changelog: &Changelog,
    rest: &RestClient,
    state: &Entity<WhatsNewState>,
    narrow: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let back = narrow.then(|| {
        support_icon_button(
            "whats-new-back",
            gpui_phosphor::IconName::ArrowLeft,
            t("common:back"),
            select_action(state, None),
            cx,
        )
        .into_any_element()
    });
    let content = changelog_detail(
        ChangelogDetailProps {
            changelog,
            rest,
            badge_label: None,
            platforms: &[CHANGELOG_PLATFORM],
            body_max_height: None,
            footer: None,
        },
        window,
        cx,
    );
    div()
        .id("whats-new-detail")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .items_center()
        .p(theme_spacing(DETAIL_PADDING))
        .gap(theme_spacing(DETAIL_GAP))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .max_w(px(DETAIL_MAX_WIDTH))
                .child(back.unwrap_or_else(|| div().into_any_element()))
                .child(changelog_copy_link_button(&changelog.id)),
        )
        .child(
            paper(
                PaperProps {
                    color: ColorValue::Theme(Color::Neutral),
                    elevation: paper::embossed(2, 1),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .flex_none()
            .w_full()
            .max_w(px(DETAIL_MAX_WIDTH))
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .child(content),
        )
        .into_any_element()
}

pub fn app_whats_new_settings(
    rest: &RestClient,
    client_state: &Entity<ClientState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("whats-new-settings", cx, |_window, cx| {
        ensure_history(rest, cx);
        WhatsNewState {
            seen_watermark: client_state
                .read(cx)
                .last_seen_changelog_id()
                .map(str::to_owned),
            selected_id: take_linked_changelog(cx),
            requested_id: None,
            fetching_next: false,
        }
    });
    if let Some(linked_id) = take_linked_changelog(cx) {
        state.update(cx, |state, cx| state.select(Some(linked_id), cx));
    }

    let key = history_key();
    let loading = query_client::state(&key, cx).is_loading();
    let pages = query_client::data::<ChangelogPages>(&key, cx)
        .cloned()
        .unwrap_or_default();
    let next_before = pages
        .last()
        .and_then(|page| next_changelog_history_before(page));
    let changelogs: Vec<Changelog> = pages.into_iter().flatten().collect();

    let selected_id = state.read(cx).selected_id.clone();
    let selected_in_list = selected_id
        .as_ref()
        .is_some_and(|selected_id| changelogs.iter().any(|entry| &entry.id == selected_id));
    if let Some(selected_id) = selected_id.as_ref()
        && !loading
        && !selected_in_list
        && state.read(cx).requested_id.as_ref() != Some(selected_id)
    {
        ensure_changelog(rest, selected_id, cx);
        let requested_id = selected_id.clone();
        state.update(cx, |state, _cx| state.requested_id = Some(requested_id));
    }
    let usable_selected_id = selected_id.filter(|selected_id| {
        selected_in_list || !query_client::state(&changelog_key(selected_id), cx).is_error()
    });
    let narrow = is_ticket_view_narrow(window);
    let active_id = usable_selected_id.or_else(|| {
        (!narrow)
            .then(|| changelogs.first().map(|changelog| changelog.id.clone()))
            .flatten()
    });
    let active_changelog = active_id.as_ref().and_then(|active_id| {
        changelogs
            .iter()
            .find(|changelog| &changelog.id == active_id)
            .cloned()
            .or_else(|| {
                query_client::data::<Changelog>(&changelog_key(active_id), cx)
                    .filter(|changelog| &changelog.id == active_id)
                    .cloned()
            })
    });

    let seen_watermark = state.read(cx).seen_watermark.clone();
    let rows = changelogs
        .iter()
        .map(|changelog| {
            changelog_row(
                ChangelogRowProps {
                    changelog,
                    active: active_id.as_ref() == Some(&changelog.id),
                    new_label: is_newer_changelog(&changelog.id, seen_watermark.as_deref())
                        .then(|| t("settings:whatsNew.new")),
                    platforms: &[CHANGELOG_PLATFORM],
                    on_click: select_action(&state, Some(changelog.id.clone())),
                },
                cx,
            )
        })
        .collect();
    let load_more = next_before.map(|before| -> SupportAction {
        let state = state.clone();
        let rest = rest.clone();
        Rc::new(move |_window, cx| {
            let rest = rest.clone();
            let before = before.clone();
            state.update(cx, |state, cx| state.fetch_next_page(rest, before, cx));
        })
    });
    let list = ticket_list(
        TicketListProps {
            id: "whats-new-list",
            leading: None,
            rows,
            loading,
            loading_more: state.read(cx).fetching_next,
            loading_label: t("settings:whatsNew.loading"),
            empty_label: t("settings:whatsNew.empty"),
            load_more_label: t("settings:whatsNew.loadMore"),
            on_load_more: load_more,
        },
        cx,
    );
    let detail = match active_changelog.as_ref() {
        Some(changelog) => detail(changelog, rest, &state, narrow, window, cx),
        None => Empty.into_any_element(),
    };
    ticket_split_view(list, detail, active_id.is_some(), window, cx)
}
