use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui::{
    ActiveTheme, List, ListItem, ListItemButton, ListMarker, ListProps, PaperProps, PaperVariant,
    StyledTypography, paper,
};
use mutualzz_ui_core::{
    Color, Orientation, Size, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use super::{StyleState, StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, DemoAlign, KnobValue, PLAYGROUND_COLORS, PreviewThemeMode, StyleChange, docs_page,
    knob_select, knob_slider, knob_switch, style_knobs,
};

const STACK_MIN_HEIGHT: f32 = 200.0;
const OUTLINE_OFFSET: f32 = 4.0;
const ITEM_RADIUS: f32 = 8.0;
const ITEM_MIN_WIDTH: f32 = 56.0;
const ITEM_BASE_HEIGHT: f32 = 40.0;
const ITEM_HEIGHT_STEP: f32 = 8.0;
const ITEM_COUNT: usize = 5;
const SPACING_MAX: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StackDirection {
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

impl KnobValue for StackDirection {
    fn knob_name(self) -> &'static str {
        match self {
            Self::Row => "row",
            Self::Column => "column",
            Self::RowReverse => "row-reverse",
            Self::ColumnReverse => "column-reverse",
        }
    }
}

const STACK_DIRECTIONS: [StackDirection; 4] = [
    StackDirection::Row,
    StackDirection::Column,
    StackDirection::RowReverse,
    StackDirection::ColumnReverse,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StackAlign {
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
}

impl KnobValue for StackAlign {
    fn knob_name(self) -> &'static str {
        match self {
            Self::FlexStart => "flex-start",
            Self::Center => "center",
            Self::FlexEnd => "flex-end",
            Self::Stretch => "stretch",
        }
    }
}

const STACK_ALIGNS: [StackAlign; 4] = [
    StackAlign::FlexStart,
    StackAlign::Center,
    StackAlign::FlexEnd,
    StackAlign::Stretch,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StackJustify {
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
}

impl KnobValue for StackJustify {
    fn knob_name(self) -> &'static str {
        match self {
            Self::FlexStart => "flex-start",
            Self::Center => "center",
            Self::FlexEnd => "flex-end",
            Self::SpaceBetween => "space-between",
            Self::SpaceAround => "space-around",
        }
    }
}

const STACK_JUSTIFIES: [StackJustify; 5] = [
    StackJustify::FlexStart,
    StackJustify::Center,
    StackJustify::FlexEnd,
    StackJustify::SpaceBetween,
    StackJustify::SpaceAround,
];

#[derive(Debug, Clone, Copy)]
struct StackKnobs {
    direction: StackDirection,
    spacing: f32,
    align: StackAlign,
    justify: StackJustify,
    wrap: bool,
}

pub(super) fn stack_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-stack-knobs", cx, |_window, _cx| StackKnobs {
        direction: StackDirection::Row,
        spacing: 2.0,
        align: StackAlign::Center,
        justify: StackJustify::FlexStart,
        wrap: false,
    });
    let knobs = *state.read(cx);
    let direction_state = state.clone();
    let spacing_state = state.clone();
    let align_state = state.clone();
    let justify_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-stack-direction",
            "direction",
            knobs.direction,
            &STACK_DIRECTIONS,
            move |direction, _window, cx| {
                set_knobs(&direction_state, cx, |knobs| knobs.direction = direction)
            },
            cx,
        ),
        knob_slider(
            "playground-stack-spacing",
            "spacing",
            knobs.spacing,
            0.0,
            SPACING_MAX,
            move |spacing, _window, cx| {
                set_knobs(&spacing_state, cx, |knobs| knobs.spacing = spacing)
            },
            cx,
        ),
        knob_select(
            "playground-stack-align",
            "alignItems",
            knobs.align,
            &STACK_ALIGNS,
            move |align, _window, cx| set_knobs(&align_state, cx, |knobs| knobs.align = align),
            cx,
        ),
        knob_select(
            "playground-stack-justify",
            "justifyContent",
            knobs.justify,
            &STACK_JUSTIFIES,
            move |justify, _window, cx| {
                set_knobs(&justify_state, cx, |knobs| knobs.justify = justify)
            },
            cx,
        ),
        knob_switch(
            "playground-stack-wrap",
            "flexWrap",
            knobs.wrap,
            flag_handler(&state, |knobs| &mut knobs.wrap),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground")
            .align(DemoAlign::Start)
            .knobs(knob_elements)
            .render(
                preview,
                move |_window, cx| {
                    let outline_color = cx.theme().typography.colors.primary;
                    let items: Vec<AnyElement> = PLAYGROUND_COLORS
                        .iter()
                        .take(ITEM_COUNT)
                        .enumerate()
                        .map(|(index, color)| {
                            paper(
                                PaperProps {
                                    variant: PaperVariant::Soft,
                                    color: (*color).into(),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .rounded(px(ITEM_RADIUS))
                            .items_center()
                            .justify_center()
                            .min_w(px(ITEM_MIN_WIDTH))
                            .min_h(px(ITEM_BASE_HEIGHT + index as f32 * ITEM_HEIGHT_STEP))
                            .px(theme_spacing(2.0))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .child(format!("{}", index + 1)),
                            )
                            .into_any_element()
                        })
                        .collect();
                    vec![
                        div()
                            .relative()
                            .flex()
                            .w_full()
                            .min_h(px(STACK_MIN_HEIGHT))
                            .map(|stack| match knobs.direction {
                                StackDirection::Row => stack.flex_row(),
                                StackDirection::Column => stack.flex_col(),
                                StackDirection::RowReverse => stack.flex_row_reverse(),
                                StackDirection::ColumnReverse => stack.flex_col_reverse(),
                            })
                            .gap(theme_spacing(knobs.spacing))
                            .map(|stack| match knobs.align {
                                StackAlign::FlexStart => stack.items_start(),
                                StackAlign::Center => stack.items_center(),
                                StackAlign::FlexEnd => stack.items_end(),
                                StackAlign::Stretch => stack.items_stretch(),
                            })
                            .map(|stack| match knobs.justify {
                                StackJustify::FlexStart => stack.justify_start(),
                                StackJustify::Center => stack.justify_center(),
                                StackJustify::FlexEnd => stack.justify_end(),
                                StackJustify::SpaceBetween => stack.justify_between(),
                                StackJustify::SpaceAround => stack.justify_around(),
                            })
                            .when(knobs.wrap, |stack| stack.flex_wrap())
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-OUTLINE_OFFSET))
                                    .left(px(-OUTLINE_OFFSET))
                                    .right(px(-OUTLINE_OFFSET))
                                    .bottom(px(-OUTLINE_OFFSET))
                                    .border_1()
                                    .border_dashed()
                                    .border_color(outline_color),
                            )
                            .children(items)
                            .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Stack",
        "Flex container for laying out children in a row or column. spacing is in theme units and becomes gap.",
        demos,
        cx,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkerChoice {
    None,
    Disc,
    Circle,
    Square,
    Decimal,
}

impl MarkerChoice {
    fn marker(self) -> Option<ListMarker> {
        match self {
            Self::None => None,
            Self::Disc => Some(ListMarker::Disc),
            Self::Circle => Some(ListMarker::Circle),
            Self::Square => Some(ListMarker::Square),
            Self::Decimal => Some(ListMarker::Decimal),
        }
    }
}

impl KnobValue for MarkerChoice {
    fn knob_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Disc => "disc",
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Decimal => "decimal",
        }
    }
}

const LIST_MARKERS: [MarkerChoice; 5] = [
    MarkerChoice::None,
    MarkerChoice::Disc,
    MarkerChoice::Circle,
    MarkerChoice::Square,
    MarkerChoice::Decimal,
];

const LIST_ORIENTATIONS: [Orientation; 2] = [Orientation::Vertical, Orientation::Horizontal];
const NAVIGATION_WIDTH: f32 = 240.0;
const LIST_ICON_SIZE: f32 = 14.0;
const NAVIGATION_ITEMS: [(&str, &str, IconName); 4] = [
    ("home", "Home", IconName::House),
    ("profile", "Profile", IconName::User),
    ("notifications", "Notifications", IconName::Bell),
    ("settings", "Settings", IconName::Gear),
];

#[derive(Debug, Clone, Copy)]
struct ListKnobs {
    style: StyleState,
    orientation: Orientation,
    marker: MarkerChoice,
    active: &'static str,
}

impl StyledKnobs for ListKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        self.style.apply(change);
    }
}

pub(super) fn list_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-list-knobs", cx, |_window, _cx| ListKnobs {
        style: StyleState {
            variant: Variant::Plain,
            color: Color::Neutral,
            size: Size::Md,
        },
        orientation: Orientation::Vertical,
        marker: MarkerChoice::None,
        active: "home",
    });
    let knobs = *state.read(cx);
    let mut knob_elements = style_knobs(
        "playground-list",
        knobs.style.values(),
        style_handler(&state),
        cx,
    );
    let orientation_state = state.clone();
    let marker_state = state.clone();
    knob_elements.push(knob_select(
        "playground-list-orientation",
        "orientation",
        knobs.orientation,
        &LIST_ORIENTATIONS,
        move |orientation, _window, cx| {
            set_knobs(&orientation_state, cx, |knobs| {
                knobs.orientation = orientation
            })
        },
        cx,
    ));
    knob_elements.push(knob_select(
        "playground-list-marker",
        "marker",
        knobs.marker,
        &LIST_MARKERS,
        move |marker, _window, cx| set_knobs(&marker_state, cx, |knobs| knobs.marker = marker),
        cx,
    ));

    let navigation_state = state.clone();
    let demos = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    List::new(ListProps {
                        variant: knobs.style.variant,
                        color: knobs.style.color.into(),
                        size: SizeValue::Size(knobs.style.size),
                        orientation: knobs.orientation,
                        marker: knobs.marker.marker(),
                    })
                    .item(ListItem::new("First item"))
                    .item(ListItem::new("Second item, a bit longer than the first"))
                    .item(
                        ListItem::new("Items can have decorators").end_decorator(
                            Icon::new(IconName::CaretRight).size(px(LIST_ICON_SIZE)),
                        ),
                    )
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Demo::new("Navigation")
            .description(
                "ListItemButton rows; the selected one uses the soft variant. Each should be one tab stop and never submit a form.",
            )
            .render(
                preview,
                move |_window, _cx| {
                    let list = NAVIGATION_ITEMS.iter().fold(
                        List::new(ListProps::default()),
                        |list, (id, label, icon)| {
                            let id: &'static str = id;
                            let active = id == knobs.active;
                            let state = navigation_state.clone();
                            list.button(
                                ListItemButton::new(
                                    SharedString::from(format!("playground-list-nav-{id}")),
                                    *label,
                                )
                                .variant(if active { Variant::Soft } else { Variant::Plain })
                                .color(if active {
                                    Color::Primary.into()
                                } else {
                                    Color::Neutral.into()
                                })
                                .start_decorator(Icon::new(*icon).size(px(LIST_ICON_SIZE)))
                                .on_click(move |_event, _window, cx| {
                                    set_knobs(&state, cx, |knobs| knobs.active = id)
                                }),
                            )
                        },
                    );
                    vec![
                        div()
                            .flex()
                            .w(px(NAVIGATION_WIDTH))
                            .child(list)
                            .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "List",
        "List, ListItem and ListItemButton. Use ListItemButton for rows you can click, like navigation.",
        demos,
        cx,
    )
}
