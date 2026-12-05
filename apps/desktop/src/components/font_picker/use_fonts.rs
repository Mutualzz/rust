use std::future::Future;
use std::time::Duration;

use gpui::App;
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::{FontLibraryPage, LibrarySort, MyFonts};
use mutualzz_client::fonts::parse_custom_font_id;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_i18n::t;

use crate::stores::query_client;

const FONTS_STALE_TIME: Duration = Duration::from_secs(60);
pub const FONTS_QUERY_PREFIX: &str = "fonts";

fn my_fonts_key() -> QueryKey {
    QueryKey::new([FONTS_QUERY_PREFIX, "mine"])
}

fn library_page_key(query: &str, sort: LibrarySort, page: usize) -> QueryKey {
    QueryKey::new([
        FONTS_QUERY_PREFIX.to_owned(),
        "library".to_owned(),
        query.to_owned(),
        sort.value().to_owned(),
        page.to_string(),
    ])
}

pub fn ensure_my_fonts(rest: &RestClient, cx: &mut App) {
    let rest = rest.clone();
    query_client::ensure(
        &my_fonts_key(),
        QueryOptions::stale_after(FONTS_STALE_TIME),
        move || {
            let rest = rest.clone();
            async move { rest.my_fonts().await }
        },
        cx,
    );
}

pub fn my_fonts(cx: &App) -> Option<&MyFonts> {
    query_client::data::<MyFonts>(&my_fonts_key(), cx)
}

pub fn ensure_library_pages(
    rest: &RestClient,
    query: &str,
    sort: LibrarySort,
    page_count: usize,
    cx: &mut App,
) {
    for page in 0..page_count.max(1) {
        let rest = rest.clone();
        let query = query.to_owned();
        query_client::ensure(
            &library_page_key(&query, sort, page),
            QueryOptions::stale_after(FONTS_STALE_TIME),
            move || {
                let rest = rest.clone();
                let query = query.clone();
                async move {
                    rest.font_library(
                        &query,
                        sort,
                        page * mutualzz_client::fonts::library::FONT_LIBRARY_PAGE_SIZE,
                    )
                    .await
                }
            },
            cx,
        );
    }
}

pub struct LibraryPages<'app> {
    pub pages: Vec<&'app FontLibraryPage>,
    pub is_loading: bool,
    pub is_fetching_next_page: bool,
}

impl LibraryPages<'_> {
    pub fn has_next_page(&self) -> bool {
        self.pages.last().is_some_and(|page| page.has_more)
    }
}

pub fn library_pages<'app>(
    query: &str,
    sort: LibrarySort,
    page_count: usize,
    cx: &'app App,
) -> LibraryPages<'app> {
    let mut pages = Vec::new();
    let mut is_loading = false;
    let mut is_fetching_next_page = false;
    for page in 0..page_count.max(1) {
        let key = library_page_key(query, sort, page);
        match query_client::data::<FontLibraryPage>(&key, cx) {
            Some(data) => pages.push(data),
            None => {
                if query_client::state(&key, cx).is_fetching {
                    if page == 0 {
                        is_loading = true;
                    } else {
                        is_fetching_next_page = true;
                    }
                }
                break;
            }
        }
    }
    LibraryPages {
        pages,
        is_loading,
        is_fetching_next_page,
    }
}

pub fn custom_font_name(value: Option<&str>, cx: &App) -> Option<String> {
    let font_id = parse_custom_font_id(value?)?;
    let own_and_saved = my_fonts(cx)
        .into_iter()
        .flat_map(|fonts| fonts.fonts.iter().chain(fonts.saved.iter()));
    let library =
        query_client::data_with_prefix::<FontLibraryPage>(&[FONTS_QUERY_PREFIX, "library"], cx)
            .into_iter()
            .flat_map(|page| page.fonts.iter());
    own_and_saved
        .chain(library)
        .find(|font| font.id == font_id)
        .map(|font| font.display_name.clone())
}

pub fn run_font_action<Request>(
    request: Request,
    success_message: Option<String>,
    on_done: impl FnOnce(bool, &mut App) + 'static,
    cx: &mut App,
) where
    Request: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    let task = Tokio::spawn_result(cx, request);
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let succeeded = result.is_ok();
            match result {
                Ok(()) => {
                    query_client::invalidate(&[FONTS_QUERY_PREFIX], cx);
                    if let Some(message) = success_message {
                        crate::components::toast::show_success(message, cx);
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    crate::components::toast::show_error(
                        if message.is_empty() {
                            t("settings:fonts.actionFailed")
                        } else {
                            message
                        },
                        cx,
                    );
                }
            }
            on_done(succeeded, cx);
        });
    })
    .detach();
}
