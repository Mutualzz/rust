use std::rc::Rc;

use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};
use mutualzz_client::theme_creator::{ThemeCreatorLoadedType, base_theme, sort_themes};
use mutualzz_i18n::t;
use mutualzz_protocol::{ApiTheme, ApiThemeColors, ApiThemeTypography, ApiThemeTypographyColors};
use mutualzz_themes::{
    BUILT_IN_THEME_SNAPSHOTS, ThemeCollection, built_in_theme_definition_by_id, theme_collection,
};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{ThemeKind, TypographyLevel, theme_spacing};

use super::super::super::ThemeCreatorPage;
use super::super::page_stack;
use crate::components::theme_list::{
    GRID_GAP, ThemeListState, ThemeRow, ThemeRowDelete, theme_filter_buttons, theme_group,
    theme_row, theme_search_input,
};
use crate::stores::draft_store::DraftStore;
use crate::stores::{theme_creator_store, theme_store};

const LIBRARY_ID: &str = "theme-creator-library";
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
            ThemeCreatorLoadedType::Default => None,
        }
    }

    fn library_row(
        &self,
        theme: &ApiTheme,
        source: ThemeCreatorLoadedType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = source != ThemeCreatorLoadedType::Default
            && theme_creator_store::read(cx).values.id == theme.id;
        let row_theme = match source {
            ThemeCreatorLoadedType::Default => theme_store::find_theme(&theme.id).cloned(),
            ThemeCreatorLoadedType::Draft | ThemeCreatorLoadedType::Custom => {
                Some(theme_store::build_custom_theme(theme))
            }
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
            },
            move |_window, cx| {
                theme_creator_store::update(cx, |state| state.open_theme(&open_theme, source));
            },
            delete,
            window,
            cx,
        )
    }

    pub(in crate::components::theme_creator) fn library_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let space_id = theme_creator_store::read(cx).space_id.clone();
        let custom_themes: Vec<ApiTheme> = self
            .client_state
            .read(cx)
            .custom_themes
            .iter()
            .filter(|theme| match &space_id {
                Some(space_id) => theme.space_id.as_ref() == Some(space_id),
                None => theme.author_id.is_some() && theme.space_id.is_none(),
            })
            .cloned()
            .collect();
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

        let sections = [
            (
                if space_id.is_some() {
                    t("settings:themeCreator.library.spaceThemes")
                } else {
                    t("settings:themeCreator.library.yourThemes")
                },
                ThemeCreatorLoadedType::Custom,
                custom_themes.iter().collect::<Vec<&ApiTheme>>(),
            ),
            (
                t("settings:themeCreator.library.drafts"),
                ThemeCreatorLoadedType::Draft,
                draft_themes.iter().collect(),
            ),
        ]
        .into_iter()
        .chain(ThemeCollection::ORDER.into_iter().map(|collection| {
            (
                t(collection.label_key()),
                ThemeCreatorLoadedType::Default,
                built_in_themes
                    .iter()
                    .filter(|theme| {
                        theme_collection(&theme.id).unwrap_or(ThemeCollection::Classic)
                            == collection
                    })
                    .collect(),
            )
        }));

        let mut groups: Vec<AnyElement> = Vec::new();
        for (title, source, themes) in sections {
            let matching: Vec<&ApiTheme> = themes
                .into_iter()
                .filter(|theme| {
                    let kind = if theme.kind == "light" {
                        ThemeKind::Light
                    } else {
                        ThemeKind::Dark
                    };
                    list_state.read(cx).matches(kind, &theme.name)
                })
                .collect();
            if matching.is_empty() {
                continue;
            }
            let rows: Vec<AnyElement> = sort_themes(matching)
                .into_iter()
                .map(|theme| self.library_row(theme, source, window, cx))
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
            .into_any_element();
        page_stack(3.0, std::iter::once(controls).chain(groups).collect())
    }
}
