use std::collections::HashSet;

use gpui::{AnyElement, App, Context, Hsla, SharedString, Window, div, prelude::*, px, rgba};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::theme_adaptation::solid_color_stops;
use mutualzz_client::theme_creator::{
    ThemeCreatorFilter, ThemeCreatorLoadedType, base_theme, filter_themes, sort_themes,
};
use mutualzz_i18n::t;
use mutualzz_protocol::{ApiTheme, ApiThemeColors, ApiThemeTypography, ApiThemeTypographyColors};
use mutualzz_themes::{
    BUILT_IN_THEME_SNAPSHOTS, ThemeCollection, built_in_theme_definition_by_id, theme_collection,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, PaperVariant, Size, SizeValue, TypographyLevel, Variant, parse_color, theme_spacing,
};

use super::super::super::ThemeCreatorPage;
use crate::components::list_section::list_section_header;
use crate::components::{button, icon_button, tooltip};
use crate::stores::draft_store::DraftStore;
use crate::stores::theme_creator_store;

const SWATCH_SIZE: f32 = 12.0;
const ROW_MIN_HEIGHT: f32 = 28.0;
const ROW_RADIUS: f32 = 6.0;
const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum LibrarySection {
    Custom,
    Drafts,
    BuiltIn,
}

impl LibrarySection {
    fn id(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Drafts => "drafts",
            Self::BuiltIn => "built-in",
        }
    }

    fn source(self) -> ThemeCreatorLoadedType {
        match self {
            Self::Custom => ThemeCreatorLoadedType::Custom,
            Self::Drafts => ThemeCreatorLoadedType::Draft,
            Self::BuiltIn => ThemeCreatorLoadedType::Default,
        }
    }
}

struct LibraryState {
    open_sections: HashSet<LibrarySection>,
    open_collections: HashSet<ThemeCollection>,
}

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
            })
        })
        .collect()
}

fn swatch_color(value: &str) -> Hsla {
    solid_color_stops(value)
        .first()
        .and_then(|stop| parse_color(stop))
        .unwrap_or_default()
}

fn swatch(value: &str) -> AnyElement {
    div()
        .size(px(SWATCH_SIZE))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(rgba(0x7f7f7f66))
        .bg(swatch_color(value))
        .into_any_element()
}

fn filter_id(filter: ThemeCreatorFilter) -> &'static str {
    match filter {
        ThemeCreatorFilter::Light => "light",
        ThemeCreatorFilter::Dark => "dark",
        ThemeCreatorFilter::Adaptive => "adaptive",
        ThemeCreatorFilter::Normal => "normal",
        ThemeCreatorFilter::Gradient => "gradient",
    }
}

fn collection_id(collection: ThemeCollection) -> &'static str {
    match collection {
        ThemeCollection::Classic => "classic",
        ThemeCollection::Gothic => "gothic",
        ThemeCollection::Romance => "romance",
        ThemeCollection::Ethereal => "ethereal",
        ThemeCollection::Arcane => "arcane",
        ThemeCollection::Ocean => "ocean",
        ThemeCollection::Nature => "nature",
        ThemeCollection::Industrial => "industrial",
    }
}

fn filter_chip(
    id: String,
    label: String,
    active: bool,
    on_click: impl Fn(&mut App) + 'static,
) -> AnyElement {
    Button::new(
        SharedString::from(id),
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: if active {
                Variant::Soft
            } else {
                Variant::Plain
            },
            ..button::default_props()
        },
    )
    .on_click(move |_event, _window, cx| on_click(cx))
    .into_any_element()
}

impl ThemeCreatorPage {
    fn library_row(
        &self,
        theme: &ApiTheme,
        source: ThemeCreatorLoadedType,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_id = format!("theme-creator-library-{}-{}", source.value(), theme.id);
        let open_theme = theme.clone();
        let delete_label = match source {
            ThemeCreatorLoadedType::Draft => Some(t("settings:themeCreator.actions.deleteDraft")),
            ThemeCreatorLoadedType::Custom => Some(t("settings:themeCreator.actions.deleteTheme")),
            ThemeCreatorLoadedType::Default => None,
        };
        let delete_theme = theme.clone();
        let page = cx.weak_entity();
        let delete = delete_label.map(|label| {
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("{row_id}-delete-tooltip")),
                mutualzz_ui::TooltipProps {
                    placement: mutualzz_ui::TooltipPlacement::Top,
                    ..tooltip::props(label)
                },
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("{row_id}-delete")),
                    Icon::new(IconName::Trash),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Danger.into(),
                        ..icon_button::default_props(cx)
                    },
                )
                .on_click(move |_event, _window, cx| {
                    cx.stop_propagation();
                    match source {
                        ThemeCreatorLoadedType::Draft => {
                            cx.global_mut::<DraftStore>()
                                .delete_theme_draft(&delete_theme);
                            cx.refresh_windows();
                        }
                        ThemeCreatorLoadedType::Custom => {
                            let theme_id = delete_theme.id.clone();
                            let _ = page.update(cx, |page, cx| page.delete_theme(theme_id, cx));
                        }
                        ThemeCreatorLoadedType::Default => {}
                    }
                }),
            )
        });
        mutualzz_ui::paper(
            PaperProps {
                variant: if selected {
                    PaperVariant::Soft
                } else {
                    PaperVariant::Plain
                },
                ..PaperProps::default()
            },
            cx,
        )
        .id(SharedString::from(row_id))
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.25))
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.5))
        .min_h(px(ROW_MIN_HEIGHT))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .on_click(move |_event, _window, cx| {
            let theme = open_theme.clone();
            theme_creator_store::update(cx, |state| state.open_theme(&theme, source));
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(0.5))
                .child(swatch(&theme.colors.background))
                .child(swatch(&theme.colors.primary)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::LabelSm)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(theme.name.clone()),
        )
        .children(delete)
        .into_any_element()
    }

    fn library_rows(
        &self,
        themes: Vec<&ApiTheme>,
        source: ThemeCreatorLoadedType,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let opened_id = theme_creator_store::read(cx).values.id.clone();
        let rows: Vec<AnyElement> = sort_themes(themes)
            .into_iter()
            .map(|theme| {
                let selected = source != ThemeCreatorLoadedType::Default && opened_id == theme.id;
                self.library_row(theme, source, selected, cx)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.25))
            .children(rows)
            .into_any_element()
    }

    pub(in crate::components::theme_creator) fn library_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = theme_creator_store::read(cx);
        let filters = state.filters.clone();
        let space_id = state.space_id.clone();
        let client_state = self.client_state.read(cx);
        let current_theme_id = client_state.current_theme_id.clone();
        let custom_source: Vec<ApiTheme> = client_state
            .custom_themes
            .iter()
            .filter(|theme| match &space_id {
                Some(space_id) => theme.space_id.as_ref() == Some(space_id),
                None => theme.author_id.is_some() && theme.space_id.is_none(),
            })
            .cloned()
            .collect();
        let draft_source: Vec<ApiTheme> = cx
            .global::<DraftStore>()
            .themes
            .themes
            .values()
            .cloned()
            .collect();
        let built_in_source = built_in_api_themes();
        let custom_themes = filter_themes(&custom_source, &filters);
        let draft_themes = filter_themes(&draft_source, &filters);
        let built_in_themes = filter_themes(&built_in_source, &filters);
        let section_counts = [
            (LibrarySection::Custom, custom_themes.len()),
            (LibrarySection::Drafts, draft_themes.len()),
            (LibrarySection::BuiltIn, built_in_themes.len()),
        ];

        let library = window.use_keyed_state("theme-creator-library", cx, |_window, _cx| {
            let first_filled = section_counts
                .iter()
                .find(|(_section, count)| *count > 0)
                .map(|(section, _count)| *section);
            let current_collection = current_theme_id.as_deref().and_then(theme_collection);
            LibraryState {
                open_sections: first_filled.into_iter().collect(),
                open_collections: current_collection.into_iter().collect(),
            }
        });

        let filter_row = {
            let all = filter_chip(
                "theme-creator-filter-all".to_owned(),
                t("settings:themeCreator.manage.all"),
                filters.is_empty(),
                |cx| theme_creator_store::update(cx, |state| state.filters.clear()),
            );
            let chips = ThemeCreatorFilter::ALL.into_iter().map(|filter| {
                filter_chip(
                    format!("theme-creator-filter-{}", filter_id(filter)),
                    t(filter.label_key()),
                    filters.contains(&filter),
                    move |cx| theme_creator_store::update(cx, |state| state.toggle_filter(filter)),
                )
            });
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(0.75))
                .child(all)
                .children(chips)
                .into_any_element()
        };

        let muted = cx.theme().typography.colors.muted;
        let sections: Vec<AnyElement> = [
            (
                LibrarySection::Custom,
                if space_id.is_some() {
                    t("settings:themeCreator.library.spaceThemes")
                } else {
                    t("settings:themeCreator.library.yourThemes")
                },
                custom_themes,
            ),
            (
                LibrarySection::Drafts,
                t("settings:themeCreator.library.drafts"),
                draft_themes,
            ),
            (
                LibrarySection::BuiltIn,
                t("settings:themeCreator.library.builtIn"),
                built_in_themes,
            ),
        ]
        .into_iter()
        .map(|(section, title, themes)| {
            let open = library.read(cx).open_sections.contains(&section);
            let toggle_state = library.clone();
            let header = list_section_header(
                SharedString::from(format!("theme-creator-library-{}", section.id())),
                format!("{title} - {}", themes.len()),
                open,
                move |_window, cx| {
                    toggle_state.update(cx, |library, cx| {
                        if !library.open_sections.remove(&section) {
                            library.open_sections.insert(section);
                        }
                        cx.notify();
                    });
                },
            )
            .into_any_element();
            let body = open.then(|| {
                if themes.is_empty() {
                    return div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(t("settings:themeCreator.manage.noThemesAvailable"))
                        .into_any_element();
                }
                if section != LibrarySection::BuiltIn {
                    return self.library_rows(themes, section.source(), cx);
                }
                let groups: Vec<AnyElement> = ThemeCollection::ORDER
                    .into_iter()
                    .filter_map(|collection| {
                        let group_themes: Vec<&ApiTheme> = themes
                            .iter()
                            .copied()
                            .filter(|theme| {
                                theme_collection(&theme.id).unwrap_or(ThemeCollection::Classic)
                                    == collection
                            })
                            .collect();
                        if group_themes.is_empty() {
                            return None;
                        }
                        let collection_open =
                            library.read(cx).open_collections.contains(&collection);
                        let toggle_state = library.clone();
                        let count = group_themes.len();
                        let rows = collection_open.then(|| {
                            div().pl(theme_spacing(1.5)).child(self.library_rows(
                                group_themes,
                                ThemeCreatorLoadedType::Default,
                                cx,
                            ))
                        });
                        Some(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(1.0))
                                .child(list_section_header(
                                    SharedString::from(format!(
                                        "theme-creator-collection-{}",
                                        collection_id(collection)
                                    )),
                                    format!("{} - {count}", t(collection.label_key())),
                                    collection_open,
                                    move |_window, cx| {
                                        toggle_state.update(cx, |library, cx| {
                                            if !library.open_collections.remove(&collection) {
                                                library.open_collections.insert(collection);
                                            }
                                            cx.notify();
                                        });
                                    },
                                ))
                                .children(rows)
                                .into_any_element(),
                        )
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.5))
                    .pl(theme_spacing(1.5))
                    .children(groups)
                    .into_any_element()
            });
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .child(header)
                .children(body)
                .into_any_element()
        })
        .collect();

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(filter_row)
            .children(sections)
            .into_any_element()
    }
}
