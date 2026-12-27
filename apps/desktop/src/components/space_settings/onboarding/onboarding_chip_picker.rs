use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, FontWeight, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, Input, InputProps, InputState, InputStateEvent, Popover, PopoverAlign,
    PopoverPlacement, PopoverProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing, with_alpha,
};

const CHIP_RADIUS: f32 = 6.0;
const CHIP_TEXT_SIZE: f32 = 13.0;
const CHIP_ICON_SIZE: f32 = 12.0;
const CHIP_BACKGROUND_ALPHA: u8 = 15;
const CHIP_DASHED_ALPHA: u8 = 40;
const CHIP_REMOVE_OPACITY: f32 = 0.6;
const PICKER_WIDTH: f32 = 260.0;
const PICKER_LIST_MAX_HEIGHT: f32 = 260.0;
const PICKER_ELEVATION: i8 = 8;
const HEADER_TEXT_SIZE: f32 = 12.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const DISABLED_OPACITY: f32 = 0.45;

pub type ChipElementBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
pub type ChipSelectionHandler = Rc<dyn Fn(Vec<String>, &mut Window, &mut App)>;
pub type ChipOpenHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub struct ChipPickerItem {
    pub id: String,
    pub label: ChipElementBuilder,
    pub search_text: String,
    pub icon: Option<ChipElementBuilder>,
    pub hint: Option<String>,
    pub header: bool,
    pub group_key: Option<String>,
    pub group_label: Option<ChipElementBuilder>,
    pub disabled_reason: Option<String>,
}

pub struct ChipPickerState {
    pub open: bool,
    pub search: Entity<InputState>,
    focus_requested: bool,
    _subscription: Subscription,
}

impl ChipPickerState {
    pub fn new<Owner: 'static>(placeholder: String, cx: &mut Context<Owner>) -> Self {
        let search = cx.new(|cx| InputState::new(cx).with_placeholder(placeholder));
        let subscription = cx.subscribe(&search, |_owner, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        Self {
            open: false,
            search,
            focus_requested: false,
            _subscription: subscription,
        }
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut App) {
        self.open = open;
        self.focus_requested = open;
        if !open {
            self.search
                .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        }
    }
}

pub struct ChipPickerProps {
    pub id: SharedString,
    pub items: Vec<ChipPickerItem>,
    pub selected: Vec<String>,
    pub max: usize,
    pub add_label: String,
    pub empty_label: String,
    pub on_open_change: ChipOpenHandler,
    pub on_change: ChipSelectionHandler,
}

fn ellipsis_label(label: AnyElement) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(label)
        .into_any_element()
}

pub fn onboarding_chip_picker(
    props: ChipPickerProps,
    state: &mut ChipPickerState,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ChipPickerProps {
        id,
        items,
        selected,
        max,
        add_label,
        empty_label,
        on_open_change,
        on_change,
    } = props;
    if state.focus_requested {
        state.focus_requested = false;
        let focus = state.search.read(cx).focus_handle(cx);
        window.on_next_frame(move |window, cx| window.focus(&focus, cx));
    }
    let theme = cx.theme();
    let neutral = theme.colors.neutral;
    let text_colors = theme.typography.colors;
    let chip_background = with_alpha(neutral, CHIP_BACKGROUND_ALPHA);
    let chip = || {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .py(theme_spacing(0.75))
            .px(theme_spacing(1.5))
            .rounded(px(CHIP_RADIUS))
            .text_size(px(CHIP_TEXT_SIZE))
    };
    let mut chips: Vec<AnyElement> = Vec::new();
    for selected_id in &selected {
        let Some(item) = items.iter().find(|item| &item.id == selected_id) else {
            continue;
        };
        let icon = item.icon.as_ref().map(|icon| icon(window, cx));
        let label = (item.label)(window, cx);
        let remaining: Vec<String> = selected
            .iter()
            .filter(|current| *current != selected_id)
            .cloned()
            .collect();
        let remove = on_change.clone();
        chips.push(
            chip()
                .bg(chip_background)
                .children(icon)
                .child(div().child(label))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-remove-{selected_id}")))
                        .flex()
                        .cursor_pointer()
                        .opacity(CHIP_REMOVE_OPACITY)
                        .hover(|style| style.opacity(1.0))
                        .on_click(move |_event, window, cx| remove(remaining.clone(), window, cx))
                        .child(
                            Icon::new(IconName::X)
                                .weight(Weight::Bold)
                                .size(px(CHIP_ICON_SIZE)),
                        ),
                )
                .into_any_element(),
        );
    }
    let picker = (selected.len() < max).then(|| {
        let query = state.search.read(cx).text().trim().to_lowercase();
        let available: Vec<&ChipPickerItem> = items
            .iter()
            .filter(|item| {
                !selected.contains(&item.id)
                    && (query.is_empty() || item.search_text.to_lowercase().contains(&query))
            })
            .collect();
        let rows: Vec<AnyElement> = if available.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_colors.muted)
                    .px(theme_spacing(2.0))
                    .py(theme_spacing(1.5))
                    .child(empty_label.clone())
                    .into_any_element(),
            ]
        } else {
            available
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let show_group = !item.header
                        && item.group_key.is_some()
                        && item.group_key
                            != index
                                .checked_sub(1)
                                .and_then(|previous| available[previous].group_key.clone());
                    let disabled = item.disabled_reason.is_some();
                    let mut next = selected.clone();
                    next.push(item.id.clone());
                    let pick_change = on_change.clone();
                    let pick_open = on_open_change.clone();
                    let icon = item.icon.as_ref().map(|icon| icon(window, cx));
                    let label = ellipsis_label((item.label)(window, cx));
                    let base = div()
                        .id(SharedString::from(format!("{id}-option-{}", item.id)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .w_full()
                        .rounded(px(CHIP_RADIUS))
                        .px(theme_spacing(2.0))
                        .when(disabled, |row| {
                            row.opacity(DISABLED_OPACITY)
                                .cursor(gpui::CursorStyle::OperationNotAllowed)
                        })
                        .when(!disabled, |row| {
                            row.cursor_pointer().on_click(move |_event, window, cx| {
                                pick_change(next.clone(), window, cx);
                                pick_open(false, window, cx);
                            })
                        });
                    let row = if item.header {
                        base.gap(theme_spacing(1.0))
                            .mt(theme_spacing(1.0))
                            .py(theme_spacing(0.75))
                            .text_size(px(HEADER_TEXT_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(text_colors.muted)
                            .when(!disabled, |row| {
                                row.hover(move |style| {
                                    style.bg(chip_background).text_color(text_colors.primary)
                                })
                            })
                            .children(icon)
                            .child(label)
                            .child(
                                Icon::new(IconName::Plus)
                                    .weight(Weight::Bold)
                                    .size(px(CHIP_ICON_SIZE)),
                            )
                            .into_any_element()
                    } else {
                        base.gap(theme_spacing(1.5))
                            .py(theme_spacing(1.25))
                            .text_size(px(ROW_TEXT_SIZE))
                            .text_color(text_colors.primary)
                            .when(!disabled, |row| {
                                row.hover(move |style| style.bg(chip_background))
                            })
                            .children(icon)
                            .child(label)
                            .into_any_element()
                    };
                    let tip = item.disabled_reason.clone().or_else(|| item.hint.clone());
                    let row = match tip {
                        Some(tip) => Tooltip::new(
                            SharedString::from(format!("{id}-option-tip-{}", item.id)),
                            TooltipProps {
                                placement: TooltipPlacement::Right,
                                ..crate::components::tooltip::props(tip)
                            },
                        )
                        .child(row)
                        .into_any_element(),
                        None => row,
                    };
                    let group_label = show_group
                        .then(|| item.group_label.as_ref().map(|label| label(window, cx)))
                        .flatten();
                    div()
                        .flex()
                        .flex_col()
                        .children(group_label.map(|label| {
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .font_weight(FontWeight::BOLD)
                                .text_color(text_colors.muted)
                                .px(theme_spacing(2.0))
                                .pt(theme_spacing(1.5))
                                .pb(theme_spacing(0.5))
                                .child(label)
                        }))
                        .child(row)
                        .into_any_element()
                })
                .collect()
        };
        let trigger = chip()
            .id(SharedString::from(format!("{id}-add")))
            .cursor_pointer()
            .border_1()
            .border_dashed()
            .border_color(with_alpha(neutral, CHIP_DASHED_ALPHA))
            .text_color(text_colors.secondary)
            .child(
                Icon::new(IconName::Plus)
                    .weight(Weight::Bold)
                    .size(px(CHIP_ICON_SIZE)),
            )
            .child(add_label.clone());
        let open_change = on_open_change.clone();
        Popover::new(
            SharedString::from(format!("{id}-popover")),
            PopoverProps {
                placement: Some(PopoverPlacement::Bottom),
                align: PopoverAlign::Start,
                surface_role: SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout),
                elevation: PICKER_ELEVATION,
                padding: theme_spacing(1.0),
                ..PopoverProps::default()
            },
        )
        .trigger(trigger)
        .open(state.open)
        .on_open_change(move |open, window, cx| open_change(open, window, cx))
        .child(
            div()
                .w(px(PICKER_WIDTH))
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(
                    Input::new(
                        SharedString::from(format!("{id}-search")),
                        &state.search,
                        InputProps::default(),
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-list")))
                        .flex()
                        .flex_col()
                        .max_h(px(PICKER_LIST_MAX_HEIGHT))
                        .overflow_y_scroll()
                        .children(rows),
                ),
        )
        .into_any_element()
    });
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(theme_spacing(1.0))
        .children(chips)
        .children(picker)
        .into_any_element()
}
