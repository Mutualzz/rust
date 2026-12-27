use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FontWeight, KeyDownEvent, ObjectFit,
    Pixels, SharedString, Task, Window, anchored, deferred, div, img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::games::registry::{
    ProcessOption, build_add_options, exe_base_name, format_last_played, is_official_exe,
};
use mutualzz_client::games::{
    GameCatalogEntry, catalog_exe_filter, find_matching_process, match_games,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, IconButton, IconButtonProps, Input, InputProps,
    InputState, PaperProps, PaperVariant, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha,
};

use crate::components::button;
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::presence::activity_icon::igdb_icon_url;
use crate::components::user_settings::settings_field::{
    settings_section, settings_section_described,
};
use crate::main_process::process_cache::{scan_named_processes, scan_windowed_processes};
use crate::stores::game_icon_store;
use crate::stores::game_store::{GameStore, PlayedUpdate};

const POLL_INTERVAL: Duration = Duration::from_secs(5);
const THUMB_SIZE: f32 = 40.0;
const THUMB_RADIUS: f32 = 8.0;
const THUMB_TINT_ALPHA: u8 = 51;
const THUMB_ICON_SIZE: f32 = 18.0;
const PLAYING_TINT_ALPHA: u8 = 34;

const ROW_RADIUS: f32 = 8.0;
const OFFICIAL_ICON_SIZE: f32 = 16.0;
const POPOVER_MIN_WIDTH: f32 = 300.0;
const POPOVER_MAX_WIDTH: f32 = 360.0;
const POPOVER_RADIUS: f32 = 10.0;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_ELEVATION: i8 = 2;
const POPOVER_ELEVATION_EMBOSSED: i8 = 4;
const POPOVER_PRIORITY: usize = 3;
const CDN_ICON_SIZE: u32 = 64;

#[derive(Clone)]
struct CurrentGame {
    entry: GameCatalogEntry,
    custom: bool,
}

struct EditState {
    game_id: String,
    original: String,
    input: Entity<InputState>,
}

pub struct RegisteredGamesState {
    current: Vec<CurrentGame>,
    now_ms: i64,
    options: Vec<ProcessOption>,
    selected_exe: Option<String>,
    popover_open: bool,
    add_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    editing: Option<EditState>,
    _poll: Task<()>,
}

impl RegisteredGamesState {
    fn new(cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |state, cx| {
            loop {
                let Ok(filter) = state.update(cx, |_state, cx| {
                    catalog_exe_filter(&cx.global::<GameStore>().catalog())
                }) else {
                    break;
                };
                let processes = cx
                    .background_spawn(async move { scan_named_processes(&filter) })
                    .await;
                let applied = state.update(cx, |state, cx| state.apply_processes(&processes, cx));
                if applied.is_err() {
                    break;
                }
                cx.background_executor().timer(POLL_INTERVAL).await;
            }
        });
        Self {
            current: Vec::new(),
            now_ms: chrono::Utc::now().timestamp_millis(),
            options: Vec::new(),
            selected_exe: None,
            popover_open: false,
            add_button_bounds: Rc::new(Cell::new(None)),
            editing: None,
            _poll: poll,
        }
    }

    fn apply_processes(
        &mut self,
        processes: &[mutualzz_client::games::ProcessInfo],
        cx: &mut Context<Self>,
    ) {
        let store = cx.global::<GameStore>();
        let catalog = store.catalog();
        let custom_ids: Vec<String> = store.custom().iter().map(|game| game.id.clone()).collect();
        let matched = match_games(processes, &catalog);
        let played = matched
            .iter()
            .map(|game| PlayedUpdate {
                id: game.id.clone(),
                exe_path: find_matching_process(game, processes)
                    .and_then(|process| process.path.clone()),
            })
            .collect();
        cx.update_global::<GameStore, _>(|store, _cx| store.touch_played(played));
        self.current = matched
            .into_iter()
            .map(|entry| CurrentGame {
                custom: custom_ids.contains(&entry.id),
                entry,
            })
            .collect();
        self.now_ms = chrono::Utc::now().timestamp_millis();
        cx.notify();
    }

    fn open_add_popover(&mut self, cx: &mut Context<Self>) {
        self.popover_open = true;
        self.selected_exe = None;
        let task = cx.background_spawn(async move { scan_windowed_processes() });
        cx.spawn(async move |state, cx| {
            let processes = task.await;
            let _ = state.update(cx, |state, cx| {
                let store = cx.global::<GameStore>();
                state.options = build_add_options(&processes, store.official(), store.custom());
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn close_add_popover(&mut self, cx: &mut Context<Self>) {
        self.popover_open = false;
        self.selected_exe = None;
        cx.notify();
    }

    fn add_selected_game(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.selected_exe.clone() else {
            return;
        };
        let exe = exe_base_name(&selected).to_lowercase();
        if is_official_exe(cx.global::<GameStore>().official(), &exe) {
            return;
        }
        let option = self
            .options
            .iter()
            .find(|option| option.exe.to_lowercase() == exe)
            .cloned();
        let name = option
            .as_ref()
            .map(|option| option.suggested_name.clone())
            .unwrap_or_else(|| mutualzz_client::games::registry::display_name_from_exe(&exe));
        let created =
            cx.update_global::<GameStore, _>(|store, _cx| store.add_custom_game(&name, &exe));
        if let Some(created) = created {
            let path = option.and_then(|option| option.path);
            cx.update_global::<GameStore, _>(|store, _cx| {
                store.touch_played(vec![PlayedUpdate {
                    id: created.id,
                    exe_path: path,
                }])
            });
        }
        crate::stores::presence_refresh::request(cx);
        self.close_add_popover(cx);
    }

    fn begin_edit(
        &mut self,
        game_id: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("settings:registeredGames.namePlaceholder"))
        });
        input.update(cx, |input, cx| {
            input.set_content(name.to_owned(), window, cx)
        });
        window.focus(&gpui::Focusable::focus_handle(input.read(cx), cx), cx);
        self.editing = Some(EditState {
            game_id: game_id.to_owned(),
            original: name.to_owned(),
            input,
        });
        cx.notify();
    }

    fn commit_edit(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let next = editing.input.read(cx).text().trim().to_owned();
        if !next.is_empty() && next != editing.original {
            cx.update_global::<GameStore, _>(|store, _cx| {
                store.rename_custom_game(&editing.game_id, &next)
            });
            crate::stores::presence_refresh::request(cx);
        }
        cx.notify();
    }

    fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        cx.notify();
    }
}

fn game_thumb(
    entry: &GameCatalogEntry,
    custom: bool,
    playing: bool,
    rest: &RestClient,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let shell_tint = with_alpha(theme.colors.neutral, THUMB_TINT_ALPHA);
    let icon_color = if playing {
        theme.colors.success
    } else {
        theme.colors.neutral
    };
    let url = if custom {
        let cached = cx
            .global::<GameStore>()
            .icon_image_id(&entry.id)
            .map(|image_id| igdb_icon_url(&image_id));
        cached.or_else(|| {
            game_icon_store::request(&entry.name, rest, cx);
            game_icon_store::peek(entry.name.trim(), cx)
        })
    } else {
        Some(rest.app_icon_url(&entry.id, CDN_ICON_SIZE))
    };
    let shell = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(THUMB_SIZE))
        .rounded(px(THUMB_RADIUS))
        .overflow_hidden()
        .bg(shell_tint);
    let fallback_icon = move || {
        Icon::new(IconName::GameController)
            .weight(Weight::Fill)
            .size(px(THUMB_ICON_SIZE))
            .color(icon_color)
    };
    match url {
        Some(url) => shell
            .child(
                img(url)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .with_fallback(move || fallback_icon().into_any_element()),
            )
            .into_any_element(),
        None => shell.child(fallback_icon()).into_any_element(),
    }
}

fn game_name_label(
    state: &Entity<RegisteredGamesState>,
    game_id: &str,
    name: &str,
    official: bool,
    editable: bool,
    cx: &App,
) -> AnyElement {
    let editing = state
        .read(cx)
        .editing
        .as_ref()
        .filter(|editing| editing.game_id == game_id)
        .map(|editing| editing.input.clone());
    if let (Some(input), true) = (editing, editable) {
        let key_state = state.clone();
        let blur_state = state.clone();
        return div()
            .w_full()
            .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => key_state.update(cx, |state, cx| state.commit_edit(cx)),
                    "escape" => key_state.update(cx, |state, cx| state.cancel_edit(cx)),
                    _ => {}
                }
            })
            .on_mouse_down_out(move |_event, _window, cx| {
                blur_state.update(cx, |state, cx| state.commit_edit(cx));
            })
            .child(Input::new(
                SharedString::from(format!("game-rename-{game_id}")),
                &input,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ))
            .into_any_element();
    }
    let primary = cx.theme().colors.primary;
    let edit_state = state.clone();
    let edit_id = game_id.to_owned();
    let edit_name = name.to_owned();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.75))
        .min_w_0()
        .child(
            div()
                .id(SharedString::from(format!("game-name-{game_id}")))
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::BOLD)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .when(editable, |label| {
                    label
                        .cursor(gpui::CursorStyle::IBeam)
                        .on_click(move |_event, window, cx| {
                            edit_state.update(cx, |state, cx| {
                                state.begin_edit(&edit_id, &edit_name, window, cx)
                            });
                        })
                })
                .child(name.to_owned()),
        )
        .when(official, |row| {
            row.child(
                Icon::new(IconName::CheckCircle)
                    .weight(Weight::Fill)
                    .size(px(OFFICIAL_ICON_SIZE))
                    .color(primary),
            )
        })
        .into_any_element()
}

fn share_button(game_id: &str, share: bool, cx: &App) -> AnyElement {
    let toggle_id = game_id.to_owned();
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("game-share-tooltip-{game_id}")),
        crate::components::tooltip::props(t("settings:registeredGames.toggleShare")),
    )
    .child(
        IconButton::new(
            SharedString::from(format!("game-share-{game_id}")),
            Icon::new(if share {
                IconName::Eye
            } else {
                IconName::EyeSlash
            })
            .weight(Weight::Fill),
            IconButtonProps {
                variant: Variant::Plain,
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("settings:registeredGames.toggleShare"))
        .on_click(move |_event, window, cx| {
            cx.update_global::<GameStore, _>(|store, _cx| store.set_share(&toggle_id, !share));
            crate::stores::presence_refresh::request(cx);
            window.refresh();
        }),
    )
    .into_any_element()
}

const OVERLAY_OFF_OPACITY: f32 = 0.5;

fn overlay_button(game_id: &str, overlay: bool, cx: &App) -> AnyElement {
    let toggle_id = game_id.to_owned();
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("game-overlay-tooltip-{game_id}")),
        crate::components::tooltip::props(if overlay {
            t("settings:registeredGames.overlayOn")
        } else {
            t("settings:registeredGames.overlayOff")
        }),
    )
    .child(
        div()
            .when(!overlay, |button| button.opacity(OVERLAY_OFF_OPACITY))
            .child(
                IconButton::new(
                    SharedString::from(format!("game-overlay-{game_id}")),
                    Icon::new(IconName::MonitorPlay).weight(if overlay {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    }),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("settings:registeredGames.toggleOverlay"))
                .on_click(move |_event, window, cx| {
                    cx.update_global::<GameStore, _>(|store, _cx| {
                        store.set_overlay(&toggle_id, !overlay)
                    });
                    crate::stores::presence_refresh::request(cx);
                    window.refresh();
                }),
            ),
    )
    .into_any_element()
}

fn remove_button(game_id: &str, cx: &App) -> AnyElement {
    let remove_id = game_id.to_owned();
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("game-remove-tooltip-{game_id}")),
        crate::components::tooltip::props(t("settings:registeredGames.remove")),
    )
    .child(
        IconButton::new(
            SharedString::from(format!("game-remove-{game_id}")),
            Icon::new(IconName::Trash).weight(Weight::Fill),
            IconButtonProps {
                variant: Variant::Plain,
                size: SizeValue::Size(Size::Sm),
                color: ButtonColor::from(Color::Danger),
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(t("settings:registeredGames.remove"))
        .on_click(move |_event, window, cx| {
            cx.update_global::<GameStore, _>(|store, _cx| store.remove_custom_game(&remove_id));
            crate::stores::presence_refresh::request(cx);
            window.refresh();
        }),
    )
    .into_any_element()
}

fn add_popover(state: &Entity<RegisteredGamesState>, cx: &App) -> Option<AnyElement> {
    let current = state.read(cx);
    if !current.popover_open {
        return None;
    }
    let anchor = current.add_button_bounds.get()?;
    let options: Vec<SelectOption> = current
        .options
        .iter()
        .map(|option| SelectOption {
            value: option.exe.clone().into(),
            label: option.label.clone().into(),
            variant: None,
            content: None,
        })
        .collect();
    let selected = current.selected_exe.clone().map(SharedString::from);
    let has_selection = selected.is_some();
    let select_state = state.clone();
    let cancel_state = state.clone();
    let add_state = state.clone();
    let defaults = button::default_props();
    Some(
        deferred(
            anchored()
                .position(point(
                    anchor.center().x,
                    anchor.bottom() + px(POPOVER_OFFSET),
                ))
                .anchor(gpui::Anchor::TopCenter)
                .snap_to_window()
                .child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Outlined,
                            elevation: paper::embossed(
                                POPOVER_ELEVATION_EMBOSSED,
                                POPOVER_ELEVATION,
                            ),
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .id("registered-games-add-popover")
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        mutualzz_ui::QUICK_TRANSITION,
                        gpui::css_ease,
                    )
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .p(theme_spacing(2.0))
                    .rounded(px(POPOVER_RADIUS))
                    .min_w(px(POPOVER_MIN_WIDTH))
                    .max_w(px(POPOVER_MAX_WIDTH))
                    .occlude()
                    .child(mutualzz_ui::occluder())
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::BOLD)
                            .child(format!(
                                "{} {}",
                                t("settings:registeredGames.notSeeing"),
                                t("settings:registeredGames.addIt")
                            )),
                    )
                    .child(
                        Select::new(
                            "registered-games-process",
                            SelectProps::default(),
                            options,
                            selected,
                        )
                        .placeholder(t("settings:registeredGames.selectProcess"))
                        .on_change(move |value, _window, cx| {
                            select_state.update(cx, |state, cx| {
                                state.selected_exe = Some(value.to_string());
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(theme_spacing(1.0))
                            .child(
                                Button::new(
                                    "registered-games-cancel",
                                    t("common:cancel"),
                                    ButtonProps {
                                        variant: Variant::Plain,
                                        color: ButtonColor::from(Color::Neutral),
                                        ..defaults
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        cancel_state
                                            .update(cx, |state, cx| state.close_add_popover(cx));
                                    },
                                ),
                            )
                            .child(
                                Button::new(
                                    "registered-games-add",
                                    t("settings:registeredGames.addGame"),
                                    ButtonProps {
                                        color: ButtonColor::from(Color::Primary),
                                        disabled: !has_selection,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        add_state
                                            .update(cx, |state, cx| state.add_selected_game(cx));
                                    },
                                ),
                            ),
                    ),
                ),
        )
        .with_priority(POPOVER_PRIORITY)
        .into_any_element(),
    )
}

pub fn app_registered_games_settings(
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state("registered-games-state", cx, |_window, cx| {
        RegisteredGamesState::new(cx)
    });
    let theme = cx.theme().clone();
    let muted = theme.typography.colors.muted;
    let snapshot_current = state.read(cx).current.clone();
    let now_ms = state.read(cx).now_ms;
    let store = cx.global::<GameStore>();
    let shared_current: Vec<CurrentGame> = snapshot_current
        .iter()
        .filter(|game| store.is_shared(&game.entry.id))
        .cloned()
        .collect();
    let playing_ids: Vec<String> = snapshot_current
        .iter()
        .map(|game| game.entry.id.clone())
        .collect();

    let mut rows: Vec<(GameCatalogEntry, bool, bool, Option<i64>)> = Vec::new();
    for game in store.custom() {
        let preference = store.preference(&game.id);
        rows.push((
            GameCatalogEntry {
                id: game.id.clone(),
                name: game.name.clone(),
                exes: game.exes.clone(),
                paths: None,
                arg_matchers: None,
            },
            true,
            playing_ids.contains(&game.id),
            preference.last_played_at.or(Some(game.created_at)),
        ));
    }
    for entry in store.official() {
        let preference = store.preference(&entry.id);
        let playing = playing_ids.contains(&entry.id);
        if !playing && preference.last_played_at.is_none() {
            continue;
        }
        if rows.iter().any(|(existing, ..)| existing.id == entry.id) {
            continue;
        }
        rows.push((entry.clone(), false, playing, preference.last_played_at));
    }
    rows.sort_by(|first, second| {
        second
            .2
            .cmp(&first.2)
            .then_with(|| second.3.unwrap_or(0).cmp(&first.3.unwrap_or(0)))
    });

    let current_rows: Vec<AnyElement> = shared_current
        .iter()
        .map(|game| {
            let thumb = game_thumb(&game.entry, game.custom, true, rest, cx);
            let label = game_name_label(
                &state,
                &game.entry.id,
                &game.entry.name,
                !game.custom,
                game.custom,
                cx,
            );
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.5))
                .p(theme_spacing(1.5))
                .rounded(px(ROW_RADIUS))
                .bg(with_alpha(theme.colors.success, PLAYING_TINT_ALPHA))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.25))
                        .min_w_0()
                        .flex_1()
                        .child(thumb)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.15))
                                .min_w_0()
                                .flex_1()
                                .child(label)
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(t("settings:registeredGames.nowPlaying")),
                                ),
                        ),
                )
                .child(share_button(&game.entry.id, true, cx))
                .into_any_element()
        })
        .collect();

    let added_rows: Vec<AnyElement> = rows
        .iter()
        .map(|(entry, custom, playing, last_played_at)| {
            let preference = cx.global::<GameStore>().preference(&entry.id);
            let share = preference.share;
            let overlay = preference.overlay;
            let thumb = game_thumb(entry, *custom, *playing, rest, cx);
            let label = game_name_label(&state, &entry.id, &entry.name, !custom, *custom, cx);
            let status = if *playing {
                t("settings:registeredGames.nowPlaying").to_owned()
            } else {
                format_last_played(*last_played_at, now_ms)
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.5))
                .min_w_0()
                .py(theme_spacing(0.75))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.25))
                        .min_w_0()
                        .flex_1()
                        .child(thumb)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.2))
                                .min_w_0()
                                .flex_1()
                                .child(label)
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(status),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(0.5))
                        .when(crate::main_process::overlay::is_supported(), |actions| {
                            actions.child(overlay_button(&entry.id, overlay, cx))
                        })
                        .child(share_button(&entry.id, share, cx))
                        .when(*custom, |actions| {
                            actions.child(remove_button(&entry.id, cx))
                        }),
                )
                .into_any_element()
        })
        .collect();

    let bounds_cell = state.read(cx).add_button_bounds.clone();
    let open_state = state.clone();
    let add_link = div()
        .on_children_prepainted(move |children_bounds, _window, _cx| {
            bounds_cell.set(children_bounds.first().copied());
        })
        .child(
            Button::new(
                "registered-games-add-it",
                t("settings:registeredGames.addIt"),
                ButtonProps {
                    variant: Variant::Plain,
                    color: ButtonColor::from(Color::Primary),
                    size: SizeValue::Size(Size::Sm),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                open_state.update(cx, |state, cx| state.open_add_popover(cx));
            }),
        );

    let mut current_children: Vec<AnyElement> = if current_rows.is_empty() {
        vec![
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:registeredGames.noCurrentGame"))
                .into_any_element(),
        ]
    } else {
        vec![
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .children(current_rows)
                .into_any_element(),
        ]
    };
    current_children.push(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(theme_spacing(0.5))
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("settings:registeredGames.notSeeing"))
            .child(add_link)
            .into_any_element(),
    );
    let added_children: Vec<AnyElement> = if added_rows.is_empty() {
        vec![
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:registeredGames.empty"))
                .into_any_element(),
        ]
    } else {
        added_rows
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect()
    };

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .child(settings_section(
            &t("settings:registeredGames.currentGame"),
            current_children,
            cx,
        ))
        .child(settings_section_described(
            &t("settings:registeredGames.addedGames"),
            Some(&t("settings:registeredGames.addedGamesDescription")),
            added_children,
            cx,
        ))
        .children(add_popover(&state, cx))
}
