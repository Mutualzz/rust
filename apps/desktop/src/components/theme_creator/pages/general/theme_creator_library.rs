use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};
use mutualzz_client::fonts::library::LibrarySort;
use mutualzz_client::theme_creator::{ThemeCreatorLoadedType, base_theme, sort_themes};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ApiTheme, ApiThemeColors, ApiThemeTypography, ApiThemeTypographyColors};
use mutualzz_themes::{
    BUILT_IN_THEME_SNAPSHOTS, ThemeCollection, built_in_theme_definition_by_id, theme_collection,
};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{
    Color, Size, SizeValue, ThemeKind, TypographyLevel, Variant, theme_spacing,
};

use super::super::super::{LibraryStyle, LibraryTab, ThemeCreatorPage};
use super::super::page_stack;
use crate::components::button;
use crate::components::font_picker::font_library_browser::FontLibraryBrowser;
use crate::components::theme_library::use_theme_library::{
    ThemeLibraryFilters, ensure_theme_library, theme_library_pages,
};
use crate::components::theme_list::{
    GRID_GAP, ThemeListState, ThemeRow, ThemeRowDelete, theme_filter_buttons, theme_group,
    theme_row, theme_search_input,
};
use crate::stores::draft_store::DraftStore;
use crate::stores::{theme_creator_store, theme_store};

const LIBRARY_ID: &str = "theme-creator-library";
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(400);
const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

fn built_in_api_themes() -> Vec<ApiTheme> {
    BUILT_IN_THEME_SNAPSHOTS
        .iter()
        .filter_map(|snapshot| {
            let colors: ApiThemeColors = serde_json::from_str(snapshot.colors_json).ok()?;
            let typography_colors: ApiThemeTypographyColors =
                serde_json::from_str(snapshot.typography_colors_json).ok()?;
            let definition = built_in_theme_definition_by_id(snapshot.id);
            let base = BASE_THEME_IDS
                .contains(&snapshot.id)
                .then(|| base_theme(snapshot.id == "baseDark"));
            Some(ApiTheme {
                id: snapshot.id.to_owned(),
                name: snapshot.name.to_owned(),
                description: definition
                    .map(|definition| definition.description.to_owned())
                    .or_else(|| base.as_ref().and_then(|base| base.description.clone())),
                adaptive: definition.is_some_and(|definition| definition.adaptive),
                kind: snapshot.kind.to_owned(),
                style: snapshot.style.to_owned(),
                colors,
                typography: ApiThemeTypography {
                    font_family: None,
                    colors: typography_colors,
                    levels: None,
                },
                author_id: None,
                space_id: None,
                background_image: None,
                wallpaper: None,
                visibility: None,
                status: None,
                use_count: None,
                remixed_from_id: None,
                author: None,
            })
        })
        .collect()
}

impl ThemeCreatorPage {
    fn library_delete(
        &self,
        theme: &ApiTheme,
        source: ThemeCreatorLoadedType,
        cx: &mut Context<Self>,
    ) -> Option<ThemeRowDelete> {
        let theme = theme.clone();
        match source {
            ThemeCreatorLoadedType::Draft => Some(ThemeRowDelete {
                label: t("settings:themeCreator.actions.deleteDraft"),
                on_delete: Rc::new(move |_window, cx| {
                    cx.global_mut::<DraftStore>().delete_theme_draft(&theme);
                    cx.refresh_windows();
                }),
            }),
            ThemeCreatorLoadedType::Custom => {
                let page = cx.weak_entity();
                Some(ThemeRowDelete {
                    label: t("settings:themeCreator.actions.deleteTheme"),
                    on_delete: Rc::new(move |_window, cx| {
                        let theme_id = theme.id.clone();
                        let _ = page.update(cx, |page, cx| page.delete_theme(theme_id, cx));
                    }),
                })
            }
            ThemeCreatorLoadedType::Default | ThemeCreatorLoadedType::Library => None,
        }
    }

    fn library_row(
        &self,
        theme: &ApiTheme,
        source: ThemeCreatorLoadedType,
        detail: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = source != ThemeCreatorLoadedType::Default
            && theme_creator_store::read(cx).values.id == theme.id;
        let row_theme = match source {
            ThemeCreatorLoadedType::Default => theme_store::find_theme(&theme.id).cloned(),
            ThemeCreatorLoadedType::Draft
            | ThemeCreatorLoadedType::Custom
            | ThemeCreatorLoadedType::Library => Some(theme_store::build_custom_theme(theme)),
        };
        let delete = self.library_delete(theme, source, cx);
        let open_theme = theme.clone();
        theme_row(
            ThemeRow {
                id: format!("{LIBRARY_ID}-{}-{}", source.value(), theme.id).into(),
                name: theme.name.clone().into(),
                description: theme.description.clone().unwrap_or_default().into(),
                theme: row_theme,
                selected,
                detail: detail.map(Into::into),
            },
            move |_window, cx| {
                theme_creator_store::update(cx, |state| state.open_theme(&open_theme, source));
            },
            delete,
            window,
            cx,
        )
    }

    fn sync_library_search(&mut self, search: &str, cx: &mut Context<Self>) {
        if self.library_search_seen == search {
            return;
        }
        self.library_search_seen = search.to_owned();
        let query = search.to_owned();
        self.library_debounce = cx.spawn(async move |page, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = page.update(cx, |page, cx| {
                if page.library_query != query {
                    page.library_query = query;
                    page.library_page_count = 1;
                    cx.notify();
                }
            });
        });
    }

    fn library_style_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let buttons = LibraryStyle::ALL.map(|option| {
            let page = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{LIBRARY_ID}-style-{}", option.id())),
                t(option.label_key()),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if option == self.library_style {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = page.update(cx, |page, cx| {
                    if page.library_style != option {
                        page.library_style = option;
                        page.library_page_count = 1;
                        cx.notify();
                    }
                });
            })
        });
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(0.75))
            .children(buttons)
            .into_any_element()
    }

    fn library_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let buttons = LibraryTab::ALL.map(|option| {
            let page = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{LIBRARY_ID}-tab-{}", option.id())),
                t(option.label_key()),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if option == self.library_tab {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = page.update(cx, |page, cx| {
                    page.library_tab = option;
                    cx.notify();
                });
            })
        });
        div()
            .flex()
            .flex_row()
            .gap(theme_spacing(0.75))
            .children(buttons)
            .into_any_element()
    }

    fn community_group(
        &self,
        themes: Vec<ApiTheme>,
        has_next_page: bool,
        is_fetching_next_page: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sort_buttons = LibrarySort::ALL.map(|option| {
            let page = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{LIBRARY_ID}-sort-{}", option.value())),
                t(option.label_key()),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if option == self.library_sort {
                        Variant::Soft
                    } else {
                        Variant::Plain
                    },
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = page.update(cx, |page, cx| {
                    if page.library_sort != option {
                        page.library_sort = option;
                        page.library_page_count = 1;
                        cx.notify();
                    }
                });
            })
        });
        let rows: Vec<AnyElement> = themes
            .iter()
            .map(|theme| {
                let mut detail_parts: Vec<String> = Vec::new();
                if let Some(author) = &theme.author {
                    detail_parts.push(author.display_name().to_owned());
                }
                detail_parts.push(t_args(
                    "settings:fonts.uses",
                    &[("count", &theme.use_count.unwrap_or_default().to_string())],
                ));
                self.library_row(
                    theme,
                    ThemeCreatorLoadedType::Library,
                    Some(detail_parts.join(" · ")),
                    window,
                    cx,
                )
            })
            .collect();
        let load_more = has_next_page.then(|| {
            let page = cx.weak_entity();
            Button::new(
                SharedString::from(format!("{LIBRARY_ID}-load-more")),
                t("settings:themeCreator.library.loadMore"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    loading: is_fetching_next_page,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let _ = page.update(cx, |page, cx| {
                    page.library_page_count += 1;
                    cx.notify();
                });
            })
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .typography(TypographyLevel::LabelXs)
                            .child(t("settings:themeCreator.library.community")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(theme_spacing(0.5))
                            .children(sort_buttons),
                    ),
            )
            .child(div().flex().flex_col().gap(px(GRID_GAP)).children(rows))
            .children(load_more)
            .into_any_element()
    }

    pub(in crate::components::theme_creator) fn library_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = self.library_tabs(cx);
        if self.library_tab == LibraryTab::Fonts {
            let rest = self.rest.clone();
            let browser = self
                .font_browser
                .get_or_insert_with(|| cx.new(|_cx| FontLibraryBrowser::new(rest)))
                .clone();
            return page_stack(3.0, vec![tabs, browser.into_any_element()]);
        }

        let space_id = theme_creator_store::read(cx).space_id.clone();
        let client_state = self.client_state.read(cx);
        let account_id = client_state
            .current_user
            .as_ref()
            .map(|user| user.id.clone());
        let custom_themes: Vec<ApiTheme> = client_state
            .custom_themes
            .iter()
            .filter(|theme| match &space_id {
                Some(space_id) => theme.space_id.as_ref() == Some(space_id),
                None => {
                    account_id.is_some()
                        && theme.author_id == account_id
                        && theme.space_id.is_none()
                }
            })
            .cloned()
            .collect();
        let saved_themes: Vec<ApiTheme> =
            client_state.saved_themes().into_iter().cloned().collect();
        let draft_themes: Vec<ApiTheme> = cx
            .global::<DraftStore>()
            .themes
            .themes
            .values()
            .cloned()
            .collect();
        let built_in_themes = built_in_api_themes();
        let list_state = window.use_keyed_state(
            SharedString::from(format!("{LIBRARY_ID}-state")),
            cx,
            |_window, _cx| ThemeListState::default(),
        );
        let search = list_state.read(cx).search().to_owned();
        self.sync_library_search(&search, cx);
        let filters = ThemeLibraryFilters {
            query: self.library_query.clone(),
            kind: list_state.read(cx).kind_filter(),
            style: self.library_style.style_filter(),
            sort: self.library_sort,
        };
        ensure_theme_library(&self.rest, &filters, self.library_page_count, cx);

        let style_filter = self.library_style.style_filter();
        let matching = |themes: Vec<&ApiTheme>, cx: &Context<Self>| -> Vec<ApiTheme> {
            sort_themes(
                themes
                    .into_iter()
                    .filter(|theme| style_filter.is_none_or(|style| theme.style == style))
                    .filter(|theme| {
                        let kind = if theme.kind == "light" {
                            ThemeKind::Light
                        } else {
                            ThemeKind::Dark
                        };
                        list_state.read(cx).matches(kind, &theme.name)
                    })
                    .collect(),
            )
            .into_iter()
            .cloned()
            .collect()
        };

        let personal_sections = [
            (
                if space_id.is_some() {
                    t("settings:themeCreator.library.spaceThemes")
                } else {
                    t("settings:themeCreator.library.yourThemes")
                },
                ThemeCreatorLoadedType::Custom,
                matching(custom_themes.iter().collect(), cx),
            ),
            (
                t("settings:appearance.savedThemes"),
                ThemeCreatorLoadedType::Library,
                matching(saved_themes.iter().collect(), cx),
            ),
            (
                t("settings:themeCreator.library.drafts"),
                ThemeCreatorLoadedType::Draft,
                matching(draft_themes.iter().collect(), cx),
            ),
        ];
        let default_sections: Vec<(String, ThemeCreatorLoadedType, Vec<ApiTheme>)> =
            ThemeCollection::ORDER
                .into_iter()
                .map(|collection| {
                    (
                        t(collection.label_key()),
                        ThemeCreatorLoadedType::Default,
                        matching(
                            built_in_themes
                                .iter()
                                .filter(|theme| {
                                    theme_collection(&theme.id).unwrap_or(ThemeCollection::Classic)
                                        == collection
                                })
                                .collect(),
                            cx,
                        ),
                    )
                })
                .collect();

        let listed_ids: HashSet<String> = personal_sections
            .iter()
            .chain(default_sections.iter())
            .flat_map(|(_title, _source, themes)| themes.iter().map(|theme| theme.id.clone()))
            .collect();
        let community = theme_library_pages(&filters, self.library_page_count, cx);
        let community_themes: Vec<ApiTheme> = community
            .themes
            .into_iter()
            .filter(|theme| !listed_ids.contains(&theme.id))
            .collect();

        let mut groups: Vec<AnyElement> = Vec::new();
        let push_sections = |page: &mut Self,
                             sections: Vec<(String, ThemeCreatorLoadedType, Vec<ApiTheme>)>,
                             groups: &mut Vec<AnyElement>,
                             window: &mut Window,
                             cx: &mut Context<Self>| {
            for (title, source, themes) in sections {
                if themes.is_empty() {
                    continue;
                }
                let rows: Vec<AnyElement> = themes
                    .iter()
                    .map(|theme| {
                        let detail = theme
                            .is_removed()
                            .then(|| t("settings:themeCreator.library.removed"));
                        page.library_row(theme, source, detail, window, cx)
                    })
                    .collect();
                groups.push(theme_group(
                    title,
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(GRID_GAP))
                        .children(rows)
                        .into_any_element(),
                ));
            }
        };
        push_sections(self, personal_sections.into(), &mut groups, window, cx);
        if !community_themes.is_empty() {
            groups.push(self.community_group(
                community_themes,
                community.has_next_page,
                community.is_fetching_next_page,
                window,
                cx,
            ));
        }
        push_sections(self, default_sections, &mut groups, window, cx);

        if groups.is_empty() {
            let muted = cx.theme().typography.colors.muted;
            groups.push(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:profile.inspector.appearance.noThemesFound"))
                    .into_any_element(),
            );
        }

        let controls = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(theme_search_input(LIBRARY_ID, &list_state, cx))
            .child(theme_filter_buttons(LIBRARY_ID, &list_state, cx))
            .child(self.library_style_buttons(cx))
            .into_any_element();
        page_stack(3.0, [tabs, controls].into_iter().chain(groups).collect())
    }
}
