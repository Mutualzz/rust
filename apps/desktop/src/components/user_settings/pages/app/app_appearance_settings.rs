use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, FontWeight, Hsla, SharedString, Window, WindowAppearance, div,
    linear_color_stop, linear_gradient, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, DividerColor, DividerInset, DividerProps, DividerText, PaperProps, PaperVariant,
    StyledTypography, Tooltip, TooltipProps, divider_with_text, paper,
};
use mutualzz_ui_core::{
    ColorLike, Theme, ThemeStyle, TypographyColor, TypographyLevel, UiDensityScale, parse_color,
    theme_spacing,
};

use crate::components::logo::theme_logo;
use crate::components::user_settings::settings_field::{
    settings_action_row, settings_section, settings_select_field, settings_toggle_row,
};
use crate::stores::theme_store::built_in_themes;

const BLOB_SIZE: f32 = 64.0;
const BLOB_RING: f32 = 3.0;
const BADGE_SIZE: f32 = 24.0;
const BADGE_ICON_SIZE: f32 = 12.0;
const BADGE_BORDER: f32 = 2.0;
const GRID_PADDING: f32 = 12.0;
const GRID_GAP: f32 = 10.0;
const SCROLL_GRID_HEIGHT: f32 = 160.0;
const SCROLL_ITEM_PADDING_Y: f32 = 4.0;
const PANEL_RADIUS: f32 = 10.0;
const DIVIDER_TEXT_PADDING: f32 = 5.0;
const GRADIENT_ANGLE: f32 = 90.0;
pub(crate) const BASE_DARK_ID: &str = "baseDark";
const USER_THEME_DELETE_SIZE: f32 = 12.0;
const USER_THEMES_HEIGHT: f32 = 80.0;
const USER_THEMES_TALL_HEIGHT: f32 = 160.0;
const USER_THEMES_TALL_THRESHOLD: usize = 10;
pub(crate) const BASE_LIGHT_ID: &str = "baseLight";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppearanceAction {
    SelectTheme(Option<String>),
    DeleteTheme(String),
    CreateTheme,
    SetPreferEmbossed(bool),
    SelectIcon(Option<String>),
    SetDefaultMemberListVisible(bool),
    ResetChannelListWidth,
    ResetDmChannelListWidth,
    ResetCollapsedCategories,
    ResetSpaceOrder,
    SetDontShowLinkWarning(bool),
    SetReducedMotion(bool),
    SetHighContrast(bool),
    SetUiDensity(UiDensityScale),
}

pub type AppearanceHandler = Rc<dyn Fn(AppearanceAction, &mut Window, &mut App)>;

#[derive(Clone, Default)]
pub struct AppearanceValues {
    pub current_theme_id: Option<String>,
    pub user_themes: Vec<Theme>,
    pub prefer_embossed: bool,
    pub current_icon: Option<String>,
    pub default_member_list_visible: bool,
    pub dont_show_link_warning: bool,
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub ui_density: UiDensityScale,
}

pub struct AppearanceProps {
    pub values: AppearanceValues,
    pub content_width: f32,
    pub on_action: AppearanceHandler,
}

fn color_like_fill(color: ColorLike) -> gpui::Background {
    match color {
        ColorLike::Solid(color) => color.into(),
        ColorLike::LinearGradient(gradient) => {
            let first = gradient
                .stops
                .first()
                .and_then(|stop| parse_color(stop.color))
                .unwrap_or(gradient.final_stop);
            linear_gradient(
                GRADIENT_ANGLE,
                linear_color_stop(first, 0.0),
                linear_color_stop(gradient.final_stop, 1.0),
            )
        }
    }
}

fn check_badge(icon: IconName, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .absolute()
        .top(px(-1.0))
        .right(px(-2.0))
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

pub(crate) fn color_circle(background: ColorLike) -> gpui::Div {
    div().rounded_full().bg(color_like_fill(background))
}

pub(crate) fn theme_blob(
    id: SharedString,
    content: gpui::Div,
    tooltip: String,
    badge: Option<IconName>,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let primary: Hsla = cx.theme().colors.primary;
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            typography_level: TypographyLevel::BodySm,
            ..crate::components::tooltip::props(tooltip)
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

pub(crate) struct GridLayout {
    columns: usize,
    cell_width: f32,
}

pub(crate) fn grid_layout(available_width: f32) -> GridLayout {
    let inner = (available_width - GRID_PADDING * 2.0).max(BLOB_SIZE);
    let columns = (((inner + GRID_GAP) / (BLOB_SIZE + GRID_GAP)).floor() as usize).max(1);
    let cell_width = (inner - GRID_GAP * (columns as f32 - 1.0)) / columns as f32;
    GridLayout {
        columns,
        cell_width,
    }
}

pub(crate) fn blob_grid(
    id: &'static str,
    blobs: Vec<AnyElement>,
    layout: &GridLayout,
    scroll: bool,
) -> AnyElement {
    let cell_width = layout.cell_width;
    let mut rows = Vec::new();
    let mut blobs = blobs.into_iter().peekable();
    while blobs.peek().is_some() {
        let cells: Vec<_> = blobs.by_ref().take(layout.columns).collect();
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(GRID_GAP))
                .children(cells.into_iter().map(|blob| {
                    div()
                        .flex_none()
                        .w(px(cell_width))
                        .when(scroll, |cell| cell.py(px(SCROLL_ITEM_PADDING_Y)))
                        .child(blob)
                })),
        );
    }
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(GRID_GAP))
        .p(px(GRID_PADDING))
        .w_full()
        .when(scroll, |grid| {
            grid.h(px(SCROLL_GRID_HEIGHT)).overflow_y_scroll()
        })
        .children(rows)
        .into_any_element()
}

pub(crate) fn section_divider(label: &str, cx: &App) -> gpui::Div {
    divider_with_text(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            inset: DividerInset::HalfStart,
            ..DividerProps::default()
        },
        DividerText {
            text: label.to_owned().into(),
            color: DividerColor::Typography(TypographyColor::Primary),
            padding: DIVIDER_TEXT_PADDING,
            level: TypographyLevel::BodySm,
            font_weight: FontWeight::BOLD,
        },
        cx,
    )
}

pub(crate) fn theme_tooltip(theme: &Theme) -> String {
    let description = if theme.description.is_empty() {
        t("settings:appearance.noDescription")
    } else {
        theme.description.to_string()
    };
    format!("{}\n{description}", theme.name)
}

pub fn app_appearance_settings(
    props: AppearanceProps,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let active_theme_id = cx.theme().id.clone();
    let values = props.values.clone();
    let is_syncing = values.current_theme_id.is_none();
    let prefers_dark = matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    let layout = grid_layout(props.content_width - f32::from(theme_spacing(4.0)) * 2.0);
    let themes = built_in_themes();
    let find = |id: &str| themes.iter().find(|theme| theme.id.as_ref() == id);

    let blob_for = |theme: &Theme| {
        let is_current = !is_syncing && theme.id == active_theme_id;
        let theme_id = theme.id.to_string();
        let on_action = props.on_action.clone();
        let already_current = is_current;
        theme_blob(
            SharedString::from(format!("theme-{}", theme.id)),
            color_circle(theme.colors.background),
            theme_tooltip(theme),
            is_current.then_some(IconName::Check),
            move |window, cx| {
                if !already_current {
                    on_action(
                        AppearanceAction::SelectTheme(Some(theme_id.clone())),
                        window,
                        cx,
                    );
                }
            },
            cx,
        )
    };

    let mut default_blobs: Vec<AnyElement> = [BASE_DARK_ID, BASE_LIGHT_ID]
        .iter()
        .filter_map(|id| find(id))
        .map(blob_for)
        .collect();
    let system_theme = find(if prefers_dark {
        BASE_DARK_ID
    } else {
        BASE_LIGHT_ID
    });
    if let Some(system_theme) = system_theme {
        let on_action = props.on_action.clone();
        default_blobs.push(theme_blob(
            "theme-sync-system".into(),
            color_circle(system_theme.colors.background),
            t("settings:appearance.syncWithSystem").to_owned(),
            Some(if is_syncing {
                IconName::Check
            } else {
                IconName::Repeat
            }),
            move |window, cx| {
                if !is_syncing {
                    on_action(AppearanceAction::SelectTheme(None), window, cx);
                }
            },
            cx,
        ));
    }

    let user_theme_blobs: Vec<AnyElement> = values
        .user_themes
        .iter()
        .map(|theme| {
            let is_current = !is_syncing && theme.id == active_theme_id;
            let delete_id = theme.id.to_string();
            let on_delete = props.on_action.clone();
            let group = SharedString::from(format!("user-theme-group-{}", theme.id));
            div()
                .group(group.clone())
                .relative()
                .child(blob_for(theme))
                .child(
                    div()
                        .absolute()
                        .bottom(px(-3.0))
                        .right(px(-3.0))
                        .when(!is_current, |slot| {
                            slot.invisible().group_hover(group, |style| style.visible())
                        })
                        .child(
                            mutualzz_ui::IconButton::new(
                                SharedString::from(format!("user-theme-delete-{}", theme.id)),
                                Icon::new(IconName::Trash).weight(Weight::Fill),
                                mutualzz_ui::IconButtonProps {
                                    color: mutualzz_ui_core::Color::Danger.into(),
                                    variant: mutualzz_ui_core::Variant::Solid,
                                    size: mutualzz_ui_core::SizeValue::Pixels(
                                        USER_THEME_DELETE_SIZE,
                                    ),
                                    ..mutualzz_ui::IconButtonProps::default()
                                },
                            )
                            .on_click(move |_event, window, cx| {
                                cx.stop_propagation();
                                on_delete(
                                    AppearanceAction::DeleteTheme(delete_id.clone()),
                                    window,
                                    cx,
                                )
                            }),
                        ),
                )
                .into_any_element()
        })
        .collect();
    let user_theme_height = if user_theme_blobs.len() > USER_THEMES_TALL_THRESHOLD {
        USER_THEMES_TALL_HEIGHT
    } else {
        USER_THEMES_HEIGHT
    };

    let color_themes = themes
        .iter()
        .filter(|theme| theme.id.as_ref() != BASE_DARK_ID && theme.id.as_ref() != BASE_LIGHT_ID);
    let normal_blobs: Vec<AnyElement> = color_themes
        .clone()
        .filter(|theme| theme.style == ThemeStyle::Normal)
        .map(blob_for)
        .collect();
    let gradient_blobs: Vec<AnyElement> = color_themes
        .filter(|theme| theme.style == ThemeStyle::Gradient)
        .map(blob_for)
        .collect();

    let current_icon = values.current_icon.clone();
    let icon_blob = |theme: &Theme| {
        let is_current = current_icon.as_deref() == Some(theme.id.as_ref());
        let theme_id = theme.id.to_string();
        let on_action = props.on_action.clone();
        theme_blob(
            SharedString::from(format!("icon-{}", theme.id)),
            theme_logo(theme),
            t_args("settings:appearance.themeIcon", &[("name", &theme.name)]),
            is_current.then_some(IconName::Check),
            move |window, cx| {
                if !is_current {
                    on_action(
                        AppearanceAction::SelectIcon(Some(theme_id.clone())),
                        window,
                        cx,
                    );
                }
            },
            cx,
        )
    };
    let adaptive_selected = current_icon.is_none();
    let adaptive_action = props.on_action.clone();
    let icon_blobs: Vec<AnyElement> = std::iter::once(theme_blob(
        "icon-adaptive".into(),
        theme_logo(cx.theme()),
        t("settings:appearance.adaptWithCurrentTheme").to_owned(),
        Some(if adaptive_selected {
            IconName::Check
        } else {
            IconName::Repeat
        }),
        move |window, cx| {
            if !adaptive_selected {
                adaptive_action(AppearanceAction::SelectIcon(None), window, cx);
            }
        },
        cx,
    ))
    .chain(themes.iter().map(icon_blob))
    .collect();

    let toggle = |id: &'static str,
                  title: &str,
                  description: &str,
                  checked: bool,
                  action: fn(bool) -> AppearanceAction| {
        let on_action = props.on_action.clone();
        settings_toggle_row(
            id,
            title,
            Some(description),
            checked,
            move |checked, window, cx| on_action(action(checked), window, cx),
            cx,
        )
        .into_any_element()
    };
    let reset = |id: &'static str,
                 title: &str,
                 description: &str,
                 action_label: &str,
                 action: AppearanceAction| {
        let on_action = props.on_action.clone();
        settings_action_row(
            id,
            title,
            Some(description),
            action_label,
            move |window, cx| on_action(action.clone(), window, cx),
            cx,
        )
        .into_any_element()
    };
    let layout_rows = vec![
        toggle(
            "default-member-list",
            &t("settings:layout.defaultMemberListVisible"),
            &t("settings:layout.defaultMemberListVisibleDescription"),
            values.default_member_list_visible,
            AppearanceAction::SetDefaultMemberListVisible,
        ),
        reset(
            "reset-channel-list-width",
            &t("settings:layout.resetChannelListWidth"),
            &t("settings:layout.resetChannelListWidthDescription"),
            &t("settings:layout.resetChannelListWidthAction"),
            AppearanceAction::ResetChannelListWidth,
        ),
        reset(
            "reset-dm-list-width",
            &t("settings:layout.resetDmChannelListWidth"),
            &t("settings:layout.resetDmChannelListWidthDescription"),
            &t("settings:layout.resetDmChannelListWidthAction"),
            AppearanceAction::ResetDmChannelListWidth,
        ),
        reset(
            "reset-collapsed-categories",
            &t("settings:layout.resetCollapsedCategories"),
            &t("settings:layout.resetCollapsedCategoriesDescription"),
            &t("settings:layout.resetCollapsedCategoriesAction"),
            AppearanceAction::ResetCollapsedCategories,
        ),
        reset(
            "reset-space-order",
            &t("settings:layout.resetSpaceOrder"),
            &t("settings:layout.resetSpaceOrderDescription"),
            &t("settings:layout.resetSpaceOrderAction"),
            AppearanceAction::ResetSpaceOrder,
        ),
        toggle(
            "dont-show-link-warning",
            &t("settings:privacy.dontShowLinkWarning"),
            &t("settings:privacy.dontShowLinkWarningDescription"),
            values.dont_show_link_warning,
            AppearanceAction::SetDontShowLinkWarning,
        ),
    ];
    let accessibility_rows = vec![
        toggle(
            "reduced-motion",
            &t("settings:accessibility.reducedMotion"),
            &t("settings:accessibility.reducedMotionDescription"),
            values.reduced_motion,
            AppearanceAction::SetReducedMotion,
        ),
        toggle(
            "high-contrast",
            &t("settings:accessibility.highContrast"),
            &t("settings:accessibility.highContrastDescription"),
            values.high_contrast,
            AppearanceAction::SetHighContrast,
        ),
    ];

    div()
        .flex()
        .flex_col()
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .gap(theme_spacing(7.5))
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    ..PaperProps::default()
                },
                cx,
            )
            .flex_col()
            .py(theme_spacing(2.5))
            .px(theme_spacing(4.0))
            .gap(theme_spacing(2.5))
            .rounded(px(PANEL_RADIUS))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyLg)
                            .font_weight(FontWeight::BOLD)
                            .child(t("settings:appearance.themes")),
                    )
                    .child({
                        let on_action = props.on_action.clone();
                        Tooltip::new(
                            "appearance-create-theme-tooltip",
                            TooltipProps {
                                placement: mutualzz_ui::TooltipPlacement::Top,
                                ..crate::components::tooltip::props(t(
                                    "settings:appearance.createCustomTheme",
                                ))
                            },
                        )
                        .child(
                            mutualzz_ui::IconButton::new(
                                "appearance-create-theme",
                                Icon::new(IconName::Palette).weight(Weight::Fill),
                                mutualzz_ui::IconButtonProps {
                                    variant: mutualzz_ui_core::Variant::Soft,
                                    size: mutualzz_ui_core::SizeValue::Size(
                                        mutualzz_ui_core::Size::Sm,
                                    ),
                                    ..crate::components::icon_button::default_props(cx)
                                },
                            )
                            .on_click(move |_event, window, cx| {
                                on_action(AppearanceAction::CreateTheme, window, cx)
                            }),
                        )
                    }),
            )
            .child({
                let on_action = props.on_action.clone();
                settings_toggle_row(
                    "prefer-embossed",
                    &t("settings:appearance.preferEmbossed"),
                    None,
                    values.prefer_embossed,
                    move |checked, window, cx| {
                        on_action(AppearanceAction::SetPreferEmbossed(checked), window, cx)
                    },
                    cx,
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(section_divider(&t("settings:appearance.defaultThemes"), cx))
                    .child(blob_grid("default-themes", default_blobs, &layout, false)),
            )
            .when(!user_theme_blobs.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(section_divider(&t("settings:appearance.yourThemes"), cx))
                        .child(
                            div()
                                .id("user-themes-scroll")
                                .h(px(user_theme_height))
                                .overflow_y_scroll()
                                .child(blob_grid("user-themes", user_theme_blobs, &layout, false)),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb(px(10.0))
                            .child(section_divider(&t("settings:appearance.colorThemes"), cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("settings:appearance.normal")),
                            )
                            .child(blob_grid("normal-themes", normal_blobs, &layout, true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("settings:appearance.gradient")),
                            )
                            .child(blob_grid("gradient-themes", gradient_blobs, &layout, true)),
                    ),
            ),
        )
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    ..PaperProps::default()
                },
                cx,
            )
            .flex_col()
            .py(theme_spacing(2.0))
            .px(theme_spacing(4.0))
            .gap(theme_spacing(2.5))
            .rounded(px(PANEL_RADIUS))
            .child(
                div()
                    .typography(TypographyLevel::BodyLg)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:appearance.icons")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.5))
                    .child(section_divider(&t("settings:appearance.defaultIcons"), cx))
                    .child(blob_grid("default-icons", icon_blobs, &layout, true)),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(7.5))
                .child(settings_section(
                    &t("settings:appearance.uiDensityTitle"),
                    vec![{
                        let on_action = props.on_action.clone();
                        settings_select_field(
                            "ui-density",
                            &t("settings:appearance.uiDensity"),
                            Some(&t("settings:appearance.uiDensityDescription")),
                            values.ui_density.setting_value(),
                            &[
                                ("compact", &t("settings:appearance.uiDensityCompact")),
                                ("default", &t("settings:profile.blocks.quoteDefault")),
                                ("spacious", &t("settings:appearance.uiDensitySpacious")),
                            ],
                            move |value, window, cx| {
                                on_action(
                                    AppearanceAction::SetUiDensity(UiDensityScale::from_setting(
                                        &value,
                                    )),
                                    window,
                                    cx,
                                )
                            },
                            cx,
                        )
                        .into_any_element()
                    }],
                    cx,
                ))
                .child(settings_section(
                    &t("settings:layout.title"),
                    layout_rows,
                    cx,
                ))
                .child(settings_section(
                    &t("settings:accessibility.title"),
                    accessibility_rows,
                    cx,
                )),
        )
}
