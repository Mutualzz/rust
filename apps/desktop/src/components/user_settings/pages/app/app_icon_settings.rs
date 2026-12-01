use gpui::{
    AnyElement, App, BoxShadow, Entity, FontWeight, SharedString, Window, div, point, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, DividerColor, DividerInset, DividerProps, DividerText, Tooltip, TooltipPlacement,
    TooltipProps, divider_with_text,
};
use mutualzz_ui_core::{Theme, TypographyColor, TypographyLevel, theme_spacing};

use crate::components::logo::theme_logo;
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::state::SettingsState;
use crate::components::settings::virtual_rows::{VirtualRowsProps, virtual_rows};
use crate::components::tooltip;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceAction, AppearanceProps,
};
use crate::stores::theme_store::built_in_themes;

const BLOB_SIZE: f32 = 64.0;
const BLOB_RING: f32 = 3.0;
const BADGE_SIZE: f32 = 24.0;
const BADGE_ICON_SIZE: f32 = 12.0;
const BADGE_BORDER: f32 = 2.0;
const GRID_PADDING: f32 = 12.0;
const GRID_GAP: f32 = 10.0;
const GRID_ROW_GAP: f32 = 16.0;
const DIVIDER_TEXT_PADDING: f32 = 5.0;

fn check_badge(icon: IconName, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .absolute()
        .top(theme_spacing(-1.0))
        .right(theme_spacing(-2.0))
        .flex()
        .items_center()
        .justify_center()
        .size(px(BADGE_SIZE))
        .rounded_full()
        .border(px(BADGE_BORDER))
        .border_color(theme.colors.surface.solid())
        .bg(theme.colors.primary)
        .child(
            Icon::new(icon)
                .size(px(BADGE_ICON_SIZE))
                .color(theme.typography.colors.primary),
        )
}

fn icon_blob(
    id: SharedString,
    content: gpui::Div,
    tooltip_text: String,
    badge: Option<IconName>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let primary = cx.theme().colors.primary;
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            placement: TooltipPlacement::Top,
            typography_level: TypographyLevel::BodySm,
            ..tooltip::props(tooltip_text)
        },
    )
    .child(
        div()
            .relative()
            .size(px(BLOB_SIZE))
            .child(
                content
                    .id(id)
                    .size(px(BLOB_SIZE))
                    .rounded_full()
                    .shadow(vec![BoxShadow {
                        color: primary,
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(0.0),
                        spread_radius: px(BLOB_RING),
                        inset: false,
                    }])
                    .cursor_pointer()
                    .on_click(move |_event, window, cx| on_click(window, cx)),
            )
            .children(badge.map(|icon| check_badge(icon, cx))),
    )
    .into_any_element()
}

fn grid_columns(available_width: f32) -> (usize, f32) {
    let inner = (available_width - GRID_PADDING * 2.0).max(BLOB_SIZE);
    let columns = (((inner + GRID_GAP) / (BLOB_SIZE + GRID_GAP)).floor() as usize).max(1);
    let cell_width = (inner - GRID_GAP * (columns as f32 - 1.0)) / columns as f32;
    (columns, cell_width)
}

pub fn app_icon_settings(
    props: AppearanceProps,
    settings: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let AppearanceProps {
        values,
        content_width,
        on_action,
    } = props;
    let (columns, cell_width) = grid_columns(content_width - f32::from(theme_spacing(4.0)) * 2.0);
    let current_icon = values.current_icon;
    let default_entries: Vec<Option<&Theme>> = std::iter::once(None)
        .chain(built_in_themes().iter().map(Some))
        .collect();
    let user_entries: Vec<Option<&Theme>> = values.icon_themes.iter().map(Some).collect();
    let render_entry = |entry: Option<&Theme>, cx: &mut App| {
        let is_current = current_icon.as_deref() == entry.map(|theme| theme.id.as_ref());
        let select_action = on_action.clone();
        let icon_id = entry.map(|theme| theme.id.to_string());
        let (id, content, tooltip_text, badge) = match entry {
            Some(theme) => (
                SharedString::from(format!("icon-{}", theme.id)),
                theme_logo(theme),
                t_args("settings:appearance.themeIcon", &[("name", &theme.name)]),
                is_current.then_some(IconName::Check),
            ),
            None => (
                SharedString::from("icon-adaptive"),
                theme_logo(cx.theme()),
                t("settings:appearance.adaptWithCurrentTheme"),
                Some(if is_current {
                    IconName::Check
                } else {
                    IconName::Repeat
                }),
            ),
        };
        icon_blob(
            id,
            content,
            tooltip_text,
            badge,
            move |window, cx| {
                if !is_current {
                    select_action(AppearanceAction::SelectIcon(icon_id.clone()), window, cx);
                }
            },
            cx,
        )
    };
    let scroll = settings.read(cx).scroll().clone();
    let grid = |id: &'static str,
                title_key: &str,
                entries: &[Option<&Theme>],
                window: &mut Window,
                cx: &mut App| {
        let rows = virtual_rows(
            VirtualRowsProps {
                id: id.into(),
                scroll: &scroll,
                row_count: entries.len().div_ceil(columns),
                row_height: BLOB_SIZE,
                row_gap: GRID_ROW_GAP,
            },
            |row, _window, cx| {
                let start = row * columns;
                let end = (start + columns).min(entries.len());
                let cells: Vec<AnyElement> = entries[start..end]
                    .iter()
                    .map(|entry| {
                        div()
                            .flex_none()
                            .w(px(cell_width))
                            .child(render_entry(*entry, cx))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_row()
                    .gap(px(GRID_GAP))
                    .children(cells)
                    .into_any_element()
            },
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(divider_with_text(
                DividerProps {
                    line_color: DividerColor::Typography(TypographyColor::Muted),
                    inset: DividerInset::HalfStart,
                    ..DividerProps::default()
                },
                DividerText {
                    text: t(title_key).into(),
                    color: DividerColor::Typography(TypographyColor::Primary),
                    padding: DIVIDER_TEXT_PADDING,
                    level: TypographyLevel::BodySm,
                    font_weight: FontWeight::BOLD,
                },
                cx,
            ))
            .child(div().p(px(GRID_PADDING)).child(rows))
            .into_any_element()
    };
    let default_grid = grid(
        "app-default-icon-rows",
        "settings:appearance.defaultIcons",
        &default_entries,
        window,
        cx,
    );
    let user_grid = (!user_entries.is_empty()).then(|| {
        grid(
            "app-user-icon-rows",
            "settings:appearance.yourIcons",
            &user_entries,
            window,
            cx,
        )
    });
    settings_card(cx)
        .gap(theme_spacing(2.5))
        .child(default_grid)
        .children(user_grid)
        .into_any_element()
}
