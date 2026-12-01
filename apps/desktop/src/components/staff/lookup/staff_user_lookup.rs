use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Task, WeakEntity, Window,
    div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_FLAG, StaffPage, USER_SEARCH_DEBOUNCE_MS, USER_SEARCH_MAX_LENGTH, UserSearchKey,
    is_snowflake_query, next_page_after, search_flag_options, user_display_name,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent, PaperProps, PaperVariant};
use mutualzz_ui_core::theme_spacing;

use super::staff_lookup_row::{StaffLookupRowProps, set_hovered_row, staff_lookup_row};
use super::staff_lookup_search::{StaffLookupSearchProps, staff_lookup_search};
use crate::components::paper;
use crate::components::staff::{load_more_button, muted_text, spawn_staff_request};
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::navigate_staff;
use crate::stores::query_client;

const ROW_AVATAR_SIZE: f32 = 36.0;
const ROW_ICON_SIZE: f32 = 16.0;

type UserPages = Vec<Vec<User>>;

fn search_key(key: &UserSearchKey) -> QueryKey {
    QueryKey::new([
        "staff-user-search".to_owned(),
        key.query.clone(),
        key.flag.clone().unwrap_or_default(),
    ])
}

pub struct StaffUserLookup {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    query_input: Entity<InputState>,
    query: String,
    flag: SharedString,
    fetching_next: bool,
    hovered_row: Option<SharedString>,
    _debounce: Task<()>,
}

struct UserRow {
    id: SharedString,
    avatar_url: Option<String>,
    primary: String,
    secondary: String,
    user_id: String,
}

impl StaffUserLookup {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let query_input = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("staff:home.searchPlaceholder"))
                .with_max_length(USER_SEARCH_MAX_LENGTH)
        });
        cx.subscribe(
            &query_input,
            |lookup, input, event: &InputStateEvent, cx| {
                if *event != InputStateEvent::Edited {
                    return;
                }
                let query = input.read(cx).text().to_owned();
                lookup.query_changed(query, cx);
            },
        )
        .detach();
        Self {
            chat,
            rest,
            query_input,
            query: String::new(),
            flag: SharedString::new_static(ANY_FLAG),
            fetching_next: false,
            hovered_row: None,
            _debounce: Task::ready(()),
        }
    }

    fn key(&self) -> UserSearchKey {
        UserSearchKey::new(&self.query, &self.flag)
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        self._debounce = cx.spawn(async move |lookup, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(USER_SEARCH_DEBOUNCE_MS))
                .await;
            let _ = lookup.update(cx, |lookup, cx| {
                lookup.query = query;
                lookup.ensure_search(cx);
                cx.notify();
            });
        });
    }

    pub fn ensure_search(&self, cx: &mut App) {
        let key = self.key();
        if !key.enabled() {
            return;
        }
        let rest = self.rest.clone();
        let fetch_key = key.clone();
        query_client::ensure_finished(
            &search_key(&key),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let key = fetch_key.clone();
                async move { rest.staff_users(&key, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn fetch_next_page(&mut self, after: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let key = self.key();
        let query_key = search_key(&key);
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_users(&key, Some(&after)).await },
            move |lookup: &mut Self, result, cx| {
                lookup.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<UserPages>(
                        &query_key,
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn user_row(&self, row: UserRow, cx: &Context<Self>) -> AnyElement {
        let primary_color = cx.theme().colors.primary;
        let leading = match row.avatar_url {
            Some(url) => img(url)
                .size(px(ROW_AVATAR_SIZE))
                .rounded_full()
                .flex_none()
                .into_any_element(),
            None => paper::paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    color: primary_color.into(),
                    ..PaperProps::default()
                },
                cx,
            )
            .size(px(ROW_AVATAR_SIZE))
            .flex_none()
            .rounded_full()
            .justify_center()
            .items_center()
            .child(Icon::new(IconName::MagnifyingGlass).size(px(ROW_ICON_SIZE)))
            .into_any_element(),
        };
        let hover_lookup = cx.weak_entity();
        let chat = self.chat.clone();
        let user_id = row.user_id;
        staff_lookup_row(
            StaffLookupRowProps {
                hovered: self.hovered_row.as_ref() == Some(&row.id),
                id: row.id,
                leading,
                primary: row.primary,
                primary_decorator: None,
                secondary: row.secondary,
                on_hover: Rc::new(move |row_id, hovering, cx| {
                    let _ = hover_lookup.update(cx, |lookup, cx| {
                        set_hovered_row(&mut lookup.hovered_row, row_id, hovering);
                        cx.notify();
                    });
                }),
                on_click: Rc::new(move |window, cx| {
                    navigate_staff(&chat, StaffPage::User(user_id.clone()), window, cx);
                }),
            },
            cx,
        )
    }
}

impl Render for StaffUserLookup {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.key();
        let query_key = search_key(&key);
        let pages = key
            .enabled()
            .then(|| query_client::data::<UserPages>(&query_key, cx).cloned())
            .flatten()
            .unwrap_or_default();
        let is_fetching = key.enabled() && query_client::state(&query_key, cx).is_fetching;
        let next_after = pages.last().and_then(|page| next_page_after(page));
        let results: Vec<User> = pages.into_iter().flatten().collect();
        let is_snowflake = key.is_snowflake();

        let flag_lookup = cx.weak_entity();
        let submit_lookup = cx.weak_entity();
        let search = staff_lookup_search(
            StaffLookupSearchProps {
                id: "staff-user-search",
                description: t("staff:home.findUserDescription"),
                query_input: &self.query_input,
                flag: self.flag.clone(),
                flag_options: search_flag_options(),
                on_flag_change: Rc::new(move |flag, cx| {
                    let _ = flag_lookup.update(cx, |lookup, cx| {
                        lookup.flag = flag;
                        lookup.ensure_search(cx);
                        cx.notify();
                    });
                }),
                on_submit: Some(Rc::new(move |window, cx| {
                    let Some(lookup) = submit_lookup.upgrade() else {
                        return;
                    };
                    let (chat, query) = {
                        let lookup = lookup.read(cx);
                        (lookup.chat.clone(), lookup.query.trim().to_owned())
                    };
                    if is_snowflake_query(&query) {
                        navigate_staff(&chat, StaffPage::User(query), window, cx);
                    }
                })),
            },
            cx,
        );

        let mut rows: Vec<AnyElement> = Vec::new();
        if is_snowflake {
            rows.push(self.user_row(
                UserRow {
                    id: SharedString::new_static("staff-user-exact-id"),
                    avatar_url: None,
                    primary: t_args("staff:home.goToUserId", &[("id", &key.query)]),
                    secondary: t("staff:home.exactIdLookup"),
                    user_id: key.query.clone(),
                },
                cx,
            ));
        }
        for user in &results {
            let avatar_url = self.rest.user_avatar_url(
                user,
                mutualzz_client::DefaultAvatarVersion::Light,
                256,
                true,
            );
            rows.push(self.user_row(
                UserRow {
                    id: SharedString::from(format!("staff-user-row-{}", user.id)),
                    avatar_url: Some(avatar_url),
                    primary: user_display_name(user).to_owned(),
                    secondary: format!("@{}", user.username),
                    user_id: user.id.clone(),
                },
                cx,
            ));
        }
        if let Some(after) = next_after {
            rows.push(
                load_more_button(
                    "staff-user-load-more",
                    self.fetching_next,
                    cx.listener(move |lookup, _event, _window, cx| {
                        lookup.fetch_next_page(after.clone(), cx)
                    }),
                )
                .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(1.5))
            .child(search)
            .when(is_fetching && !self.fetching_next, |column| {
                column.child(muted_text(t("staff:home.searching"), cx).text_center())
            })
            .when(
                !is_fetching && key.enabled() && results.is_empty() && !is_snowflake,
                |column| column.child(muted_text(t("staff:home.noUsers"), cx).text_center()),
            )
            .when(!rows.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .children(rows),
                )
            })
    }
}
