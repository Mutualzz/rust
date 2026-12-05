use std::future::Future;
use std::time::Duration;

use gpui::{App, Entity};
use gpui_tokio::Tokio;
use mutualzz_client::fonts::library::LibrarySort;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient, THEME_LIBRARY_PAGE_SIZE, ThemeLibraryPage};
use mutualzz_i18n::t;
use mutualzz_protocol::ApiTheme;

use crate::stores::query_client;

const LIBRARY_STALE_TIME: Duration = Duration::from_secs(60);
const THEMES_QUERY_PREFIX: [&str; 2] = ["themes", "library"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeLibraryFilters {
    pub query: String,
    pub kind: Option<&'static str>,
    pub style: Option<&'static str>,
    pub sort: LibrarySort,
}

fn page_key(filters: &ThemeLibraryFilters, page: usize) -> QueryKey {
    QueryKey::new([
        THEMES_QUERY_PREFIX[0].to_owned(),
        THEMES_QUERY_PREFIX[1].to_owned(),
        filters.query.clone(),
        filters.kind.unwrap_or("all").to_owned(),
        filters.style.unwrap_or("all").to_owned(),
        filters.sort.value().to_owned(),
        page.to_string(),
    ])
}

pub fn ensure_theme_library(
    rest: &RestClient,
    filters: &ThemeLibraryFilters,
    page_count: usize,
    cx: &mut App,
) {
    for page in 0..page_count.max(1) {
        let rest = rest.clone();
        let filters = filters.clone();
        query_client::ensure(
            &page_key(&filters, page),
            QueryOptions::stale_after(LIBRARY_STALE_TIME),
            move || {
                let rest = rest.clone();
                let filters = filters.clone();
                async move {
                    rest.theme_library(
                        &filters.query,
                        filters.kind,
                        filters.style,
                        filters.sort,
                        page * THEME_LIBRARY_PAGE_SIZE,
                    )
                    .await
                }
            },
            cx,
        );
    }
}

pub struct ThemeLibraryPages {
    pub themes: Vec<ApiTheme>,
    pub has_next_page: bool,
    pub is_fetching_next_page: bool,
}

pub fn theme_library_pages(
    filters: &ThemeLibraryFilters,
    page_count: usize,
    cx: &App,
) -> ThemeLibraryPages {
    let mut themes = Vec::new();
    let mut has_next_page = false;
    let mut is_fetching_next_page = false;
    for page in 0..page_count.max(1) {
        let key = page_key(filters, page);
        match query_client::data::<ThemeLibraryPage>(&key, cx) {
            Some(data) => {
                themes.extend(data.themes.iter().cloned());
                has_next_page = data.has_more;
            }
            None => {
                is_fetching_next_page = page > 0 && query_client::state(&key, cx).is_fetching;
                has_next_page = is_fetching_next_page;
                break;
            }
        }
    }
    ThemeLibraryPages {
        themes,
        has_next_page,
        is_fetching_next_page,
    }
}

pub fn refresh_library(cx: &mut App) {
    query_client::invalidate(&THEMES_QUERY_PREFIX, cx);
}

pub fn run_library_action<Output, Request>(
    request: Request,
    on_success: impl FnOnce(Output, &mut App) + 'static,
    on_settled: impl FnOnce(&mut App) + 'static,
    cx: &mut App,
) where
    Output: Send + 'static,
    Request: Future<Output = anyhow::Result<Output>> + Send + 'static,
{
    let task = Tokio::spawn_result(cx, request);
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            match result {
                Ok(output) => {
                    on_success(output, cx);
                    refresh_library(cx);
                }
                Err(error) => {
                    let message = error.to_string();
                    crate::components::toast::show_error(
                        if message.is_empty() {
                            t("settings:themeCreator.library.actionFailed")
                        } else {
                            message
                        },
                        cx,
                    );
                }
            }
            on_settled(cx);
        });
    })
    .detach();
}

pub fn add_saved(client_state: &Entity<ClientState>, theme: ApiTheme, cx: &mut App) {
    client_state.update(cx, |state, cx| {
        state.add_saved_theme(theme);
        cx.notify();
    });
}

pub fn remove_saved(client_state: &Entity<ClientState>, theme_id: &str, cx: &mut App) {
    client_state.update(cx, |state, cx| {
        state.remove_saved_theme(theme_id);
        cx.notify();
    });
}

pub fn store_theme(client_state: &Entity<ClientState>, theme: ApiTheme, cx: &mut App) {
    client_state.update(cx, |state, cx| {
        state.add_custom_theme(theme);
        cx.notify();
    });
}
