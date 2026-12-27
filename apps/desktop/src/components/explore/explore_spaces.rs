use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, SharedString, Task,
    WeakEntity, Window, canvas, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::discovery::{
    ANY_LANGUAGE, DiscoverableSpacesPage, EXPLORE_SORTS, ExploreFilters, explore_grid_columns,
    next_explore_offset,
};
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::space_profile::space_language_options;
use mutualzz_client::staff::USER_SEARCH_DEBOUNCE_MS;
use mutualzz_client::{ClientState, RestClient, rest_message};
use mutualzz_i18n::t;
use mutualzz_protocol::SpaceTrait;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing, with_alpha,
};

use super::explore_space_card::{ExploreSpaceCardProps, explore_space_card};
use crate::components::icon_button;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::space::space_game_icon::{space_game_icon, space_game_name};
use crate::components::space::space_trait_pill::space_trait_pill_with_end;
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 1200.0;
const SORT_SELECT_WIDTH: f32 = 180.0;
const LANGUAGE_SELECT_WIDTH: f32 = 200.0;
const CHIP_GAME_ICON_SIZE: f32 = 22.0;
const CHIP_BACKGROUND_ALPHA: u8 = 10;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;
const GRID_GAP: f32 = 2.0;

type ExplorePages = Vec<DiscoverableSpacesPage>;

pub struct ExploreSpaces {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    state: Entity<ClientState>,
    search_input: Entity<InputState>,
    filters: ExploreFilters,
    grid_width: f32,
    fetching_next: bool,
    joining: HashSet<String>,
    _debounce: Task<()>,
}

impl ExploreSpaces {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        state: Entity<ClientState>,
        featured: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:explore.search")));
        cx.subscribe(
            &search_input,
            |explore, input, event: &InputStateEvent, cx| {
                if *event != InputStateEvent::Edited {
                    return;
                }
                let query = input.read(cx).text().trim().to_owned();
                explore.query_changed(query, cx);
            },
        )
        .detach();
        let explore = Self {
            chat,
            rest,
            state,
            search_input,
            filters: ExploreFilters::new(featured),
            grid_width: 0.0,
            fetching_next: false,
            joining: HashSet::new(),
            _debounce: Task::ready(()),
        };
        explore.ensure_spaces(cx);
        explore
    }

    fn key(&self) -> QueryKey {
        QueryKey::new(self.filters.key_parts())
    }

    fn ensure_spaces(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let filters = self.filters.clone();
        query_client::ensure_finished(
            &self.key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let filters = filters.clone();
                async move { rest.discovery_spaces(&filters, 0).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn update_filters(&mut self, change: impl FnOnce(&mut ExploreFilters), cx: &mut Context<Self>) {
        change(&mut self.filters);
        self.fetching_next = false;
        self.ensure_spaces(cx);
        cx.notify();
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        self._debounce = cx.spawn(async move |explore, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(USER_SEARCH_DEBOUNCE_MS))
                .await;
            let _ = explore.update(cx, |explore, cx| {
                explore.update_filters(|filters| filters.query = query, cx);
            });
        });
    }

    fn select_trait(&mut self, space_trait: SpaceTrait, cx: &mut Context<Self>) {
        self.update_filters(|filters| filters.space_trait = Some(space_trait), cx);
    }

    fn select_game(&mut self, game_id: String, cx: &mut Context<Self>) {
        self.update_filters(|filters| filters.game_id = Some(game_id), cx);
    }

    fn fetch_next_page(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let key = self.key();
        let filters = self.filters.clone();
        let rest = self.rest.clone();
        crate::components::staff::spawn_staff_request(
            async move { rest.discovery_spaces(&filters, offset).await },
            move |explore: &mut Self, result, cx| {
                explore.fetching_next = false;
                match result {
                    Ok(page) => query_client::update_data::<ExplorePages>(
                        &key,
                        |pages| pages.push(page),
                        cx,
                    ),
                    Err(error) => toast::show_error(rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn join(&mut self, space_id: String, cx: &mut Context<Self>) {
        if !self.joining.insert(space_id.clone()) {
            return;
        }
        cx.notify();
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        crate::components::staff::spawn_staff_request(
            async move { rest.join_discoverable_space(&request_space_id).await },
            move |explore: &mut Self, result, cx| {
                explore.joining.remove(&space_id);
                match result {
                    Ok(()) => {
                        let _ = explore
                            .chat
                            .update(cx, |chat, cx| chat.finish_discovery_join(space_id, cx));
                    }
                    Err(error) => toast::show_error(rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn search_row(&self, breakpoint: Breakpoint, cx: &mut Context<Self>) -> AnyElement {
        let sort_page = cx.weak_entity();
        let language_page = cx.weak_entity();
        let sort_options: Vec<SelectOption> = EXPLORE_SORTS
            .iter()
            .map(|sort| SelectOption {
                value: SharedString::new_static(sort),
                label: t(&format!("space:explore.sort.{sort}")).into(),
                variant: None,
                content: None,
            })
            .collect();
        let language_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: SharedString::new_static(ANY_LANGUAGE),
            label: t("space:explore.anyLanguage").into(),
            variant: None,
            content: None,
        })
        .chain(
            space_language_options(None)
                .into_iter()
                .map(|(code, name)| SelectOption {
                    value: code.into(),
                    label: name.into(),
                    variant: None,
                    content: None,
                }),
        )
        .collect();
        let select_props = || SelectProps {
            color: Color::Neutral.into(),
            variant: Variant::Outlined,
            ..SelectProps::default()
        };
        let stacked = matches!(breakpoint, Breakpoint::Xs | Breakpoint::Sm);
        div()
            .flex()
            .gap(theme_spacing(1.5))
            .map(|row| {
                if stacked {
                    row.flex_col()
                } else {
                    row.flex_row().items_center()
                }
            })
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(
                        "explore-search",
                        &self.search_input,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .gap(theme_spacing(1.5))
                    .child(
                        div().w(px(SORT_SELECT_WIDTH)).child(
                            Select::new(
                                "explore-sort",
                                select_props(),
                                sort_options,
                                Some(self.filters.sort.clone().into()),
                            )
                            .aria_label(t("space:explore.sortLabel"))
                            .on_change(move |sort, _window, cx| {
                                let _ = sort_page.update(cx, |explore, cx| {
                                    explore.update_filters(
                                        |filters| filters.sort = sort.to_string(),
                                        cx,
                                    )
                                });
                            }),
                        ),
                    )
                    .child(
                        div().w(px(LANGUAGE_SELECT_WIDTH)).child(
                            Select::new(
                                "explore-language",
                                select_props(),
                                language_options,
                                Some(
                                    self.filters
                                        .locale
                                        .clone()
                                        .unwrap_or_else(|| ANY_LANGUAGE.to_owned())
                                        .into(),
                                ),
                            )
                            .aria_label(t("space:explore.languageLabel"))
                            .on_change(move |locale, _window, cx| {
                                let locale =
                                    (locale.as_ref() != ANY_LANGUAGE).then(|| locale.to_string());
                                let _ = language_page.update(cx, |explore, cx| {
                                    explore.update_filters(|filters| filters.locale = locale, cx)
                                });
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn clear_button(
        &self,
        id: &'static str,
        clear: impl Fn(&mut ExploreFilters) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        IconButton::new(
            id,
            Icon::new(IconName::X),
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("space:explore.clearFilter"))
        .on_click(
            cx.listener(move |explore, _event, _window, cx| explore.update_filters(&clear, cx)),
        )
        .into_any_element()
    }

    fn filter_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.filters.space_trait.is_none() && self.filters.game_id.is_none() {
            return None;
        }
        let neutral = cx.theme().colors.neutral;
        let trait_chip = self.filters.space_trait.clone().map(|space_trait| {
            let clear = self.clear_button(
                "explore-clear-trait",
                |filters| filters.space_trait = None,
                cx,
            );
            space_trait_pill_with_end(&space_trait, Some(clear), &self.rest, cx)
        });
        let game_chip = self.filters.game_id.clone().map(|game_id| {
            let clear =
                self.clear_button("explore-clear-game", |filters| filters.game_id = None, cx);
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .rounded_full()
                .py(theme_spacing(0.5))
                .pl(theme_spacing(0.5))
                .pr(theme_spacing(0.75))
                .bg(with_alpha(neutral, CHIP_BACKGROUND_ALPHA))
                .child(space_game_icon(
                    &game_id,
                    CHIP_GAME_ICON_SIZE,
                    &self.rest,
                    cx,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::MEDIUM)
                        .child(space_game_name(&game_id, cx)),
                )
                .child(clear)
        });
        Some(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(theme_spacing(1.0))
                .children(trait_chip)
                .children(game_chip)
                .into_any_element(),
        )
    }

    fn grid(
        &self,
        pages: &ExplorePages,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let gap = theme_spacing(GRID_GAP);
        let columns = explore_grid_columns(self.grid_width, f32::from(gap));
        let membership: HashSet<String> = self
            .state
            .read(cx)
            .spaces
            .iter()
            .map(|space| space.id.clone())
            .collect();
        let explore = cx.weak_entity();
        let cards: Vec<AnyElement> = pages
            .iter()
            .flat_map(|page| page.spaces.iter())
            .map(|space| {
                let space_id = space.space.id.clone();
                let is_member = membership.contains(&space_id);
                let trait_page = explore.clone();
                let game_page = explore.clone();
                let action_page = explore.clone();
                let action_chat = self.chat.clone();
                let action_space_id = space_id.clone();
                explore_space_card(
                    ExploreSpaceCardProps {
                        space,
                        is_member,
                        joining: self.joining.contains(&space_id),
                        on_select_trait: Rc::new(move |space_trait, _window, cx| {
                            let _ = trait_page
                                .update(cx, |explore, cx| explore.select_trait(space_trait, cx));
                        }),
                        on_select_game: Rc::new(move |game_id, _window, cx| {
                            let _ = game_page
                                .update(cx, |explore, cx| explore.select_game(game_id, cx));
                        }),
                        on_action: Rc::new(move |window, cx| {
                            if is_member {
                                let space_id = action_space_id.clone();
                                let _ = action_chat.update(cx, |chat, cx| {
                                    chat.navigate(AppRoute::SpaceHome(space_id), window, cx)
                                });
                            } else {
                                let space_id = action_space_id.clone();
                                let _ = action_page
                                    .update(cx, |explore, cx| explore.join(space_id, cx));
                            }
                        }),
                    },
                    &self.rest,
                    window,
                    cx,
                )
            })
            .collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let mut row_cards: Vec<AnyElement> = cards.by_ref().take(columns).collect();
            while row_cards.len() < columns {
                row_cards.push(div().into_any_element());
            }
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .gap(gap)
                    .children(
                        row_cards
                            .into_iter()
                            .map(|card| div().flex().flex_1().min_w_0().child(card)),
                    )
                    .into_any_element(),
            );
        }
        let measure_page = cx.weak_entity();
        let measured_width = self.grid_width;
        div()
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .gap(gap)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let width = f32::from(bounds.size.width);
                        if (width - measured_width).abs() < 0.5 {
                            return;
                        }
                        let measure_page = measure_page.clone();
                        window.defer(cx, move |_window, cx| {
                            let _ = measure_page.update(cx, |explore, cx| {
                                explore.grid_width = width;
                                cx.notify();
                            });
                        });
                    },
                    |_bounds, _state, _window, _cx| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(0.0)),
            )
            .children(rows)
            .into_any_element()
    }
}

impl Render for ExploreSpaces {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let muted = cx.theme().typography.colors.muted;
        let danger = cx.theme().colors.danger;
        let key = self.key();
        let pages = query_client::data::<ExplorePages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let query_state = query_client::state(&key, cx);
        let is_fetching = query_state.is_fetching;
        let error = query_state.error.clone();
        let next_offset = next_explore_offset(&pages);
        let has_spaces = pages.iter().any(|page| !page.spaces.is_empty());
        let featured = self.filters.featured;
        let has_filters = self.filters.has_filters();
        let padding = match breakpoint {
            Breakpoint::Xs => theme_spacing(2.0),
            _ => theme_spacing(4.0),
        };
        let search_row = self.search_row(breakpoint, cx);
        let chips = self.filter_chips(cx);
        let grid = has_spaces.then(|| self.grid(&pages, window, cx));

        div()
            .id("explore-spaces-scroll")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .items_center()
            .px(padding)
            .py(padding)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .w_full()
                    .max_w(px(CONTENT_MAX_WIDTH))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::H5)
                                    .font_weight(FontWeight::BOLD)
                                    .child(if featured {
                                        t("space:explore.featuredTitle")
                                    } else {
                                        t("space:explore.title")
                                    }),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(muted)
                                    .child(if featured {
                                        t("space:explore.featuredDescription")
                                    } else {
                                        t("space:explore.description")
                                    }),
                            ),
                    )
                    .child(search_row)
                    .children(chips)
                    .when(is_fetching && !has_spaces, |column| {
                        column.child(list_skeleton(
                            "explore-skeleton",
                            mutualzz_i18n::t("space:explore.loading"),
                            SKELETON_COUNT,
                            ListRowSkeletonProps {
                                lines: SKELETON_LINES,
                                ..ListRowSkeletonProps::default()
                            },
                            cx,
                        ))
                    })
                    .when_some(error.clone(), |column, error| {
                        column.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(danger)
                                .child(error),
                        )
                    })
                    .when(!is_fetching && error.is_none() && !has_spaces, |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(theme_spacing(0.5))
                                .py(theme_spacing(6.0))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyMd)
                                        .font_weight(FontWeight::BOLD)
                                        .child(if has_filters {
                                            t("space:explore.noResults")
                                        } else {
                                            t("space:explore.empty")
                                        }),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(muted)
                                        .child(if has_filters {
                                            t("space:explore.noResultsHint")
                                        } else {
                                            t("space:explore.emptyHint")
                                        }),
                                ),
                        )
                    })
                    .children(grid)
                    .when_some(next_offset, |column, offset| {
                        column.child(
                            div().flex().justify_center().child(
                                Button::new(
                                    "explore-load-more",
                                    if self.fetching_next {
                                        t("space:explore.loading")
                                    } else {
                                        t("space:explore.loadMore")
                                    },
                                    ButtonProps {
                                        color: Color::Neutral.into(),
                                        variant: Variant::Soft,
                                        disabled: self.fetching_next,
                                        ..crate::components::button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    move |explore, _event, _window, cx| {
                                        explore.fetch_next_page(offset, cx)
                                    },
                                )),
                            ),
                        )
                    }),
            )
    }
}

pub fn explore_page_entity(
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    state: Entity<ClientState>,
    featured: bool,
    cx: &mut App,
) -> Entity<ExploreSpaces> {
    cx.new(|cx| ExploreSpaces::new(chat, rest, state, featured, cx))
}
