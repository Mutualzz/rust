use mutualzz_i18n::t;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, ExternalPaths, ListAlignment, ListScrollEvent,
    ListState, Pixels, Point, SharedString, Subscription, Window, canvas, div, list, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::posts::{FeedVariant, Post};
use mutualzz_protocol::Attachment;
use mutualzz_ui::Modal;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::context_menu::ContextMenu;
use crate::components::context_menu::message_context_menu::message_menu_elevation;
use crate::components::context_menu::post_context_menu::post_context_menu;
use crate::components::message::message_attachment::{AttachmentHandlers, image_viewer};
use crate::components::modals::report_content_modal::{ReportClosed, ReportContentModal};
use crate::components::post::media_post_card::{MediaCardState, MediaHandlers, media_post_card};
use crate::components::post::post_actions::PostActions;
use crate::components::post::post_card::{PostCardProps, PostHandlers, post_card};
use crate::components::post::post_comments::{PostComments, PostCommentsEvent};
use crate::components::post::post_comments_panel::post_comments_panel;
use crate::components::post::post_composer::{PostComposer, PostComposerEvent};
use crate::components::post::share_post_modal::{ShareClosed, SharePostModal};
use crate::components::profile::editor::profile_editor_page::MessagesPatcher;
use crate::components::skeletons::post_skeleton::post_list_skeleton;
use crate::stores::post_store;

pub const FEED_COLUMN_MAX_WIDTH: f32 = 600.0;
const CARD_GAP: f32 = 3.0;
const DEFAULT_VOLUME: f32 = 0.0;
const VOLUME_REOPEN_GUARD: Duration = Duration::from_millis(200);
const END_REACHED_THRESHOLD: f32 = 1200.0;
const LIST_OVERDRAW: f32 = 1200.0;

#[derive(Debug, Clone, PartialEq, Eq)]
enum FeedItem {
    Post(String),
    Footer,
}

#[derive(Debug, Clone, Copy, Default)]
struct FooterState {
    loading: bool,
    fetching_more: bool,
    empty: bool,
}
const COMMENTS_VISIBLE_THRESHOLD: f32 = 0.15;
const COMPOSER_BOTTOM_SPACING: f32 = 2.5;
const LIST_PADDING: f32 = 2.5;
const EMPTY_ICON_SIZE: f32 = 28.0;
const EMPTY_SPACING: f32 = 0.5;
const EMPTY_PADDING_Y: f32 = 4.0;
const DROP_ZONE_GROUP: &str = "post-list-drop-zone";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostSource {
    Feed(FeedVariant),
    Detail(String),
}

pub struct PostList {
    source: PostSource,
    rest: RestClient,
    client_state: Entity<mutualzz_client::ClientState>,
    patch_messages: MessagesPatcher,
    open_post: crate::components::post::post_card::PostAction,
    list_state: ListState,
    items: Vec<FeedItem>,
    footer: FooterState,
    viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    revealed: HashSet<String>,
    media_index: HashMap<String, usize>,
    media_volume: HashMap<String, f32>,
    volume_open: Option<String>,
    volume_closed_at: Option<Instant>,
    volume_triggers: HashMap<String, Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>>,
    wheel_travel: HashMap<String, Rc<Cell<f32>>>,
    image_viewer: Option<Attachment>,
    pub comments_post_id: Option<String>,
    comments_panel: Option<(Entity<PostComments>, Subscription)>,
    composer: Option<(Entity<PostComposer>, Subscription)>,
    report_modal: Option<(Entity<ReportContentModal>, Subscription)>,
    share_modal: Option<(Entity<SharePostModal>, Subscription)>,
    context_menu: Entity<ContextMenu>,
}

impl PostList {
    pub fn new(
        source: PostSource,
        rest: RestClient,
        client_state: Entity<mutualzz_client::ClientState>,
        patch_messages: MessagesPatcher,
        open_post: crate::components::post::post_card::PostAction,
        cx: &mut Context<Self>,
    ) -> Self {
        let list_state = ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW));
        let scrolled_list = cx.weak_entity();
        list_state.set_scroll_handler(move |_event: &ListScrollEvent, _window, cx| {
            let _ = scrolled_list.update(cx, |_list, cx| cx.notify());
        });
        let comments_post_id = match &source {
            PostSource::Feed(variant) => {
                post_store::refresh_feed(*variant, &rest, cx);
                None
            }
            PostSource::Detail(post_id) => {
                post_store::resolve(post_id, &rest, cx);
                Some(post_id.clone())
            }
        };
        Self {
            source,
            rest,
            client_state,
            patch_messages,
            open_post,
            list_state,
            items: Vec::new(),
            footer: FooterState::default(),
            viewport: Rc::new(Cell::new(None)),
            revealed: HashSet::new(),
            media_index: HashMap::new(),
            media_volume: HashMap::new(),
            volume_open: None,
            volume_closed_at: None,
            volume_triggers: HashMap::new(),
            wheel_travel: HashMap::new(),
            image_viewer: None,
            comments_post_id,
            comments_panel: None,
            composer: None,
            report_modal: None,
            share_modal: None,
            context_menu: ContextMenu::entity(cx),
        }
    }

    fn open_post_menu(
        &mut self,
        post_id: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(post) = post_store::post(post_id, cx) else {
            return;
        };
        let account_id = self
            .client_state
            .read(cx)
            .current_user
            .as_ref()
            .map(|user| user.id.clone());
        let report_list = cx.weak_entity();
        let report: crate::components::post::post_card::PostAction =
            Rc::new(move |post_id, _window, cx| {
                let _ = report_list.update(cx, |list, cx| {
                    list.open_report("post", post_id, &t("chat:feed.report.thisPost"), cx)
                });
            });
        let nsfw_enabled = self.client_state.read(cx).nsfw_enabled;
        let actions = PostActions::new(
            &post,
            account_id.as_deref(),
            nsfw_enabled,
            &self.rest,
            report,
        );
        let entries = post_context_menu(actions);
        self.context_menu.update(cx, |menu, cx| {
            menu.show(position, message_menu_elevation(), entries, window, cx);
        });
    }

    fn media_handlers(&self, cx: &mut Context<Self>) -> MediaHandlers {
        let select_list = cx.weak_entity();
        let volume_list = cx.weak_entity();
        let toggle_list = cx.weak_entity();
        let close_list = cx.weak_entity();
        MediaHandlers {
            select: Rc::new(move |post_id, index, _window, cx| {
                let _ = select_list.update(cx, |list, cx| {
                    list.media_index.insert(post_id, index);
                    cx.notify();
                });
            }),
            set_volume: Rc::new(move |post_id, volume, _window, cx| {
                let _ = volume_list.update(cx, |list, cx| {
                    list.media_volume.insert(post_id, volume);
                    cx.notify();
                });
            }),
            toggle_volume: Rc::new(move |post_id, _window, cx| {
                let _ = toggle_list.update(cx, |list, cx| {
                    let recently_closed = list
                        .volume_closed_at
                        .is_some_and(|closed_at| closed_at.elapsed() < VOLUME_REOPEN_GUARD);
                    if list.volume_open.is_some() || recently_closed {
                        list.close_volume(cx);
                    } else {
                        list.volume_open = Some(post_id);
                        cx.notify();
                    }
                });
            }),
            close_volume: Rc::new(move |_window, cx| {
                let _ = close_list.update(cx, |list, cx| list.close_volume(cx));
            }),
        }
    }

    fn close_volume(&mut self, cx: &mut Context<Self>) {
        if self.volume_open.take().is_some() {
            self.volume_closed_at = Some(Instant::now());
            cx.notify();
        }
    }

    fn open_report(
        &mut self,
        target_type: &'static str,
        target_id: String,
        content_label: &str,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let modal =
            cx.new(|cx| ReportContentModal::new(target_type, target_id, content_label, rest, cx));
        let subscription = cx.subscribe(&modal, |list, _modal, _event: &ReportClosed, cx| {
            list.report_modal = None;
            cx.notify();
        });
        self.report_modal = Some((modal, subscription));
        cx.notify();
    }

    fn open_share(&mut self, post_id: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let modal = cx.new(|_cx| SharePostModal::new(post_id, rest, client_state));
        let subscription = cx.subscribe(&modal, |list, _modal, _event: &ShareClosed, cx| {
            list.share_modal = None;
            cx.notify();
        });
        self.share_modal = Some((modal, subscription));
        cx.notify();
    }

    fn handlers(&self, cx: &mut Context<Self>) -> PostHandlers {
        let share_list = cx.weak_entity();
        let menu_list = cx.weak_entity();
        let comments_list = cx.weak_entity();
        let report_list = cx.weak_entity();
        let reveal_list = cx.weak_entity();
        let attachment_reveal_list = cx.weak_entity();
        let image_list = cx.weak_entity();
        let patch_messages = self.patch_messages.clone();
        PostHandlers {
            open_comments: Rc::new(move |post_id, _window, cx| {
                let _ = comments_list.update(cx, |list, cx| {
                    list.comments_post_id = if list.comments_post_id.as_deref() == Some(&post_id) {
                        None
                    } else {
                        Some(post_id)
                    };
                    cx.notify();
                });
            }),
            open_context_menu: Rc::new(move |post_id, position, window, cx| {
                let _ = menu_list.update(cx, |list, cx| {
                    list.open_post_menu(&post_id, position, window, cx)
                });
            }),
            share: Rc::new(move |post_id, _window, cx| {
                let _ = share_list.update(cx, |list, cx| list.open_share(post_id, cx));
            }),
            report: Rc::new(move |post_id, _window, cx| {
                let _ = report_list.update(cx, |list, cx| {
                    list.open_report("post", post_id, &t("chat:feed.report.thisPost"), cx)
                });
            }),
            reveal_embed: Rc::new(move |key, _window, cx| {
                let _ = reveal_list.update(cx, |list, cx| {
                    list.revealed.insert(key);
                    cx.notify();
                });
            }),
            attachments: AttachmentHandlers {
                on_reveal: Rc::new(move |attachment, _window, cx| {
                    let attachment_id = attachment.id.clone();
                    let _ = attachment_reveal_list.update(cx, |list, cx| {
                        list.revealed.insert(attachment_id);
                        cx.notify();
                    });
                }),
                on_open_image: Rc::new(move |attachment, _window, cx| {
                    let attachment = attachment.clone();
                    let _ = image_list.update(cx, |list, cx| {
                        list.image_viewer = Some(attachment);
                        cx.notify();
                    });
                }),
            },
            toggle_favorite_gif: Rc::new(move |entry, _window, cx| {
                let current = crate::stores::account_settings_store::messages(cx)
                    .favorite_gifs
                    .clone();
                let next = mutualzz_client::toggle_favorite_gif(&current, &entry);
                patch_messages(
                    mutualzz_protocol::MessagePreferencesPatch {
                        favorite_gifs: Some(next),
                        ..mutualzz_protocol::MessagePreferencesPatch::default()
                    },
                    cx,
                );
            }),
        }
    }

    fn render_post(
        &mut self,
        post: &Post,
        handlers: &PostHandlers,
        media_handlers: &MediaHandlers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.client_state.read(cx);
        let account_id = state.current_user.as_ref().map(|user| user.id.clone());
        let author_status = state
            .presences
            .get(&post.author_id)
            .map(|presence| presence.status.clone())
            .unwrap_or_else(|| "offline".to_owned());
        let props = PostCardProps {
            post,
            rest: &self.rest,
            account_id: account_id.as_deref(),
            author_status: &author_status,
            revealed: &self.revealed,
            comments_active: self.comments_post_id.as_deref() == Some(post.id.as_str()),
            handlers,
        };
        let card = if post.attachments.is_empty() {
            post_card(props, window, cx)
        } else {
            let state = MediaCardState {
                active_index: self.media_index.get(&post.id).copied().unwrap_or(0),
                volume: self
                    .media_volume
                    .get(&post.id)
                    .copied()
                    .unwrap_or(DEFAULT_VOLUME),
                volume_open: self.volume_open.as_deref() == Some(post.id.as_str()),
                volume_trigger: self
                    .volume_triggers
                    .entry(post.id.clone())
                    .or_default()
                    .clone(),
                wheel_travel: self
                    .wheel_travel
                    .entry(post.id.clone())
                    .or_default()
                    .clone(),
            };
            media_post_card(props, state, media_handlers, window, cx)
        };
        column_item(card, CARD_GAP)
    }
}

fn column_item(child: AnyElement, bottom_padding: f32) -> AnyElement {
    div()
        .flex()
        .justify_center()
        .w_full()
        .child(
            div()
                .w_full()
                .max_w(px(FEED_COLUMN_MAX_WIDTH))
                .pb(theme_spacing(bottom_padding))
                .child(child),
        )
        .into_any_element()
}

fn post_list_empty(variant: FeedVariant, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (icon, label) = match variant {
        FeedVariant::Saved => (IconName::BookmarkSimple, t("chat:feed.empty.saved")),
        FeedVariant::Friends => (IconName::Users, t("chat:feed.empty.posts")),
        FeedVariant::ForYou => (IconName::Scribble, t("chat:feed.empty.posts")),
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(theme_spacing(EMPTY_SPACING))
        .py(theme_spacing(EMPTY_PADDING_Y))
        .w_full()
        .child(
            Icon::new(icon)
                .size(px(EMPTY_ICON_SIZE))
                .text_color(theme.typography.colors.muted),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(theme.typography.colors.secondary)
                .text_center()
                .child(label),
        )
        .into_any_element()
}

impl PostList {
    fn detail_content(
        &mut self,
        post_id: &str,
        handlers: &PostHandlers,
        media_handlers: &MediaHandlers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let status = post_store::post_status(post_id, cx);
        match post_store::post(post_id, cx) {
            Some(post) => vec![column_item(
                self.render_post(&post, handlers, media_handlers, window, cx),
                0.0,
            )],
            None if status.failed => vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().typography.colors.secondary)
                    .child(t("chat:feed.empty.postUnavailable"))
                    .into_any_element(),
            ],
            None => vec![column_item(
                post_list_skeleton(mutualzz_i18n::t("chat:loading"), 1, cx),
                0.0,
            )],
        }
    }

    fn sync_comments_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self
            .comments_post_id
            .clone()
            .filter(|post_id| post_store::post(post_id, cx).is_some());
        let current = self
            .comments_panel
            .as_ref()
            .map(|(panel, _subscription)| panel.read(cx).post_id().to_owned());
        if wanted == current {
            return;
        }
        self.comments_panel = wanted.map(|post_id| {
            let rest = self.rest.clone();
            let client_state = self.client_state.clone();
            let patch_messages = self.patch_messages.clone();
            let open_post = self.open_post.clone();
            let panel = cx.new(|cx| {
                PostComments::new(
                    post_id,
                    rest,
                    client_state,
                    patch_messages,
                    open_post,
                    window,
                    cx,
                )
            });
            let subscription = cx.subscribe(&panel, |list, _panel, event, cx| match event {
                PostCommentsEvent::Report(comment_id) => list.open_report(
                    "comment",
                    comment_id.clone(),
                    &t("chat:feed.report.thisComment"),
                    cx,
                ),
            });
            (panel, subscription)
        });
    }

    fn close_comments_scrolled_away(&mut self, posts: &[Post], cx: &mut Context<Self>) {
        let Some(post_id) = self.comments_post_id.as_deref() else {
            return;
        };
        let Some(position) = posts.iter().position(|post| post.id == post_id) else {
            return;
        };
        let index = position;
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let Some(item) = self.list_state.bounds_for_item(index) else {
            self.comments_post_id = None;
            cx.notify();
            return;
        };
        let height = f32::from(item.size.height);
        if height <= 0.0 {
            return;
        }
        let overlap = (f32::from(item.bottom().min(viewport.bottom()))
            - f32::from(item.top().max(viewport.top())))
        .max(0.0);
        if overlap / height < COMMENTS_VISIBLE_THRESHOLD {
            self.comments_post_id = None;
            cx.notify();
        }
    }

    fn frame(
        &mut self,
        content: AnyElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        self.sync_comments_panel(window, cx);
        let panel = self
            .comments_panel
            .as_ref()
            .and_then(|(panel, _subscription)| {
                let post_id = panel.read(cx).post_id().to_owned();
                let comment_count = post_store::post(&post_id, cx)?.comment_count;
                let close_list = cx.weak_entity();
                Some(post_comments_panel(
                    comment_count,
                    panel.clone(),
                    Rc::new(move |_window, cx| {
                        let _ = close_list.update(cx, |list, cx| {
                            list.comments_post_id = None;
                            cx.notify();
                        });
                    }),
                    cx,
                ))
            });
        let close_list = cx.weak_entity();
        let viewer = self.image_viewer.as_ref().map(|attachment| {
            image_viewer(
                attachment,
                Rc::new(move |_window, cx| {
                    let _ = close_list.update(cx, |list, cx| {
                        list.image_viewer = None;
                        cx.notify();
                    });
                }),
                window,
                cx,
            )
            .into_any_element()
        });
        let report_close = cx.weak_entity();
        let report = self.report_modal.as_ref().map(|(modal, _subscription)| {
            Modal::new(
                SharedString::from("report-post-modal"),
                Rc::new(move |_window, cx| {
                    let _ = report_close.update(cx, |list, cx| {
                        list.report_modal = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element()
        });
        let share_close = cx.weak_entity();
        let share = self.share_modal.as_ref().map(|(modal, _subscription)| {
            Modal::new(
                SharedString::from("share-post-modal"),
                Rc::new(move |_window, cx| {
                    let _ = share_close.update(cx, |list, cx| {
                        list.share_modal = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element()
        });
        div()
            .flex()
            .flex_row()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .p(theme_spacing(LIST_PADDING))
                    .child(content),
            )
            .children(panel)
            .children(viewer)
            .children(report)
            .children(share)
            .child(self.context_menu.clone())
    }
}

impl PostList {
    fn near_end(&self, post_count: usize) -> bool {
        if post_count == 0 {
            return false;
        }
        let last_index = post_count - 1;
        let (Some(viewport), Some(item)) = (
            self.viewport.get(),
            self.list_state.bounds_for_item(last_index),
        ) else {
            return false;
        };
        f32::from(item.top() - viewport.bottom()) <= END_REACHED_THRESHOLD
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let footer = self.footer;
        if footer.loading || footer.fetching_more {
            return column_item(
                post_list_skeleton(
                    mutualzz_i18n::t("chat:loading"),
                    if footer.loading { 3 } else { 1 },
                    cx,
                ),
                CARD_GAP,
            );
        }
        if footer.empty
            && let PostSource::Feed(variant) = &self.source
        {
            return post_list_empty(*variant, cx);
        }
        div().into_any_element()
    }

    fn render_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.items.get(index).cloned() {
            Some(FeedItem::Post(post_id)) => match post_store::post(&post_id, cx) {
                Some(post) => {
                    let handlers = self.handlers(cx);
                    let media_handlers = self.media_handlers(cx);
                    self.render_post(&post, &handlers, &media_handlers, window, cx)
                }
                None => div().into_any_element(),
            },
            Some(FeedItem::Footer) => self.render_footer(cx),
            None => div().into_any_element(),
        }
    }
}

impl Render for PostList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let variant = match &self.source {
            PostSource::Feed(variant) => *variant,
            PostSource::Detail(post_id) => {
                let post_id = post_id.clone();
                let handlers = self.handlers(cx);
                let media_handlers = self.media_handlers(cx);
                let content = self.detail_content(&post_id, &handlers, &media_handlers, window, cx);
                return self
                    .frame(
                        div()
                            .id("post-detail-scroll")
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(theme_spacing(3.0))
                            .w_full()
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .children(content)
                            .into_any_element(),
                        window,
                        cx,
                    )
                    .into_any_element();
            }
        };
        let (ids, loading, fetching_more, has_next) = match post_store::feed(variant, cx) {
            Some(pages) => (
                pages.ids.clone(),
                pages.loading,
                pages.fetching_more,
                pages.next.is_some(),
            ),
            None => (Vec::new(), true, false, false),
        };
        let posts: Vec<Post> = ids
            .iter()
            .filter_map(|id| post_store::post(id, cx))
            .collect();
        if matches!(variant, FeedVariant::ForYou | FeedVariant::Friends) && self.composer.is_none()
        {
            let rest = self.rest.clone();
            let client_state = self.client_state.clone();
            let patch_messages = self.patch_messages.clone();
            let composer =
                cx.new(|cx| PostComposer::new(rest, client_state, patch_messages, window, cx));
            let subscription = cx.subscribe(&composer, move |list, _composer, event, cx| {
                let PostComposerEvent::Posted = event;
                post_store::refresh_feed(variant, &list.rest, cx);
            });
            self.composer = Some((composer, subscription));
        }
        self.footer = FooterState {
            loading,
            fetching_more,
            empty: posts.is_empty(),
        };
        let items: Vec<FeedItem> = posts
            .iter()
            .map(|post| FeedItem::Post(post.id.clone()))
            .chain(std::iter::once(FeedItem::Footer))
            .collect();
        crate::utils::list_splice::sync_list(&self.list_state, &mut self.items, items);
        self.close_comments_scrolled_away(&posts, cx);
        if has_next && !loading && !fetching_more && self.near_end(posts.len()) {
            post_store::fetch_more(variant, &self.rest, cx);
        }
        let viewport = self.viewport.clone();
        let list = div()
            .id(SharedString::from(format!(
                "post-list-scroll-{}",
                variant.key()
            )))
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                canvas(
                    move |bounds, _window, _cx| viewport.set(Some(bounds)),
                    |_bounds, _state, _window, _cx| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                list(self.list_state.clone(), cx.processor(Self::render_item))
                    .size_full()
                    .min_h_0(),
            )
            .into_any_element();
        let list = match self.composer.as_ref() {
            Some((composer, _subscription)) => {
                let drop_composer = composer.downgrade();
                div()
                    .id("post-list-drop-zone")
                    .group(DROP_ZONE_GROUP)
                    .relative()
                    .flex()
                    .flex_col()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .on_drop(move |paths: &ExternalPaths, _window, cx| {
                        let paths = paths.paths().to_vec();
                        let _ =
                            drop_composer.update(cx, |composer, cx| composer.add_files(paths, cx));
                    })
                    .child(
                        div().flex().justify_center().w_full().flex_none().child(
                            div()
                                .w_full()
                                .max_w(px(FEED_COLUMN_MAX_WIDTH))
                                .pb(theme_spacing(COMPOSER_BOTTOM_SPACING))
                                .child(composer.clone()),
                        ),
                    )
                    .child(list)
                    .child(crate::components::file_drop_zone::file_drop_overlay(
                        DROP_ZONE_GROUP,
                        cx,
                    ))
                    .into_any_element()
            }
            None => list,
        };
        self.frame(list, window, cx).into_any_element()
    }
}
