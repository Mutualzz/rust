use mutualzz_i18n::{t, t_args};
use std::time::Duration;

use gpui::{
    AnyElement, BoxShadow, Context, Entity, Focusable, ScrollHandle, Subscription, WeakEntity,
    Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::message_search::is_message_search_query_ready;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::Message;
use mutualzz_ui::{
    ActiveTheme, DateTimeInputState, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent,
};
use mutualzz_ui_core::{Size, SizeValue, with_alpha};

use crate::components::icon_button;
use crate::components::trigger_bounds::{TriggerBounds, track_trigger_bounds, trigger_bounds};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const COLLAPSED_WIDTH: f32 = 160.0;
const EXPANDED_WIDTH: f32 = 280.0;
const INPUT_RADIUS: f32 = 8.0;
const ACTIVE_RING_ALPHA: u8 = 45;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_PRIORITY: usize = 3;
const SPACE_SEARCH_QUERY: &str = "space-search";
const CHANNEL_SEARCH_QUERY: &str = "channel-search";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FiltersAnchor {
    Panel,
    Results,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FilterTab {
    From,
    In,
    Mentions,
    Has,
    Options,
}

pub struct ChannelSearch {
    pub(super) rest: RestClient,
    pub(super) client_state: Entity<ClientState>,
    pub(super) chat_view: WeakEntity<ChatView>,
    pub(super) channel_id: String,
    pub(super) space_id: Option<String>,
    pub(super) expanded: bool,
    pub(super) draft: Entity<InputState>,
    pub(super) collapsed: Entity<InputState>,
    pub(super) query: String,
    pub(super) sort_oldest: bool,
    pub(super) filters: Option<FiltersAnchor>,
    pub(super) filter_tab: FilterTab,
    pub(super) before: Entity<DateTimeInputState>,
    pub(super) after: Entity<DateTimeInputState>,
    pub(super) date_subscriptions: Vec<Subscription>,
    pub(super) input_bounds: TriggerBounds,
    pub(super) filters_button_bounds: TriggerBounds,
    pub(super) results_scroll: ScrollHandle,
    _subscriptions: [Subscription; 1],
}

impl ChannelSearch {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        chat_view: WeakEntity<ChatView>,
        channel_id: String,
        space_id: Option<String>,
        scope_name: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = t_args("chat:search.placeholder", &[("space", &scope_name)]);
        let draft = cx.new(|cx| InputState::new(cx).with_placeholder(placeholder.clone()));
        let collapsed = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(placeholder)
                .with_read_only(true)
        });
        let date_filter = |id: &'static str, placeholder: String, cx: &mut Context<Self>| {
            cx.new(|cx| {
                DateTimeInputState::new(id, cx)
                    .with_date_only()
                    .with_placeholder(placeholder, cx)
            })
        };
        let before = date_filter("search-filter-before", t("chat:search.filterBefore"), cx);
        let after = date_filter("search-filter-after", t("chat:search.filterAfter"), cx);
        let subscriptions =
            [
                cx.subscribe(&draft, |search, _input, _event: &InputStateEvent, cx| {
                    if search.expanded && !search.submitted() && search.filters.is_none() {
                        search.open_filters(FiltersAnchor::Panel, cx);
                    }
                    cx.notify();
                }),
            ];
        Self {
            rest,
            client_state,
            chat_view,
            channel_id,
            space_id,
            expanded: false,
            draft,
            collapsed,
            query: String::new(),
            sort_oldest: false,
            filters: None,
            filter_tab: FilterTab::From,
            before,
            after,
            date_subscriptions: Vec::new(),
            input_bounds: trigger_bounds(),
            filters_button_bounds: trigger_bounds(),
            results_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn submitted(&self) -> bool {
        is_message_search_query_ready(self.query.trim())
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub(super) fn results_key(&self) -> QueryKey {
        match &self.space_id {
            Some(space_id) => QueryKey::new([SPACE_SEARCH_QUERY, space_id, self.query.trim()]),
            None => QueryKey::new([CHANNEL_SEARCH_QUERY, &self.channel_id, self.query.trim()]),
        }
    }

    pub(super) fn results(&self, cx: &gpui::App) -> (Vec<Message>, bool) {
        let key = self.results_key();
        let data = query_client::data::<Vec<Message>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        (data, query_client::state(&key, cx).is_fetching)
    }

    fn ensure_results(&mut self, cx: &mut Context<Self>) {
        if !self.submitted() {
            return;
        }
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let channel_id = self.channel_id.clone();
        let query = self.query.trim().to_owned();
        query_client::ensure(
            &self.results_key(),
            QueryOptions {
                stale_time: Duration::ZERO,
                ..QueryOptions::default()
            },
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                let channel_id = channel_id.clone();
                let query = query.clone();
                async move {
                    match space_id {
                        Some(space_id) => rest.space_message_search(&space_id, &query).await,
                        None => rest.channel_message_search(&channel_id, &query).await,
                    }
                }
            },
            cx,
        );
        self.results_scroll.set_offset(point(px(0.0), px(0.0)));
    }

    fn expand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded = true;
        window.focus(&self.draft.focus_handle(cx), cx);
        if !self.submitted() {
            self.open_filters(FiltersAnchor::Panel, cx);
        }
        cx.notify();
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded = false;
        self.query.clear();
        self.filters = None;
        self.sort_oldest = false;
        self.draft
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let query = self.draft.read(cx).text().trim().to_owned();
        if !is_message_search_query_ready(&query) {
            return;
        }
        self.query = query;
        self.filters = None;
        self.ensure_results(cx);
        cx.notify();
    }

    pub(super) fn set_draft(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.draft
            .update(cx, |input, cx| input.set_content(value, window, cx));
        cx.notify();
    }

    pub(super) fn commit_filter_change(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trimmed = value.trim().to_owned();
        self.set_draft(value, window, cx);
        if is_message_search_query_ready(&trimmed) {
            self.query = trimmed;
            self.ensure_results(cx);
        }
    }

    pub(super) fn filter_query(&self, cx: &gpui::App) -> String {
        match self.filters {
            Some(FiltersAnchor::Results) => self.query.trim().to_owned(),
            _ => self.draft.read(cx).text().to_owned(),
        }
    }

    pub(super) fn change_filter_query(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.filters {
            Some(FiltersAnchor::Results) => self.commit_filter_change(value, window, cx),
            _ => self.set_draft(value, window, cx),
        }
    }

    pub(super) fn open_filters(&mut self, anchor: FiltersAnchor, cx: &mut Context<Self>) {
        self.filters = Some(anchor);
        self.filter_tab = FilterTab::From;
        if let Some(space_id) = self.space_id.clone() {
            crate::stores::member_search::request_some(&self.client_state, &space_id, 50, cx);
        }
        cx.notify();
    }

    pub(super) fn close_filters(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.filters.is_none() {
            return;
        }
        self.filters = None;
        cx.notify();
    }

    fn search_input(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let props = InputProps {
            size: SizeValue::Size(Size::Sm),
            full_width: true,
            ..InputProps::default()
        };
        if !self.expanded {
            return div()
                .id("channel-search-collapsed")
                .w(px(COLLAPSED_WIDTH))
                .cursor_text()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|search, _event, window, cx| {
                        cx.stop_propagation();
                        search.expand(window, cx);
                    }),
                )
                .child(
                    Input::new(
                        "channel-search-collapsed-input",
                        &self.collapsed,
                        InputProps {
                            read_only: true,
                            ..props
                        },
                    )
                    .end_decorator(Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold)),
                )
                .into_any_element();
        }
        let submitted = self.submitted();
        let has_draft = !self.draft.read(cx).text().is_empty();
        let end_decorator = if submitted {
            IconButton::new(
                "channel-search-close",
                Icon::new(IconName::X).weight(Weight::Bold),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    padding: px(0.0),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("chat:search.close"))
            .on_click(cx.listener(|search, _event, window, cx| search.reset(window, cx)))
            .into_any_element()
        } else if has_draft {
            IconButton::new(
                "channel-search-submit",
                Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    padding: px(0.0),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("chat:search.submit"))
            .on_click(cx.listener(|search, _event, _window, cx| search.submit(cx)))
            .into_any_element()
        } else {
            Icon::new(IconName::MagnifyingGlass)
                .weight(Weight::Bold)
                .into_any_element()
        };
        let ring = with_alpha(cx.theme().colors.primary, ACTIVE_RING_ALPHA);
        div()
            .id("channel-search-expanded")
            .w(px(EXPANDED_WIDTH))
            .rounded(px(INPUT_RADIUS))
            .when(!submitted, |wrapper| {
                wrapper.shadow(vec![BoxShadow {
                    color: ring,
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(1.0),
                    inset: false,
                }])
            })
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|search, _event, _window, cx| {
                    if !search.submitted() && search.filters.is_none() {
                        search.open_filters(FiltersAnchor::Panel, cx);
                    }
                }),
            )
            .on_key_down(
                cx.listener(|search, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        search.submit(cx);
                    }
                }),
            )
            .child(
                Input::new("channel-search-input", &self.draft, props).end_decorator(end_decorator),
            )
            .into_any_element()
    }

    pub fn panel_element(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let input = self.search_input(cx);
        let popover =
            (self.expanded && !self.submitted() && self.filters == Some(FiltersAnchor::Panel))
                .then(|| self.filters_popover(self.input_bounds.clone(), window, cx))
                .flatten();
        div()
            .child(track_trigger_bounds(&self.input_bounds, input))
            .children(popover)
            .into_any_element()
    }

    pub(super) fn filters_popover(
        &mut self,
        trigger: TriggerBounds,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let bounds = trigger.get()?;
        let content = self.filters_content(window, cx);
        let width = super::message_search_filters::PANEL_WIDTH;
        Some(
            deferred(
                anchored()
                    .position(point(
                        bounds.center().x - px(width / 2.0),
                        bounds.bottom() + px(POPOVER_OFFSET),
                    ))
                    .snap_to_window()
                    .child(content),
            )
            .with_priority(POPOVER_PRIORITY)
            .into_any_element(),
        )
    }
}
