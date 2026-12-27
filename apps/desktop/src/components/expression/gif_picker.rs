use mutualzz_i18n::{t, t_args};
use mutualzz_ui::FocusOnMouseDown;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, ListAlignment, ListOffset, ListScrollEvent, ListState, ObjectFit, Pixels,
    SharedString, Window, canvas, div, hsla, list, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{GifPage, GifResult, GifTag, RestClient};
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, InputState, StyledTypography, surface,
};
use mutualzz_ui_core::{SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::scaled_image::scaled_img;
use crate::components::skeletons::page_skeletons::{TileGridSkeleton, tile_grid_skeleton};
use crate::stores::{account_settings_store, query_client};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(400);
const SEARCH_STALE_TIME: Duration = Duration::from_secs(5 * 60);
const END_REACHED_THRESHOLD: f32 = 300.0;
const GRID_GAP: f32 = 1.0;
const TILE_RADIUS: f32 = 6.0;
const TILE_HOVER_OPACITY: f32 = 0.85;
const FAVORITE_SIZE: f32 = 22.0;
const FAVORITE_OFFSET: f32 = 1.0;
const FAVORITE_RADIUS: f32 = 6.0;
const FAVORITE_ICON_SIZE: f32 = 14.0;
const TAG_HEIGHT: f32 = 100.0;
const TAG_RADIUS: f32 = 8.0;
const TAG_MEDIA_OPACITY: f32 = 0.85;
const TAG_MEDIA_HOVER_OPACITY: f32 = 0.7;
const TAG_LABEL_SIZE: f32 = 12.0;
const SEARCH_FONT_SIZE: f32 = 13.0;
const SEARCH_RADIUS: f32 = 8.0;
const SEARCH_ICON_SIZE: f32 = 14.0;
const CLEAR_ICON_SIZE: f32 = 12.0;
const LABEL_FONT_SIZE: f32 = 11.0;
const KLIPY_GIF_PREFIX: &str = "https://klipy.com/gifs/";
const LIST_OVERDRAW: f32 = 300.0;
const LIST_PADDING: f32 = 2.0;
const GRID_COLUMNS: usize = 2;
const TILE_DECODE_SIZE: f32 = super::emoji_picker::PICKER_WIDTH / GRID_COLUMNS as f32;

#[derive(Debug, Clone, PartialEq, Eq)]
enum GifListItem {
    Skeleton,
    Tags,
    FavoritesHeader,
    FavoriteRow(usize),
    SearchRow(usize),
    LoadingMore,
    Empty,
    BottomPadding,
}

pub enum GifPickerEvent {
    Selected(GifResult),
    ToggleFavorite(String),
}

pub struct GifPicker {
    focus_handle: FocusHandle,
    search_input: Entity<InputState>,
    rest: RestClient,
    debounced: String,
    generation: usize,
    viewing_favorites: bool,
    fetching_next: bool,
    list_state: ListState,
    items: Vec<GifListItem>,
    viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    favorites: Vec<String>,
    tags: Vec<GifTag>,
    gifs: Vec<GifResult>,
}

impl EventEmitter<GifPickerEvent> for GifPicker {}

impl Focusable for GifPicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn tags_key() -> QueryKey {
    QueryKey::new(["gifs", "tags"])
}

fn search_key(query: &str) -> QueryKey {
    QueryKey::new(["gifs", "search", query])
}

fn favorite_entry(gif: &GifResult) -> String {
    if gif.preview.is_empty() {
        gif.url.clone()
    } else {
        format!("{}|{}", gif.url, gif.preview)
    }
}

fn favorite_gif(entry: &str) -> GifResult {
    let mut parts = entry.split('|');
    let url = parts.next().unwrap_or_default().to_owned();
    let preview = parts.next().unwrap_or_default().to_owned();
    let slug = url.rsplit('/').next().unwrap_or_default().to_owned();
    GifResult {
        id: slug.clone(),
        slug,
        title: String::new(),
        url,
        preview,
        width: 0.0,
        height: 0.0,
    }
}

fn media_url(gif: &GifResult) -> String {
    let is_video = gif.url.contains("mp4");
    if is_video || !gif.preview.is_empty() {
        gif.preview.clone()
    } else {
        gif.url.clone()
    }
}

fn capitalize_words(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut characters = word.chars();
            match characters.next() {
                Some(first) => first.to_uppercase().chain(characters).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl GifPicker {
    pub fn new(rest: RestClient, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("chat:picker.searchKlipy")));
        cx.observe(&search_input, |picker, input, cx| {
            let search = input.read(cx).text().to_owned();
            picker.search_changed(search, cx);
        })
        .detach();
        let tags_rest = rest.clone();
        query_client::ensure(
            &tags_key(),
            QueryOptions::once(),
            move || {
                let rest = tags_rest.clone();
                async move { rest.gif_tags().await }
            },
            cx,
        );
        let list_state = ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW));
        let scrolled_picker = cx.weak_entity();
        list_state.set_scroll_handler(move |_event: &ListScrollEvent, _window, cx| {
            let _ = scrolled_picker.update(cx, |_picker, cx| cx.notify());
        });
        Self {
            focus_handle: cx.focus_handle(),
            search_input,
            rest,
            debounced: String::new(),
            generation: 0,
            viewing_favorites: false,
            fetching_next: false,
            list_state,
            items: Vec::new(),
            viewport: Rc::new(Cell::new(None)),
            favorites: Vec::new(),
            tags: Vec::new(),
            gifs: Vec::new(),
        }
    }

    fn search_changed(&mut self, search: String, cx: &mut Context<Self>) {
        self.list_state.scroll_to(ListOffset::default());
        if !search.is_empty() {
            self.viewing_favorites = false;
        }
        self.generation += 1;
        let generation = self.generation;
        cx.spawn(async move |picker, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = picker.update(cx, |picker, cx| {
                if picker.generation != generation {
                    return;
                }
                picker.debounced = search;
                picker.ensure_search(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn ensure_search(&self, cx: &mut App) {
        let query = self.debounced.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let rest = self.rest.clone();
        query_client::ensure(
            &search_key(&self.debounced),
            QueryOptions::stale_after(SEARCH_STALE_TIME),
            move || {
                let rest = rest.clone();
                let query = query.clone();
                async move { rest.search_gifs(&query, None).await }
            },
            cx,
        );
    }

    fn fetch_next_page(&mut self, next: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        let key = search_key(&self.debounced);
        let query = self.debounced.trim().to_owned();
        let rest = self.rest.clone();
        let request = gpui_tokio::Tokio::spawn_result(cx, async move {
            rest.search_gifs(&query, Some(&next)).await
        });
        cx.spawn(async move |picker, cx| {
            let result = request.await;
            let _ = picker.update(cx, |picker, cx| {
                picker.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<GifPage>(
                        &key,
                        |pages| {
                            pages.results.extend(page.results);
                            pages.next = page.next;
                        },
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.set_content("", window, cx));
    }

    fn gif_item(
        &self,
        gif: &GifResult,
        section: &str,
        favorited: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let media_url = media_url(gif);
        let group = SharedString::from(format!("gif-item-{section}-{}", gif.id));
        let selected = gif.clone();
        let entry = favorite_entry(gif);
        let warning = theme.colors.warning;
        let white = theme.colors.common.white;
        let tile_background = theme.colors.surface.solid();
        div()
            .relative()
            .group(group.clone())
            .child(
                mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("gif-tooltip-{section}-{}", gif.id)),
                    crate::components::tooltip::props(gif.title.clone()),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("gif-{section}-{}", gif.id)))
                        .transition_properties(
                            &[gpui::TransitionProperty::Opacity],
                            std::time::Duration::from_millis(100),
                            gpui::css_ease,
                        )
                        .flex()
                        .w_full()
                        .aspect_ratio(1.0)
                        .bg(tile_background)
                        .rounded(px(TILE_RADIUS))
                        .overflow_hidden()
                        .cursor_pointer()
                        .hover(|style| style.opacity(TILE_HOVER_OPACITY))
                        .on_click(cx.listener(move |_picker, _event, _window, cx| {
                            cx.emit(GifPickerEvent::Selected(selected.clone()));
                        }))
                        .when(!media_url.is_empty(), |tile| {
                            tile.child(
                                scaled_img(
                                    SharedString::from(format!("gif-media-{section}-{}", gif.id)),
                                    media_url,
                                    TILE_DECODE_SIZE,
                                )
                                .rounded(px(TILE_RADIUS))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                            )
                        }),
                ),
            )
            .child(
                div()
                    .absolute()
                    .top(theme_spacing(FAVORITE_OFFSET))
                    .right(theme_spacing(FAVORITE_OFFSET))
                    .child(
                        mutualzz_ui::Tooltip::new(
                            SharedString::from(format!(
                                "gif-favorite-tooltip-{section}-{}",
                                gif.id
                            )),
                            crate::components::tooltip::props(if favorited {
                                t("chat:favorites.remove")
                            } else {
                                t("chat:favorites.add")
                            }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!(
                                    "gif-favorite-{section}-{}",
                                    gif.id
                                )))
                                .transition_properties(
                                    &[gpui::TransitionProperty::Opacity],
                                    std::time::Duration::from_millis(100),
                                    gpui::css_ease,
                                )
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(FAVORITE_SIZE))
                                .rounded(px(FAVORITE_RADIUS))
                                .bg(hsla(0.0, 0.0, 0.0, 0.55))
                                .hover(|style| style.bg(hsla(0.0, 0.0, 0.0, 0.7)))
                                .cursor_pointer()
                                .when(!favorited, |button| {
                                    button
                                        .opacity(0.0)
                                        .group_hover(group.clone(), |style| style.opacity(1.0))
                                })
                                .on_click(cx.listener(move |_picker, _event, _window, cx| {
                                    cx.stop_propagation();
                                    cx.emit(GifPickerEvent::ToggleFavorite(entry.clone()));
                                }))
                                .child(
                                    Icon::new(IconName::Star)
                                        .weight(if favorited {
                                            Weight::Fill
                                        } else {
                                            Weight::Regular
                                        })
                                        .size(px(FAVORITE_ICON_SIZE))
                                        .color(if favorited { warning } else { white }),
                                ),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn grid_row(items: Vec<AnyElement>) -> AnyElement {
        let filler = GRID_COLUMNS - items.len().min(GRID_COLUMNS);
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(GRID_GAP))
            .px(theme_spacing(LIST_PADDING))
            .pb(theme_spacing(GRID_GAP))
            .children(
                items
                    .into_iter()
                    .map(|item| div().flex_1().min_w_0().child(item)),
            )
            .children((0..filler).map(|_| div().flex_1()))
            .into_any_element()
    }

    fn is_favorited(&self, gif: &GifResult) -> bool {
        self.favorites
            .iter()
            .any(|favorite| favorite.starts_with(&format!("{KLIPY_GIF_PREFIX}{}", gif.slug)))
    }

    fn tag_tiles(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut tiles = Vec::new();
        if let Some(first) = self.favorites.first() {
            let preview = first.split('|').nth(1).unwrap_or_default().to_owned();
            tiles.push(self.tag_item(
                "favorites".to_owned(),
                GifTag {
                    name: t("chat:picker.favorites").to_owned(),
                    preview,
                },
                |picker, _window, cx| {
                    picker.viewing_favorites = true;
                    cx.notify();
                },
                cx,
            ));
        }
        for tag in self.tags.clone() {
            let name = tag.name.clone();
            tiles.push(self.tag_item(
                tag.name.clone(),
                tag,
                move |picker, window, cx| {
                    let name = name.clone();
                    picker
                        .search_input
                        .update(cx, |input, cx| input.set_content(name, window, cx));
                },
                cx,
            ));
        }
        tiles
    }

    fn render_item(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.items.get(index).cloned() else {
            return div().into_any_element();
        };
        let content = match item {
            GifListItem::Skeleton => div()
                .px(theme_spacing(LIST_PADDING))
                .child(tile_grid_skeleton(TileGridSkeleton::new(
                    "gif-picker-loading",
                    mutualzz_i18n::t("chat:loading"),
                )))
                .into_any_element(),
            GifListItem::Tags => {
                let tiles = self.tag_tiles(cx);
                div()
                    .pt(theme_spacing(1.0))
                    .pb(theme_spacing(2.0))
                    .px(theme_spacing(LIST_PADDING))
                    .child(self.grid(tiles))
                    .into_any_element()
            }
            GifListItem::FavoritesHeader => div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(theme_spacing(1.5))
                .pt(theme_spacing(1.5))
                .px(theme_spacing(LIST_PADDING + 0.5))
                .pb(theme_spacing(2.0))
                .child(section_label(&t("chat:picker.favorites"), cx))
                .into_any_element(),
            GifListItem::FavoriteRow(row) => {
                let entries: Vec<String> = self
                    .favorites
                    .iter()
                    .skip(row * GRID_COLUMNS)
                    .take(GRID_COLUMNS)
                    .cloned()
                    .collect();
                let tiles = entries
                    .iter()
                    .map(|entry| self.gif_item(&favorite_gif(entry), "favorites", true, cx))
                    .collect();
                Self::grid_row(tiles)
            }
            GifListItem::SearchRow(row) => {
                let gifs: Vec<GifResult> = self
                    .gifs
                    .iter()
                    .skip(row * GRID_COLUMNS)
                    .take(GRID_COLUMNS)
                    .cloned()
                    .collect();
                let tiles = gifs
                    .iter()
                    .map(|gif| {
                        let favorited = self.is_favorited(gif);
                        self.gif_item(gif, "search", favorited, cx)
                    })
                    .collect();
                Self::grid_row(tiles)
            }
            GifListItem::LoadingMore => {
                centered_message(t("chat:picker.loadingMore").to_owned(), 4.0, cx)
            }
            GifListItem::Empty => centered_message(
                t_args("chat:picker.noGifsFor", &[("query", &self.debounced)]),
                10.0,
                cx,
            ),
            GifListItem::BottomPadding => div().h(theme_spacing(LIST_PADDING)).into_any_element(),
        };
        div().w_full().child(content).into_any_element()
    }

    fn near_end(&self) -> bool {
        let Some(last_index) = self
            .items
            .iter()
            .rposition(|item| matches!(item, GifListItem::SearchRow(_)))
        else {
            return false;
        };
        let (Some(viewport), Some(item)) = (
            self.viewport.get(),
            self.list_state.bounds_for_item(last_index),
        ) else {
            return false;
        };
        f32::from(item.top() - viewport.bottom()) <= END_REACHED_THRESHOLD
    }

    fn grid(&self, items: Vec<AnyElement>) -> AnyElement {
        let mut items = items.into_iter().peekable();
        let mut rows = Vec::new();
        while items.peek().is_some() {
            let row: Vec<AnyElement> = items.by_ref().take(2).collect();
            let filler = 2 - row.len();
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(GRID_GAP))
                    .children(
                        row.into_iter()
                            .map(|item| div().flex_1().min_w_0().child(item)),
                    )
                    .children((0..filler).map(|_| div().flex_1())),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(GRID_GAP))
            .children(rows)
            .into_any_element()
    }

    fn tag_item(
        &self,
        id: String,
        tag: GifTag,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group = SharedString::from(format!("gif-tag-{id}"));
        let theme = cx.theme();
        div()
            .id(SharedString::from(format!("gif-tag-button-{id}")))
            .group(group.clone())
            .relative()
            .h(px(TAG_HEIGHT))
            .rounded(px(TAG_RADIUS))
            .overflow_hidden()
            .cursor_pointer()
            .bg(theme.colors.surface.solid())
            .on_click(cx.listener(move |picker, _event, window, cx| on_click(picker, window, cx)))
            .when(!tag.preview.is_empty(), |button| {
                button.child(
                    div()
                        .absolute()
                        .inset_0()
                        .id("tag-media")
                        .transition_properties(
                            &[gpui::TransitionProperty::Opacity],
                            std::time::Duration::from_millis(150),
                            gpui::css_ease,
                        )
                        .opacity(TAG_MEDIA_OPACITY)
                        .group_hover(group.clone(), |style| {
                            style.opacity(TAG_MEDIA_HOVER_OPACITY)
                        })
                        .child(
                            scaled_img(
                                SharedString::from(format!("gif-tag-media-{}", tag.name)),
                                tag.preview.clone(),
                                TILE_DECODE_SIZE,
                            )
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                        ),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(TAG_LABEL_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.typography.colors.primary)
                    .child(capitalize_words(&tag.name)),
            )
            .into_any_element()
    }
}

fn section_label(text: &str, cx: &App) -> AnyElement {
    div()
        .text_size(px(LABEL_FONT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().typography.colors.muted)
        .letter_spacing(gpui::LetterSpacing::Em(0.05))
        .child(text.to_uppercase())
        .into_any_element()
}

fn centered_message(text: String, padding: f32, cx: &App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .py(theme_spacing(padding))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(text),
        )
        .into_any_element()
}

impl Render for GifPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.search_input.read(cx).text().to_owned();
        let favorites = account_settings_store::messages(cx).favorite_gifs.clone();
        let tags = query_client::data::<Vec<GifTag>>(&tags_key(), cx).cloned();
        let has_query = !self.debounced.trim().is_empty();
        let key = search_key(&self.debounced);
        let page = has_query
            .then(|| query_client::data::<GifPage>(&key, cx).cloned())
            .flatten();
        let is_loading = has_query && page.is_none() && query_client::state(&key, cx).is_fetching;
        let show_tags = !has_query && tags.as_ref().is_some_and(|tags| !tags.is_empty());
        let theme = cx.theme().clone();

        self.favorites = favorites;
        self.tags = tags.clone().unwrap_or_default();
        self.gifs = page
            .as_ref()
            .map(|page| page.results.clone())
            .unwrap_or_default();
        let mut items = Vec::new();
        if is_loading {
            items.push(GifListItem::Skeleton);
        } else {
            if show_tags && !self.viewing_favorites {
                items.push(GifListItem::Tags);
            }
            if self.viewing_favorites {
                items.push(GifListItem::FavoritesHeader);
                items.extend(
                    (0..self.favorites.len().div_ceil(GRID_COLUMNS)).map(GifListItem::FavoriteRow),
                );
            }
            if !self.viewing_favorites && has_query && !self.gifs.is_empty() {
                items.extend(
                    (0..self.gifs.len().div_ceil(GRID_COLUMNS)).map(GifListItem::SearchRow),
                );
                if self.fetching_next {
                    items.push(GifListItem::LoadingMore);
                }
            } else if !self.debounced.is_empty() && !self.viewing_favorites {
                items.push(GifListItem::Empty);
            }
        }
        items.push(GifListItem::BottomPadding);
        crate::utils::list_splice::sync_list(&self.list_state, &mut self.items, items);

        if let Some(next) = page.as_ref().and_then(|page| page.next.clone())
            && !self.viewing_favorites
            && !self.fetching_next
            && self.near_end()
        {
            self.fetch_next_page(next, cx);
        }

        div()
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .pt(theme_spacing(2.0))
                    .px(theme_spacing(2.0))
                    .pb(theme_spacing(1.5))
                    .when(!search.is_empty() || self.viewing_favorites, |row| {
                        row.child(
                            IconButton::new(
                                "gif-picker-back",
                                Icon::new(IconName::ArrowLeft),
                                icon_button::default_props(cx),
                            )
                            .on_click(cx.listener(
                                |picker, _event, window, cx| {
                                    picker.clear_search(window, cx);
                                    picker.viewing_favorites = false;
                                    cx.notify();
                                },
                            )),
                        )
                    })
                    .child(
                        surface(
                            div()
                                .flex()
                                .flex_row()
                                .flex_1()
                                .items_center()
                                .gap(theme_spacing(1.5))
                                .px(theme_spacing(2.5))
                                .py(theme_spacing(1.5))
                                .rounded(px(SEARCH_RADIUS)),
                            theme.colors.surface.resolve().into(),
                        )
                        .focus_on_mouse_down(self.search_input.read(cx).focus_handle(cx))
                        .child(
                            Icon::new(IconName::MagnifyingGlass)
                                .size(px(SEARCH_ICON_SIZE))
                                .color(theme.typography.colors.muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(SEARCH_FONT_SIZE))
                                .text_color(theme.typography.colors.primary)
                                .on_key_down(cx.listener(
                                    |picker, event: &KeyDownEvent, window, cx| {
                                        if event.keystroke.key == "escape" {
                                            picker.clear_search(window, cx);
                                            window.focus(&picker.focus_handle, cx);
                                        }
                                    },
                                ))
                                .child(self.search_input.clone()),
                        )
                        .when(!search.is_empty(), |wrapper| {
                            wrapper.child(
                                IconButton::new(
                                    "gif-picker-clear-search",
                                    Icon::new(IconName::X).size(px(CLEAR_ICON_SIZE)),
                                    IconButtonProps {
                                        size: SizeValue::Pixels(CLEAR_ICON_SIZE),
                                        padding: px(2.0),
                                        variant: Variant::Plain,
                                        ..icon_button::default_props(cx)
                                    },
                                )
                                .on_click(cx.listener(
                                    |picker, _event, window, cx| {
                                        picker.clear_search(window, cx);
                                    },
                                )),
                            )
                        }),
                    ),
            )
            .child({
                let viewport = self.viewport.clone();
                div()
                    .id("gif-picker-scroll")
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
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
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorite_entries_round_trip() {
        let gif = favorite_gif("https://klipy.com/gifs/happy-cat|https://p/cat.webp");
        assert_eq!(gif.slug, "happy-cat");
        assert_eq!(gif.preview, "https://p/cat.webp");
        assert_eq!(
            favorite_entry(&gif),
            "https://klipy.com/gifs/happy-cat|https://p/cat.webp"
        );
        assert_eq!(capitalize_words("happy birthday"), "Happy Birthday");
    }
}

#[cfg(test)]
mod render_tests {
    use gpui::{TestAppContext, div, px};

    use super::*;

    const FAVORITES: [&str; 3] = [
        "https://static.klipy.com/a.mp4|https://static.klipy.com/a.gif",
        "https://static.klipy.com/b.mp4|https://static.klipy.com/b.gif",
        "https://klipy.com/gifs/c|https://static.klipy.com/c.gif",
    ];

    struct Host {
        picker: Entity<GifPicker>,
    }

    impl Render for Host {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(400.0))
                .h(px(400.0))
                .child(self.picker.clone())
        }
    }

    fn tags() -> Vec<GifTag> {
        (0..20)
            .map(|index| GifTag {
                name: format!("tag {index}"),
                preview: String::new(),
            })
            .collect()
    }

    fn open_picker(
        cx: &mut TestAppContext,
        viewing_favorites: bool,
        tags_loaded: bool,
    ) -> (Entity<GifPicker>, &mut gpui::VisualTestContext) {
        cx.update(|cx| {
            mutualzz_ui::init(cx);
            gpui_tokio::init(cx);
            query_client::init(cx);
            account_settings_store::init(cx);
            let mut messages = account_settings_store::messages(cx).clone();
            messages.favorite_gifs = FAVORITES.iter().map(|entry| entry.to_string()).collect();
            account_settings_store::set_messages(messages, cx);
            if tags_loaded {
                query_client::set_data(&tags_key(), tags(), QueryOptions::once(), cx);
            }
        });
        let silent_server = Box::leak(Box::new(
            std::net::TcpListener::bind("127.0.0.1:0").expect("listener"),
        ));
        let server_url = format!("http://{}", silent_server.local_addr().expect("address"));
        let rest = RestClient::new(server_url.clone(), server_url, "").expect("rest client");
        let (host, cx) = cx.add_window_view(|_window, cx| Host {
            picker: cx.new(|cx| {
                let mut picker = GifPicker::new(rest, cx);
                picker.viewing_favorites = viewing_favorites;
                picker
            }),
        });
        for _ in 0..4 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let picker = host.read_with(cx, |host, _cx| host.picker.clone());
        (picker, cx)
    }

    #[gpui::test]
    fn favorite_rows_have_square_tiles(cx: &mut TestAppContext) {
        let (picker, cx) = open_picker(cx, true, true);
        let (items, list_state) = picker.read_with(cx, |picker, _cx| {
            (picker.items.clone(), picker.list_state.clone())
        });
        let row_index = items
            .iter()
            .position(|item| *item == GifListItem::FavoriteRow(0))
            .expect("favorite row");
        let bounds = list_state.bounds_for_item(row_index).expect("row laid out");
        assert!(bounds.size.height > px(100.0), "row is {bounds:?}");
    }

    #[gpui::test]
    fn picker_opens_at_the_top(cx: &mut TestAppContext) {
        let (picker, cx) = open_picker(cx, false, false);
        cx.update(|_window, cx| {
            query_client::set_data(&tags_key(), tags(), QueryOptions::once(), cx);
        });
        for _ in 0..4 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let list_state = picker.read_with(cx, |picker, _cx| picker.list_state.clone());
        let scroll = list_state.logical_scroll_top();
        assert_eq!(scroll.item_ix, 0, "{scroll:?}");
        assert_eq!(scroll.offset_in_item, px(0.0), "{scroll:?}");
    }
}
