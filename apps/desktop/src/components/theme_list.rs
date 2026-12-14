use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, FocusHandle, FontWeight, SharedString, Window, div, prelude::*, px,
    relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_themes::{ThemeCollection, theme_collection};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, InputProps, StyledTypography,
    SurfaceLayers, Tooltip, TooltipPlacement, TooltipProps, surface,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, Theme, ThemeKind, TypographyLevel, Variant, theme_spacing,
};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::{button, icon_button, tooltip};
use crate::stores::theme_store::built_in_themes;

pub type DeleteHandler = Rc<dyn Fn(&mut Window, &mut App)>;

const ROW_HEIGHT: f32 = 40.0;
const ROW_RADIUS: f32 = 6.0;
const ROW_FONT_SIZE: f32 = 14.0;
const ROW_PADDING_LEFT: f32 = 4.0;
const ROW_PADDING_RIGHT: f32 = 3.0;
const ROW_DELETE_PADDING_RIGHT: f32 = 40.0;
const ROW_BORDER_ALPHA: f32 = 0.16;
const ACCENT_WIDTH: f32 = 5.0;
const CHECK_SIZE: f32 = 14.0;
const RING_WIDTH: f32 = 2.0;
const RING_OFFSET: f32 = 1.0;
const DELETE_RIGHT: f32 = 6.0;
const COLUMN_MIN_WIDTH: f32 = 190.0;
pub const GRID_GAP: f32 = 2.5;
const LIST_PADDING: f32 = 1.0;
const SEARCH_MIN_WIDTH: f32 = 180.0;
const BASE_THEME_IDS: [&str; 2] = ["baseDark", "baseLight"];
const DETAIL_MAX_WIDTH: f32 = 0.5;
const DETAIL_FONT_SIZE: f32 = 12.0;
const DETAIL_OPACITY: f32 = 0.7;

pub type ThemeSelect = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;
pub type ThemeDelete = Rc<dyn Fn(String, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeFilter {
    All,
    Dark,
    Light,
}

const TYPE_FILTERS: [TypeFilter; 3] = [TypeFilter::All, TypeFilter::Dark, TypeFilter::Light];

impl TypeFilter {
    fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::All => "settings:themeCreator.manage.all",
            Self::Dark => "settings:themeCreator.filters.dark",
            Self::Light => "settings:themeCreator.filters.light",
        }
    }

    fn includes(self, kind: ThemeKind) -> bool {
        match self {
            Self::All => true,
            Self::Dark => kind == ThemeKind::Dark,
            Self::Light => kind == ThemeKind::Light,
        }
    }
}

pub struct ThemeListState {
    search: SharedString,
    filter: TypeFilter,
}

impl Default for ThemeListState {
    fn default() -> Self {
        Self {
            search: SharedString::default(),
            filter: TypeFilter::All,
        }
    }
}

impl ThemeListState {
    pub fn search(&self) -> &str {
        self.search.trim()
    }

    pub fn kind_filter(&self) -> Option<&'static str> {
        match self.filter {
            TypeFilter::All => None,
            filter => Some(filter.id()),
        }
    }

    pub fn matches(&self, kind: ThemeKind, name: &str) -> bool {
        let query = self.search.trim().to_lowercase();
        self.filter.includes(kind) && (query.is_empty() || name.to_lowercase().contains(&query))
    }
}

pub fn theme_search_input(id: &str, state: &Entity<ThemeListState>, cx: &App) -> AnyElement {
    let search = state.read(cx).search.clone();
    let search_state = state.clone();
    ControlledInput::new(
        SharedString::from(format!("{id}-search")),
        ControlledInputKind::Single(InputProps {
            size: SizeValue::Size(Size::Sm),
            full_width: true,
            ..InputProps::default()
        }),
    )
    .value(search)
    .placeholder(t("settings:profile.inspector.appearance.searchThemes"))
    .on_change(move |value, _window, cx| {
        search_state.update(cx, |state, cx| {
            state.search = value;
            cx.notify();
        });
    })
    .into_any_element()
}

pub fn theme_filter_buttons(id: &str, state: &Entity<ThemeListState>, cx: &App) -> AnyElement {
    let filter = state.read(cx).filter;
    let buttons = TYPE_FILTERS.map(|option| {
        let filter_state = state.clone();
        Button::new(
            SharedString::from(format!("{id}-filter-{}", option.id())),
            t(option.label_key()),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: if option == filter {
                    Variant::Soft
                } else {
                    Variant::Plain
                },
                ..button::default_props()
            },
        )
        .on_click(move |_event, _window, cx| {
            filter_state.update(cx, |state, cx| {
                state.filter = option;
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

pub struct ThemeListProps {
    pub id: &'static str,
    pub width: f32,
    pub max_height: Option<f32>,
    pub selected_id: Option<String>,
    pub none_label: String,
    pub none_theme: Option<Theme>,
    pub custom_themes: Vec<Theme>,
    pub removed_theme_ids: Vec<String>,
    pub saved_themes: Vec<Theme>,
    pub custom_label: String,
    pub custom_empty_label: Option<String>,
    pub on_select: ThemeSelect,
    pub on_delete: Option<ThemeDelete>,
}

fn sorted(mut themes: Vec<Theme>) -> Vec<Theme> {
    themes.sort_by_key(|theme| {
        let base_position = BASE_THEME_IDS
            .iter()
            .position(|id| theme.id.as_ref() == *id)
            .unwrap_or(BASE_THEME_IDS.len());
        (base_position, theme.name.to_lowercase())
    });
    themes
}

pub fn system_theme(window: &Window) -> Option<Theme> {
    let id = match window.appearance() {
        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => "baseDark",
        gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => "baseLight",
    };
    crate::stores::theme_store::find_theme(id).cloned()
}

pub struct ThemeRow {
    pub id: SharedString,
    pub name: SharedString,
    pub description: SharedString,
    pub theme: Option<Theme>,
    pub selected: bool,
    pub detail: Option<SharedString>,
}

pub struct ThemeRowDelete {
    pub label: String,
    pub on_delete: DeleteHandler,
}

pub fn theme_row(
    row: ThemeRow,
    on_select: impl Fn(&mut Window, &mut App) + 'static,
    delete: Option<ThemeRowDelete>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ThemeRow {
        id,
        name,
        description,
        theme,
        selected,
        detail,
    } = row;
    let app_theme = cx.theme().clone();
    let primary = app_theme.colors.primary;
    let app_text = app_theme.typography.colors.primary;
    let text_color = theme
        .as_ref()
        .map_or(app_text, |theme| theme.typography.colors.primary);
    let accent = theme.as_ref().map(|theme| theme.colors.primary);
    let layers = theme.as_ref().map_or_else(SurfaceLayers::default, |theme| {
        SurfaceLayers::from(theme.colors.background.resolve())
    });
    let focus_handle: FocusHandle = window
        .use_keyed_state(
            SharedString::from(format!("{id}-focus")),
            cx,
            |_window, cx| cx.focus_handle().tab_stop(true),
        )
        .read(cx)
        .clone();
    let focused = focus_handle.is_focused(window) && window.last_input_was_keyboard();
    let on_select = Rc::new(on_select);
    let key_select = on_select.clone();
    let padding_right = if delete.is_some() {
        px(ROW_DELETE_PADDING_RIGHT)
    } else {
        theme_spacing(ROW_PADDING_RIGHT)
    };
    let button_row = surface(
        div()
            .flex()
            .flex_row()
            .items_center()
            .relative()
            .gap(theme_spacing(2.0))
            .w_full()
            .h(px(ROW_HEIGHT))
            .pl(theme_spacing(ROW_PADDING_LEFT))
            .pr(padding_right)
            .overflow_hidden()
            .border_1()
            .border_color(app_text.opacity(ROW_BORDER_ALPHA))
            .rounded(px(ROW_RADIUS)),
        layers,
    )
    .id(id.clone())
    .track_focus(&focus_handle)
    .cursor_pointer()
    .user_select_none()
    .hover(move |style| style.border_color(primary))
    .on_click(move |_event, window, cx| on_select(window, cx))
    .on_key_down(move |event, window, cx| {
        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
            cx.stop_propagation();
            key_select(window, cx);
        }
    })
    .children(accent.map(|accent| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(ACCENT_WIDTH))
            .rounded_l(px(ROW_RADIUS))
            .bg(accent)
    }))
    .child(
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_size(px(ROW_FONT_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text_color)
            .child(name),
    )
    .when_some(detail, |row, detail| {
        row.child(
            div()
                .min_w_0()
                .max_w(gpui::relative(DETAIL_MAX_WIDTH))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(px(DETAIL_FONT_SIZE))
                .font_weight(FontWeight::NORMAL)
                .text_color(text_color)
                .opacity(DETAIL_OPACITY)
                .child(detail),
        )
    })
    .when(selected, |row| {
        row.child(
            div().flex_none().text_color(text_color).child(
                Icon::new(IconName::Check)
                    .weight(Weight::Bold)
                    .size(px(CHECK_SIZE)),
            ),
        )
    });
    let hinted = if description.is_empty() {
        button_row.into_any_element()
    } else {
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..tooltip::props(description)
            },
        )
        .child(button_row)
        .into_any_element()
    };
    let ring_inset = -(RING_WIDTH + RING_OFFSET);
    div()
        .relative()
        .flex()
        .flex_col()
        .min_w_0()
        .child(hinted)
        .when(selected || focused, |wrapper| {
            wrapper.child(
                div()
                    .absolute()
                    .top(px(ring_inset))
                    .left(px(ring_inset))
                    .right(px(ring_inset))
                    .bottom(px(ring_inset))
                    .border(px(RING_WIDTH))
                    .border_color(primary)
                    .rounded(px(ROW_RADIUS + RING_WIDTH + RING_OFFSET)),
            )
        })
        .children(delete.map(|delete| {
            let ThemeRowDelete { label, on_delete } = delete;
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(px(DELETE_RIGHT))
                .flex()
                .items_center()
                .child(
                    Tooltip::new(
                        SharedString::from(format!("{id}-delete-tooltip")),
                        TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..tooltip::props(label.clone())
                        },
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("{id}-delete")),
                            Icon::new(IconName::Trash).weight(Weight::Fill),
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Plain,
                                color: Color::Danger.into(),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(label)
                        .on_click(move |_event, window, cx| {
                            cx.stop_propagation();
                            on_delete(window, cx);
                        }),
                    ),
                )
        }))
        .into_any_element()
}

pub fn theme_group(label: String, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(div().typography(TypographyLevel::LabelXs).child(label))
        .child(content)
        .into_any_element()
}

#[derive(IntoElement)]
pub struct ThemeList(pub ThemeListProps);

impl RenderOnce for ThemeList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        theme_list(self.0, window, cx)
    }
}

fn theme_list(props: ThemeListProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let ThemeListProps {
        id,
        width,
        max_height,
        selected_id,
        none_label,
        none_theme,
        custom_themes,
        removed_theme_ids,
        saved_themes,
        custom_label,
        custom_empty_label,
        on_select,
        on_delete,
    } = props;
    let state = window.use_keyed_state(
        SharedString::from(format!("{id}-state")),
        cx,
        |_window, _cx| ThemeListState::default(),
    );
    let query_is_empty = state.read(cx).search.trim().is_empty();
    let grid_gap = f32::from(theme_spacing(GRID_GAP));
    let inner_width = width - f32::from(theme_spacing(LIST_PADDING)) * 2.0;
    let columns =
        (((inner_width + grid_gap) / (COLUMN_MIN_WIDTH + grid_gap)).floor() as u16).max(1);
    let grid = |rows: Vec<AnyElement>| {
        div()
            .grid()
            .grid_cols(columns)
            .gap(theme_spacing(GRID_GAP))
            .children(rows)
            .into_any_element()
    };
    let rows = |themes: Vec<Theme>, deletable: bool, window: &mut Window, cx: &mut App| {
        themes
            .into_iter()
            .map(|theme| {
                let theme_id = theme.id.to_string();
                let removed = removed_theme_ids.contains(&theme_id);
                let select = on_select.clone();
                let select_id = theme_id.clone();
                let delete = on_delete
                    .clone()
                    .filter(|_delete| deletable)
                    .map(|on_delete| {
                        let delete_id = theme_id.clone();
                        ThemeRowDelete {
                            label: t("settings:themeCreator.actions.deleteTheme"),
                            on_delete: Rc::new(move |window, cx| {
                                on_delete(delete_id.clone(), window, cx)
                            }),
                        }
                    });
                theme_row(
                    ThemeRow {
                        id: format!("{id}-{theme_id}").into(),
                        name: theme.name.clone(),
                        description: theme.description.clone(),
                        selected: selected_id.as_deref() == Some(theme_id.as_str()),
                        detail: removed.then(|| t("settings:themeCreator.library.removed").into()),
                        theme: Some(theme),
                    },
                    move |window, cx| {
                        if !removed {
                            select(Some(select_id.clone()), window, cx)
                        }
                    },
                    delete,
                    window,
                    cx,
                )
            })
            .collect::<Vec<AnyElement>>()
    };

    let mut groups: Vec<AnyElement> = Vec::new();
    if query_is_empty {
        let select_none = on_select.clone();
        let none_row = theme_row(
            ThemeRow {
                id: format!("{id}-none").into(),
                name: none_label.into(),
                description: SharedString::default(),
                theme: none_theme,
                selected: selected_id.is_none(),
                detail: None,
            },
            move |window, cx| select_none(None, window, cx),
            None,
            window,
            cx,
        );
        groups.push(grid(vec![none_row]));
    }
    let custom = sorted(
        custom_themes
            .into_iter()
            .filter(|theme| state.read(cx).matches(theme.kind, &theme.name))
            .collect(),
    );
    let has_custom = !custom.is_empty();
    if has_custom {
        let custom_rows = rows(custom, true, window, cx);
        groups.push(theme_group(custom_label, grid(custom_rows)));
    } else if let Some(empty_label) = custom_empty_label.filter(|_label| query_is_empty) {
        let muted = cx.theme().typography.colors.muted;
        groups.push(theme_group(
            custom_label,
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(empty_label)
                .into_any_element(),
        ));
    }
    let saved = sorted(
        saved_themes
            .into_iter()
            .filter(|theme| state.read(cx).matches(theme.kind, &theme.name))
            .collect(),
    );
    let has_saved = !saved.is_empty();
    if has_saved {
        let saved_rows = rows(saved, false, window, cx);
        groups.push(theme_group(
            t("settings:appearance.savedThemes"),
            grid(saved_rows),
        ));
    }
    let built_in = sorted(
        built_in_themes()
            .iter()
            .filter(|theme| state.read(cx).matches(theme.kind, &theme.name))
            .cloned()
            .collect(),
    );
    for collection in ThemeCollection::ORDER {
        let themes: Vec<Theme> = built_in
            .iter()
            .filter(|theme| {
                theme_collection(&theme.id).unwrap_or(ThemeCollection::Classic) == collection
            })
            .cloned()
            .collect();
        if themes.is_empty() {
            continue;
        }
        let collection_rows = rows(themes, false, window, cx);
        groups.push(theme_group(
            t(collection.label_key()),
            grid(collection_rows),
        ));
    }
    let nothing_found = built_in.is_empty() && !has_custom && !has_saved;
    let muted = cx.theme().typography.colors.muted;

    let search_input = theme_search_input(id, &state, cx);
    let filters = theme_filter_buttons(id, &state, cx);

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .gap(theme_spacing(3.0))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(px(SEARCH_MIN_WIDTH))
                        .min_w_0()
                        .child(search_input),
                )
                .child(filters),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-scroll")))
                .flex()
                .flex_col()
                .w_full()
                .max_w(relative(1.0))
                .gap(theme_spacing(5.0))
                .p(theme_spacing(LIST_PADDING))
                .when_some(max_height, |list, max_height| {
                    list.max_h(px(max_height)).overflow_y_scroll()
                })
                .children(groups)
                .when(nothing_found, |list| {
                    list.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("settings:profile.inspector.appearance.noThemesFound")),
                    )
                }),
        )
        .into_any_element()
}
