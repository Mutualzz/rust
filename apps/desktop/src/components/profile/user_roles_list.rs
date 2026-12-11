use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, FontWeight, Hsla, SharedString, TransitionProperty, Window, div,
    prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, Popover, PopoverAlign, PopoverPlacement,
    PopoverProps, StyledTypography,
};
use mutualzz_ui_core::{
    SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing, with_alpha,
};

use crate::components::presence::activities_list::ToggleExpanded;
use crate::components::profile::popout::scrim;

pub const MAX_VISIBLE_ROLES: usize = 6;
const TITLE_MARGIN_BOTTOM: f32 = 1.5;
const LIST_GAP: f32 = 1.5;
const PILL_RADIUS: f32 = 6.0;
const DOT_SIZE: f32 = 10.0;
const REMOVE_ICON_SIZE: f32 = 12.0;
const DOT_TRANSITION: std::time::Duration = std::time::Duration::from_millis(150);
const CHIP_MIN_WIDTH: f32 = 24.0;
const CHIP_PADDING_X: f32 = 2.0;
const CHIP_ADD_PADDING_X: f32 = 1.5;
const CHIP_PADDING_Y: f32 = 0.75;
const CHIP_FONT_SIZE: f32 = 12.0;
const CHIP_LINE_HEIGHT: f32 = 1.2;
const CHIP_ALPHA: u8 = 15;
const CHIP_HOVER_ALPHA: u8 = 25;
const PICKER_WIDTH: f32 = 240.0;
const PICKER_ELEVATION: i8 = 8;
const PICKER_LIST_HEIGHT: f32 = 240.0;
const PICKER_ROW_GAP: f32 = 2.0;
const PICKER_ROW_PADDING_X: f32 = 2.0;
const PICKER_ROW_PADDING_Y: f32 = 1.5;
const PICKER_ROW_FONT_SIZE: f32 = 14.0;

pub type RoleUpdate = Rc<dyn Fn(String, bool, &mut Window, &mut App)>;
pub type PickerOpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct RoleEntry {
    pub id: String,
    pub name: String,
    pub color: Option<Hsla>,
    pub removable: bool,
    pub role: Option<mutualzz_protocol::Role>,
}

pub struct UserRolesListProps {
    pub id: SharedString,
    pub roles: Vec<RoleEntry>,
    pub addable: Vec<RoleEntry>,
    pub can_manage: bool,
    pub expanded: bool,
    pub picker_open: bool,
    pub picker_priority: usize,
    pub search: Entity<InputState>,
    pub on_toggle_expanded: ToggleExpanded,
    pub on_picker_open_change: PickerOpenChange,
    pub on_update_role: RoleUpdate,
}

pub fn split_roles(roles: Vec<RoleEntry>, max: usize, expanded: bool) -> (Vec<RoleEntry>, usize) {
    if roles.len() <= max {
        return (roles, 0);
    }
    let hidden_count = roles.len() - max.saturating_sub(1);
    if expanded {
        return (roles, hidden_count);
    }
    let mut visible = roles;
    visible.truncate(max.saturating_sub(1));
    (visible, hidden_count)
}

fn chip(id: SharedString, padding_x: f32, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let muted = theme.typography.colors.muted;
    let primary = theme.typography.colors.primary;
    let neutral = theme.colors.neutral;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(CHIP_MIN_WIDTH))
        .px(theme_spacing(padding_x))
        .py(theme_spacing(CHIP_PADDING_Y))
        .rounded(px(PILL_RADIUS))
        .text_size(px(CHIP_FONT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(CHIP_LINE_HEIGHT))
        .text_color(muted)
        .bg(with_alpha(neutral, CHIP_ALPHA))
        .cursor_pointer()
        .user_select_none()
        .transition_properties(
            &[
                TransitionProperty::Background,
                TransitionProperty::TextColor,
            ],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .hover(move |style| {
            style
                .bg(with_alpha(neutral, CHIP_HOVER_ALPHA))
                .text_color(primary)
        })
}

fn role_pill(list_id: &str, role: RoleEntry, on_update_role: RoleUpdate, cx: &App) -> AnyElement {
    let neutral = cx.theme().colors.neutral;
    let primary_text = cx.theme().typography.colors.primary;
    let color = role.color.unwrap_or(neutral);
    let group = SharedString::from(format!("{list_id}-pill-{}", role.id));
    let dot = div()
        .size(px(DOT_SIZE))
        .rounded_full()
        .bg(color)
        .flex_none();
    let marker = if role.removable {
        let role_id = role.id.clone();
        let key_role_id = role.id.clone();
        let key_update = on_update_role.clone();
        div()
            .id(SharedString::from(format!("{list_id}-remove-{}", role.id)))
            .relative()
            .flex_none()
            .size(px(REMOVE_ICON_SIZE))
            .cursor_pointer()
            .child(
                div()
                    .id(SharedString::from(format!("{list_id}-dot-{}", role.id)))
                    .absolute()
                    .top(px(1.0))
                    .left(px(1.0))
                    .child(dot)
                    .transition_properties(
                        &[TransitionProperty::Opacity],
                        DOT_TRANSITION,
                        gpui::css_ease,
                    )
                    .group_hover(group.clone(), |style| style.opacity(0.0)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{list_id}-x-{}", role.id)))
                    .absolute()
                    .top_0()
                    .left_0()
                    .opacity(0.0)
                    .transition_properties(
                        &[TransitionProperty::Opacity],
                        DOT_TRANSITION,
                        gpui::css_ease,
                    )
                    .group_hover(group.clone(), |style| style.opacity(1.0))
                    .child(
                        Icon::new(IconName::X)
                            .weight(Weight::Bold)
                            .size(px(REMOVE_ICON_SIZE)),
                    ),
            )
            .child(
                mutualzz_ui::KeyTarget::new(SharedString::from(format!(
                    "{list_id}-remove-key-{}",
                    role.id
                )))
                .radius(px(REMOVE_ICON_SIZE / 2.0))
                .on_click(move |_event, window, cx| {
                    key_update(key_role_id.clone(), false, window, cx)
                }),
            )
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                on_update_role(role_id.clone(), false, window, cx);
            })
            .into_any_element()
    } else {
        dot.into_any_element()
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.5))
        .px(theme_spacing(0.75))
        .py(theme_spacing(0.25))
        .rounded(px(PILL_RADIUS))
        .border_1()
        .border_color(color)
        .group(group)
        .child(marker)
        .children(crate::components::role::role_icon::role_icon(
            role.role.as_ref(),
            crate::components::role::role_icon::RoleIconProps {
                respect_setting: false,
                ..crate::components::role::role_icon::RoleIconProps::new(
                    format!("{list_id}-pill-icon-{}", role.id),
                    px(TypographyLevel::BodyXs.style().font_size * 1.2),
                )
            },
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    crate::components::role::role_name::RoleName::new(
                        format!("{list_id}-pill-name-{}", role.id),
                        role.name,
                        role.color.unwrap_or(primary_text),
                    )
                    .level(TypographyLevel::BodyXs),
                ),
        )
        .into_any_element()
}

fn picker_row(
    list_id: &str,
    role: RoleEntry,
    on_pick: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let hover = with_alpha(theme.colors.neutral, CHIP_ALPHA);
    let color = role.color.unwrap_or(theme.colors.neutral);
    let on_pick = Rc::new(on_pick);
    let key_pick = on_pick.clone();
    div()
        .id(SharedString::from(format!("{list_id}-pick-{}", role.id)))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(PICKER_ROW_GAP))
        .w_full()
        .px(theme_spacing(PICKER_ROW_PADDING_X))
        .py(theme_spacing(PICKER_ROW_PADDING_Y))
        .rounded(px(PILL_RADIUS))
        .text_size(px(PICKER_ROW_FONT_SIZE))
        .text_color(theme.typography.colors.primary)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(
            div()
                .flex_none()
                .size(px(DOT_SIZE))
                .rounded_full()
                .bg(color),
        )
        .children(crate::components::role::role_icon::role_icon(
            role.role.as_ref(),
            crate::components::role::role_icon::RoleIconProps {
                respect_setting: false,
                with_tooltip: false,
                ..crate::components::role::role_icon::RoleIconProps::new(
                    format!("{list_id}-pick-icon-{}", role.id),
                    px(PICKER_ROW_FONT_SIZE * 1.2),
                )
            },
            cx,
        ))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(crate::components::role::role_name::RoleName::new(
                    format!("{list_id}-pick-name-{}", role.id),
                    role.name,
                    role.color.unwrap_or(theme.typography.colors.primary),
                )),
        )
        .child(
            mutualzz_ui::KeyTarget::new(SharedString::from(format!(
                "{list_id}-pick-key-{}",
                role.id
            )))
            .radius(px(PILL_RADIUS))
            .on_click(move |_event, window, cx| key_pick(window, cx)),
        )
        .on_click(move |_event, window, cx| on_pick(window, cx))
        .into_any_element()
}

pub fn user_roles_list(props: UserRolesListProps, cx: &App) -> Option<AnyElement> {
    if props.roles.is_empty() && !props.can_manage {
        return None;
    }
    let list_id = props.id.to_string();
    let (visible, hidden_count) = split_roles(props.roles, MAX_VISIBLE_ROLES, props.expanded);
    let muted = cx.theme().typography.colors.muted;

    let pills: Vec<AnyElement> = visible
        .into_iter()
        .map(|role| role_pill(&list_id, role, props.on_update_role.clone(), cx))
        .collect();

    let overflow = (hidden_count > 0).then(|| {
        let toggle = props.on_toggle_expanded.clone();
        let key_toggle = props.on_toggle_expanded.clone();
        chip(
            SharedString::from(format!("{list_id}-overflow")),
            CHIP_PADDING_X,
            cx,
        )
        .relative()
        .map(|chip| {
            if props.expanded {
                chip.child(
                    Icon::new(IconName::CaretLeft)
                        .weight(Weight::Bold)
                        .size(px(CHIP_FONT_SIZE))
                        .text_color(muted),
                )
            } else {
                chip.child(format!("+{hidden_count}"))
            }
        })
        .child(
            mutualzz_ui::KeyTarget::new(SharedString::from(format!("{list_id}-overflow-key")))
                .radius(px(PILL_RADIUS))
                .on_click(move |_event, window, cx| key_toggle(window, cx)),
        )
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            toggle(window, cx);
        })
        .into_any_element()
    });

    let add_button = props.can_manage.then(|| {
        let query = props.search.read(cx).text().to_owned();
        let query = query.trim().to_lowercase();
        let matching: Vec<RoleEntry> = props
            .addable
            .into_iter()
            .filter(|role| {
                query.is_empty()
                    || mutualzz_client::role_name_plain(&role.name)
                        .to_lowercase()
                        .contains(&query)
                    || role.id.to_lowercase().contains(&query)
            })
            .collect();
        let rows: Vec<AnyElement> = if matching.is_empty() {
            vec![
                div()
                    .px(theme_spacing(PICKER_ROW_PADDING_X))
                    .py(theme_spacing(PICKER_ROW_PADDING_Y))
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("chat:contextMenu.noRolesToAssign"))
                    .into_any_element(),
            ]
        } else {
            matching
                .into_iter()
                .map(|role| {
                    let update = props.on_update_role.clone();
                    let close = props.on_picker_open_change.clone();
                    let role_id = role.id.clone();
                    picker_row(
                        &list_id,
                        role,
                        move |window, cx| {
                            update(role_id.clone(), true, window, cx);
                            close(false, window, cx);
                        },
                        cx,
                    )
                })
                .collect()
        };
        let open_change = props.on_picker_open_change.clone();
        Popover::new(
            SharedString::from(format!("{list_id}-picker")),
            PopoverProps {
                placement: Some(PopoverPlacement::Bottom),
                align: PopoverAlign::Start,
                surface_role: SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout),
                elevation: PICKER_ELEVATION,
                padding: theme_spacing(1.0),
                priority: props.picker_priority,
                ..PopoverProps::default()
            },
        )
        .open(props.picker_open)
        .on_open_change(move |open, window, cx| open_change(open, window, cx))
        .keyboard_trigger(px(PILL_RADIUS))
        .trigger(
            chip(
                SharedString::from(format!("{list_id}-add")),
                CHIP_ADD_PADDING_X,
                cx,
            )
            .child(
                Icon::new(IconName::Plus)
                    .weight(Weight::Bold)
                    .size(px(CHIP_FONT_SIZE)),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(PICKER_WIDTH))
                .gap(theme_spacing(0.75))
                .child(
                    Input::new(
                        SharedString::from(format!("{list_id}-search")),
                        &props.search,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{list_id}-picker-list")))
                        .flex()
                        .flex_col()
                        .max_h(px(PICKER_LIST_HEIGHT))
                        .overflow_y_scroll()
                        .children(rows),
                ),
        )
        .into_any_element()
    });

    Some(
        scrim(cx)
            .child(
                div()
                    .mb(theme_spacing(TITLE_MARGIN_BOTTOM))
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(t("chat:contextMenu.roles")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(theme_spacing(LIST_GAP))
                    .children(pills)
                    .children(overflow)
                    .children(add_button),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{RoleEntry, split_roles};

    fn roles(count: usize) -> Vec<RoleEntry> {
        (0..count)
            .map(|index| RoleEntry {
                id: index.to_string(),
                name: format!("Role {index}"),
                color: None,
                removable: false,
                role: None,
            })
            .collect()
    }

    #[test]
    fn keeps_every_role_up_to_the_limit() {
        let (visible, hidden_count) = split_roles(roles(6), 6, false);
        assert_eq!(visible.len(), 6);
        assert_eq!(hidden_count, 0);
    }

    #[test]
    fn overflow_chip_takes_the_last_slot() {
        let (visible, hidden_count) = split_roles(roles(9), 6, false);
        assert_eq!(visible.len(), 5);
        assert_eq!(hidden_count, 4);
    }

    #[test]
    fn expanded_shows_every_role() {
        let (visible, hidden_count) = split_roles(roles(9), 6, true);
        assert_eq!(visible.len(), 9);
        assert_eq!(hidden_count, 4);
    }
}
