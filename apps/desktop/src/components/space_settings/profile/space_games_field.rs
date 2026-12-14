use gpui::{AnyElement, App, Context, Focusable, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_profile::SPACE_GAME_LIMIT;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, Popover,
    PopoverAlign, PopoverPlacement, PopoverProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use super::SpaceProfileSettings;
use super::space_profile_field::{SpaceProfileFieldProps, space_profile_field};
use super::space_traits_field::measured_grid;
use crate::components::space::space_game_icon::{space_game_icon, space_game_name};
use crate::stores::game_store::GameStore;

const SEARCH_RESULT_LIMIT: usize = 8;
const TILE_HEIGHT: f32 = 56.0;
const TILE_MIN_WIDTH: f32 = 180.0;
const TILE_RADIUS: f32 = 10.0;
const TILE_ICON_SIZE: f32 = 36.0;
const TILE_BACKGROUND_ALPHA: u8 = 6;
const RESULT_HOVER_ALPHA: u8 = 10;
const RESULT_ICON_SIZE: f32 = 28.0;
const RESULT_RADIUS: f32 = 6.0;
const REMOVE_ICON_SIZE: f32 = 12.0;
const SEARCH_WIDTH: f32 = 300.0;

pub fn search_games(query: &str, selected: &[String], cx: &App) -> Vec<(String, String)> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut results: Vec<(String, String)> = cx
        .global::<GameStore>()
        .official()
        .iter()
        .filter(|game| !selected.contains(&game.id) && game.name.to_lowercase().contains(&query))
        .map(|game| (game.id.clone(), game.name.clone()))
        .collect();
    results.sort_by(|(_first_id, first), (_second_id, second)| {
        let first_starts = !first.to_lowercase().starts_with(&query);
        let second_starts = !second.to_lowercase().starts_with(&query);
        first_starts
            .cmp(&second_starts)
            .then_with(|| first.to_lowercase().cmp(&second.to_lowercase()))
    });
    results.truncate(SEARCH_RESULT_LIMIT);
    results
}

impl SpaceProfileSettings {
    fn add_game(&mut self, game_id: String, cx: &mut Context<Self>) {
        if !self.game_ids.contains(&game_id) && self.game_ids.len() < SPACE_GAME_LIMIT {
            self.game_ids.push(game_id);
        }
        self.game_search_open = false;
        self.game_search
            .update(cx, |input, cx| input.clear_content(cx));
        cx.notify();
    }

    fn set_game_search_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open && self.saving {
            return;
        }
        self.game_search_open = open;
        if open {
            let focus_handle = self.game_search.read(cx).focus_handle(cx);
            window.focus(&focus_handle, cx);
        } else {
            self.game_search
                .update(cx, |input, cx| input.clear_content(cx));
        }
        cx.notify();
    }

    fn game_tile(&self, game_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let name = space_game_name(game_id, cx);
        let label = t_args("space:profile.removeGame", &[("name", &name)]);
        let group = SharedString::from(format!("space-game-tile-{game_id}"));
        let neutral = cx.theme().colors.neutral;
        let remove_id = game_id.to_owned();
        div()
            .id(group.clone())
            .group(group.clone())
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .h(px(TILE_HEIGHT))
            .pl(theme_spacing(1.5))
            .pr(theme_spacing(1.0))
            .rounded(px(TILE_RADIUS))
            .bg(with_alpha(neutral, TILE_BACKGROUND_ALPHA))
            .child(space_game_icon(game_id, TILE_ICON_SIZE, &self.rest, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(name),
            )
            .child(
                div()
                    .opacity(0.0)
                    .group_hover(group, |style| style.opacity(1.0))
                    .child(
                        Tooltip::new(
                            SharedString::from(format!("space-game-remove-tooltip-{game_id}")),
                            crate::components::tooltip::props(label.clone()),
                        )
                        .child(
                            IconButton::new(
                                SharedString::from(format!("space-game-remove-{game_id}")),
                                Icon::new(IconName::X)
                                    .weight(Weight::Bold)
                                    .size(px(REMOVE_ICON_SIZE)),
                                IconButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Plain,
                                    color: Color::Neutral.into(),
                                    disabled: self.saving,
                                    ..crate::components::icon_button::default_props(cx)
                                },
                            )
                            .aria_label(label)
                            .on_click(cx.listener(
                                move |settings, _event, _window, cx| {
                                    settings.game_ids.retain(|id| *id != remove_id);
                                    cx.notify();
                                },
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn game_search_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.game_search.read(cx).text().to_owned();
        let results = search_games(&query, &self.game_ids, cx);
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let hover = with_alpha(theme.colors.neutral, RESULT_HOVER_ALPHA);
        let top_result = results.first().map(|(game_id, _name)| game_id.clone());
        let no_results = (!query.trim().is_empty() && results.is_empty()).then(|| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .px(theme_spacing(1.0))
                .py(theme_spacing(1.0))
                .child(t("space:profile.noGamesFound"))
        });
        let rows: Vec<AnyElement> = results
            .into_iter()
            .map(|(game_id, name)| {
                let click_id = game_id.clone();
                div()
                    .id(SharedString::from(format!("space-game-result-{game_id}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .px(theme_spacing(1.0))
                    .py(theme_spacing(0.75))
                    .rounded(px(RESULT_RADIUS))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |settings, _event, _window, cx| {
                        settings.add_game(click_id.clone(), cx)
                    }))
                    .child(space_game_icon(&game_id, RESULT_ICON_SIZE, &self.rest, cx))
                    .child(div().typography(TypographyLevel::BodySm).child(name))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .p(theme_spacing(1.5))
            .w(px(SEARCH_WIDTH))
            .on_key_down(
                cx.listener(move |settings, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "enter"
                        && let Some(game_id) = top_result.clone()
                    {
                        settings.add_game(game_id, cx);
                    }
                }),
            )
            .child(
                Input::new(
                    "space-game-search",
                    &self.game_search,
                    InputProps {
                        size: SizeValue::Size(Size::Sm),
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::MagnifyingGlass)),
            )
            .children(no_results)
            .children(rows)
            .into_any_element()
    }

    pub(super) fn games_field(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tiles: Vec<AnyElement> = self
            .game_ids
            .clone()
            .iter()
            .map(|game_id| self.game_tile(game_id, cx))
            .collect();
        let mut children = Vec::new();
        if !tiles.is_empty() {
            children.push(measured_grid(
                self.games_grid_width.clone(),
                TILE_MIN_WIDTH,
                1.5,
                tiles,
            ));
        }
        if self.game_ids.len() < SPACE_GAME_LIMIT {
            let content = self.game_search_content(cx);
            let open_change = cx.weak_entity();
            children.push(
                div()
                    .flex()
                    .flex_row()
                    .child(
                        Popover::new(
                            "space-game-search-popover",
                            PopoverProps {
                                placement: Some(PopoverPlacement::Bottom),
                                align: PopoverAlign::Start,
                                ..PopoverProps::default()
                            },
                        )
                        .open(self.game_search_open)
                        .on_open_change(move |open, window, cx| {
                            let _ = open_change.update(cx, |settings, cx| {
                                settings.set_game_search_open(open, window, cx)
                            });
                        })
                        .trigger(
                            Button::new(
                                "space-game-add",
                                t("space:profile.addGame"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    color: Color::Neutral.into(),
                                    disabled: self.saving,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold)),
                        )
                        .child(content),
                    )
                    .into_any_element(),
            );
        }
        space_profile_field(
            SpaceProfileFieldProps {
                label: div().child(t("space:profile.games")).into_any_element(),
                description: Some(t("space:profile.gamesHint")),
                count: Some((self.game_ids.len(), SPACE_GAME_LIMIT)),
                header_action: None,
            },
            children,
            cx,
        )
    }
}
