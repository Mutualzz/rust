use mutualzz_i18n::{t, t_args};
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, CursorStyle, Entity, FontWeight, SharedString, div, img, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::profile::music::MusicTrack;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_protocol::ProfileBlockContent;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputProps, PaperProps, PaperVariant, Select, SelectOption,
    SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing, with_alpha};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::stores::query_client;

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(650);
const MIN_SEARCH_LENGTH: usize = 3;
const SEARCH_STALE_TIME: Duration = Duration::from_secs(60);
const ARTWORK_RADIUS: f32 = 8.0;
const NEUTRAL_SOFT_ALPHA: u8 = 10;
const OUTLINED_BORDER_ALPHA: u8 = 30;
const RESULTS_MAX_HEIGHT: f32 = 280.0;
const SOURCES: [(&str, &str); 3] = [
    ("all", "settings:profile.blocks.musicSourceAll"),
    ("itunes", "settings:profile.blocks.musicSourceApple"),
    ("deezer", "settings:profile.blocks.musicSourceDeezer"),
];

pub struct MusicSearch {
    query: String,
    debounced: String,
    source: SharedString,
    generation: usize,
}

impl Default for MusicSearch {
    fn default() -> Self {
        Self {
            query: String::new(),
            debounced: String::new(),
            source: "all".into(),
            generation: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicPickerTarget {
    Block,
    Page,
}

impl MusicPickerTarget {
    fn key_prefix(self) -> &'static str {
        match self {
            Self::Block => "profile-music-block-search",
            Self::Page => "profile-music-search",
        }
    }

    fn id_prefix(self) -> &'static str {
        match self {
            Self::Block => "inspector-music",
            Self::Page => "page-music",
        }
    }
}

fn search_key(target: MusicPickerTarget, source: &str, query: &str) -> QueryKey {
    QueryKey::new([target.key_prefix(), source, query])
}

fn query_length(query: &str) -> usize {
    query.encode_utf16().count()
}

impl ProfileEditorState {
    fn music_search(&self, target: MusicPickerTarget) -> &MusicSearch {
        match target {
            MusicPickerTarget::Block => &self.music_search,
            MusicPickerTarget::Page => &self.page_music_search,
        }
    }

    fn music_search_mut(&mut self, target: MusicPickerTarget) -> &mut MusicSearch {
        match target {
            MusicPickerTarget::Block => &mut self.music_search,
            MusicPickerTarget::Page => &mut self.page_music_search,
        }
    }

    fn ensure_music_search(&self, target: MusicPickerTarget, cx: &mut App) {
        let search = self.music_search(target);
        if query_length(&search.debounced) < MIN_SEARCH_LENGTH {
            return;
        }
        let rest = self.rest().clone();
        let query = search.debounced.clone();
        let source = search.source.to_string();
        query_client::ensure(
            &search_key(target, &source, &query),
            QueryOptions::stale_after(SEARCH_STALE_TIME),
            move || {
                let rest = rest.clone();
                let query = query.clone();
                let source = source.clone();
                async move { rest.search_profile_music(&query, &source).await }
            },
            cx,
        );
    }

    fn set_music_query(
        &mut self,
        target: MusicPickerTarget,
        query: String,
        cx: &mut Context<Self>,
    ) {
        let search = self.music_search_mut(target);
        search.query = query;
        search.generation += 1;
        let trimmed = search.query.trim().to_owned();
        if query_length(&trimmed) < MIN_SEARCH_LENGTH {
            search.debounced.clear();
            cx.notify();
            return;
        }
        let generation = search.generation;
        cx.spawn(async move |state, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let _ = state.update(cx, |state, cx| {
                let search = state.music_search_mut(target);
                if search.generation != generation {
                    return;
                }
                search.debounced = trimmed;
                state.ensure_music_search(target, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn set_music_source(
        &mut self,
        target: MusicPickerTarget,
        source: SharedString,
        cx: &mut Context<Self>,
    ) {
        self.music_search_mut(target).source = source;
        self.ensure_music_search(target, cx);
        cx.notify();
    }

    fn clear_music_query(&mut self, target: MusicPickerTarget, cx: &mut Context<Self>) {
        let search = self.music_search_mut(target);
        search.query.clear();
        search.debounced.clear();
        search.generation += 1;
        cx.notify();
    }

    fn select_music_track(
        &mut self,
        target: MusicPickerTarget,
        track: MusicTrack,
        cx: &mut Context<Self>,
    ) {
        if track.preview_url.is_none() {
            return;
        }
        match target {
            MusicPickerTarget::Block => {
                let value = serde_json::to_value(&track).ok();
                self.update_selected_block(cx, |block| {
                    if let ProfileBlockContent::Music {
                        track,
                        title,
                        artists,
                        image,
                        preview_url,
                        track_url,
                        ..
                    } = &mut block.content
                    {
                        *track = value;
                        *title = None;
                        *artists = None;
                        *image = None;
                        *preview_url = None;
                        *track_url = None;
                    }
                });
            }
            MusicPickerTarget::Page => self.update_draft(cx, |draft| {
                draft.profile_music_url = None;
                draft.profile_music_track_id = Some(track.id.clone());
                draft.profile_music_track_source = Some(track.source.clone());
                draft.profile_music_track_selection = Some(track);
            }),
        }
        self.clear_music_query(target, cx);
    }

    fn clear_music_track(&mut self, target: MusicPickerTarget, cx: &mut Context<Self>) {
        match target {
            MusicPickerTarget::Block => self.update_selected_block(cx, |block| {
                if let ProfileBlockContent::Music { track, .. } = &mut block.content {
                    *track = None;
                }
            }),
            MusicPickerTarget::Page => self.update_draft(cx, |draft| {
                draft.profile_music_url = None;
                draft.profile_music_track_id = None;
                draft.profile_music_track_source = None;
                draft.profile_music_track_selection = None;
            }),
        }
        self.clear_music_query(target, cx);
    }
}

fn track_artwork(image: Option<&str>, size: f32, cx: &App) -> AnyElement {
    match image.filter(|image| !image.is_empty()) {
        Some(image) => img(image.to_owned())
            .size(px(size))
            .flex_none()
            .rounded(px(ARTWORK_RADIUS))
            .object_fit(gpui::ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded(px(ARTWORK_RADIUS))
            .bg(with_alpha(cx.theme().colors.neutral, NEUTRAL_SOFT_ALPHA))
            .child(Icon::new(IconName::MusicNotes).size(px(if size <= 40.0 { 16.0 } else { 20.0 })))
            .into_any_element(),
    }
}

fn faded_text(text: impl Into<SharedString>, opacity: f32) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .opacity(opacity)
        .child(text.into())
}

fn track_meta(track: &MusicTrack) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.25))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(gpui::relative(1.25))
                .overflow_hidden()
                .text_ellipsis()
                .line_clamp(2)
                .child(track.name.clone().unwrap_or_default()),
        )
        .children(
            track
                .artists
                .clone()
                .filter(|artists| !artists.is_empty())
                .map(|artists| {
                    faded_text(artists, 0.7)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                }),
        )
        .child(faded_text(
            if track.preview_url.is_some() {
                t("settings:profile.music.preview30s")
            } else {
                t("settings:profile.music.noPreview")
            },
            0.5,
        ))
        .into_any_element()
}

pub fn profile_music_picker(
    state: &Entity<ProfileEditorState>,
    target: MusicPickerTarget,
    track: Option<MusicTrack>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let column = div().flex().flex_col().gap(theme_spacing(1.0)).w_full();
    if let Some(track) = track {
        let clear_state = state.clone();
        return column
            .child(
                paper(
                    PaperProps {
                        variant: PaperVariant::Soft,
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_col()
                .gap(theme_spacing(1.25))
                .p(theme_spacing(1.25))
                .w_full()
                .rounded(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .w_full()
                        .child(track_artwork(track.image.as_deref(), 72.0, cx))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(theme_spacing(0.25))
                                .w_full()
                                .text_center()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(track.name.clone().unwrap_or_default()),
                                )
                                .children(
                                    track
                                        .artists
                                        .clone()
                                        .filter(|artists| !artists.is_empty())
                                        .map(|artists| faded_text(artists, 0.7)),
                                )
                                .child(faded_text(t("settings:profile.music.preview30s"), 0.5)),
                        ),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("{}-track-remove", target.id_prefix())),
                        t("common:remove"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            full_width: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        clear_state.update(cx, |state, cx| state.clear_music_track(target, cx));
                    }),
                ),
            )
            .into_any_element();
    }

    let search = state.read(cx).music_search(target);
    let query = search.query.clone();
    let trimmed = query.trim().to_owned();
    let debounced = search.debounced.clone();
    let source = search.source.clone();
    let is_debouncing = query_length(&trimmed) >= MIN_SEARCH_LENGTH && trimmed != debounced;
    let show_results = query_length(&debounced) >= MIN_SEARCH_LENGTH;
    let key = search_key(target, &source, &debounced);
    let is_fetching = show_results && query_client::state(&key, cx).is_fetching;
    let tracks = query_client::data::<Vec<MusicTrack>>(&key, cx).cloned();
    let source_state = state.clone();
    let query_state = state.clone();
    let clear_state = state.clone();

    let mut children: Vec<AnyElement> = vec![
        Select::new(
            SharedString::from(format!("{}-source", target.id_prefix())),
            SelectProps {
                size: SizeValue::Size(Size::Sm),
                ..SelectProps::default()
            },
            SOURCES
                .iter()
                .map(|(value, label)| SelectOption {
                    value: (*value).into(),
                    label: t(label).into(),
                    variant: None,
                    content: None,
                })
                .collect(),
            Some(source.clone()),
        )
        .placeholder(t("settings:profile.music.source"))
        .on_change(move |value, _window, cx| {
            source_state.update(cx, |state, cx| state.set_music_source(target, value, cx));
        })
        .into_any_element(),
        ControlledInput::new(
            SharedString::from(format!("{}-query", target.id_prefix())),
            ControlledInputKind::Single(InputProps::default()),
        )
        .value(query.clone())
        .placeholder(t("settings:profile.music.searchSongs"))
        .start_decorator(Icon::new(IconName::MagnifyingGlass))
        .when(!query.is_empty(), |input| {
            input.end_decorator(
                div()
                    .id(SharedString::from(format!(
                        "{}-query-clear",
                        target.id_prefix()
                    )))
                    .cursor(CursorStyle::PointingHand)
                    .on_click(move |_event, _window, cx| {
                        clear_state.update(cx, |state, cx| state.clear_music_query(target, cx));
                    })
                    .child(Icon::new(IconName::X)),
            )
        })
        .on_change(move |value, _window, cx| {
            query_state.update(cx, |state, cx| {
                state.set_music_query(target, value.to_string(), cx)
            });
        })
        .into_any_element(),
    ];
    let trimmed_length = query_length(&trimmed);
    if trimmed_length > 0 && trimmed_length < MIN_SEARCH_LENGTH {
        children.push(
            faded_text(
                t_args(
                    "settings:profile.music.typeAtLeast",
                    &[("min", &MIN_SEARCH_LENGTH)],
                ),
                0.55,
            )
            .into_any_element(),
        );
    }
    if show_results {
        let neutral_soft = with_alpha(theme.colors.neutral, NEUTRAL_SOFT_ALPHA);
        let mut rows: Vec<AnyElement> = Vec::new();
        if is_debouncing || is_fetching {
            rows.push(
                faded_text(
                    if is_debouncing {
                        t("settings:profile.music.waitingToType")
                    } else {
                        t("settings:profile.music.searching")
                    },
                    0.65,
                )
                .p(theme_spacing(0.25))
                .into_any_element(),
            );
        } else if let Some(tracks) = &tracks {
            for track in tracks {
                let has_preview = track.preview_url.is_some();
                let select_state = state.clone();
                let selected = track.clone();
                rows.push(
                    div()
                        .id(SharedString::from(format!(
                            "{}-result-{}-{}",
                            target.id_prefix(),
                            track.source,
                            track.id
                        )))
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .w_full()
                        .p(theme_spacing(0.75))
                        .rounded(px(8.0))
                        .transition_properties(
                            &[gpui::TransitionProperty::Background],
                            std::time::Duration::from_millis(150),
                            gpui::css_ease,
                        )
                        .cursor(if has_preview {
                            CursorStyle::PointingHand
                        } else {
                            CursorStyle::OperationNotAllowed
                        })
                        .when(!has_preview, |row| row.opacity(0.45))
                        .when(has_preview, |row| {
                            row.hover(move |style| style.bg(neutral_soft))
                        })
                        .on_click(move |_event, _window, cx| {
                            let selected = selected.clone();
                            select_state.update(cx, |state, cx| {
                                state.select_music_track(target, selected, cx)
                            });
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_start()
                                .gap(theme_spacing(0.75))
                                .w_full()
                                .child(track_artwork(track.image.as_deref(), 40.0, cx))
                                .child(track_meta(track)),
                        )
                        .into_any_element(),
                );
            }
            if tracks.is_empty() {
                rows.push(
                    faded_text(t("settings:profile.music.noTracksFound"), 0.65)
                        .p(theme_spacing(0.25))
                        .into_any_element(),
                );
            }
        }
        children.push(
            div()
                .id(SharedString::from(format!(
                    "{}-results",
                    target.id_prefix()
                )))
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .w_full()
                .p(theme_spacing(0.75))
                .rounded(px(10.0))
                .max_h(px(RESULTS_MAX_HEIGHT))
                .overflow_y_scroll()
                .border_1()
                .border_color(with_alpha(theme.colors.neutral, OUTLINED_BORDER_ALPHA))
                .children(rows)
                .into_any_element(),
        );
    }
    column.children(children).into_any_element()
}
