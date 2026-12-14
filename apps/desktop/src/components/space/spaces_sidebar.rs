use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, SharedString, Window, div, prelude::*, px, white};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, TooltipProps};
use mutualzz_ui_core::{SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha};

use crate::components::channel::channel_list::ChannelListSortable;
use crate::components::icon_button;
use crate::components::navigation::sidebar_rail::{
    RailClickHandler, SIDEBAR_RAIL_ITEM_SIZE, sidebar_rail_divider, sidebar_rail_logo,
    sidebar_rail_paper, sidebar_rail_slot, sidebar_rail_tooltip,
};
use crate::components::sidebar_pill::{PillType, sidebar_pill};
use crate::components::space::space_icon::space_icon;

const BADGE_OFFSET: f32 = -2.0;
const BADGE_SIZE: f32 = 16.0;
const BADGE_PADDING_INLINE: f32 = 4.0;
const BADGE_BORDER: f32 = 2.0;
const BADGE_FONT_SIZE: f32 = 10.0;
const BADGE_LIMIT: u32 = 99;
const CREATE_BUTTON_SIZE: f32 = 36.0;
const SPACE_TOOLTIP_RADIUS: f32 = 5.0;
const SPACE_TOOLTIP_ELEVATION: i8 = 3;
const SPACE_TOOLTIP_BORDER_ALPHA: u8 = 30;
const DRAGGING_OPACITY: f32 = 0.5;
const SPACE_RING_RADIUS: f32 = 10.0;

pub struct SpaceRailItem {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub selected: bool,
    pub unread: bool,
}

pub type SpaceKeyHandler = Rc<dyn Fn(&str, &str, &mut App) -> bool>;
pub type SpaceClickHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SpacesSidebar {
    pub on_dms: bool,
    pub show_unread_dms_pill: bool,
    pub dm_mention_count: u32,
    pub spaces: Vec<SpaceRailItem>,
    pub on_select_dms: RailClickHandler,
    pub on_select_space: SpaceClickHandler,
    pub explore_active: bool,
    pub on_select_explore: RailClickHandler,
    pub sortable: Option<ChannelListSortable>,
    pub on_sort_key: Option<SpaceKeyHandler>,
}

fn mention_badge(count: u32, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .absolute()
        .top(px(BADGE_OFFSET))
        .right(px(BADGE_OFFSET))
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(BADGE_SIZE))
        .h(px(BADGE_SIZE))
        .px(px(BADGE_PADDING_INLINE))
        .rounded_full()
        .bg(theme.colors.danger)
        .border(px(BADGE_BORDER))
        .border_color(theme.colors.background.solid())
        .child(
            div()
                .typography(TypographyLevel::LabelXs)
                .text_size(px(BADGE_FONT_SIZE))
                .text_color(white())
                .child(if count > BADGE_LIMIT {
                    "99+".to_owned()
                } else {
                    count.to_string()
                }),
        )
}

impl RenderOnce for SpacesSidebar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on_dms = self.on_dms;
        let on_select_dms = self.on_select_dms.clone();
        let explore_active = self.explore_active;
        let on_select_explore = self.on_select_explore.clone();
        let explore_group = SharedString::from("explore-spaces-slot");
        let dm_badge = (self.dm_mention_count > 0)
            .then(|| mention_badge(self.dm_mention_count, cx).into_any_element());
        let neutral_border = with_alpha(cx.theme().colors.neutral, SPACE_TOOLTIP_BORDER_ALPHA);

        let (offsets, dragging, measures, layers, drag_handlers) = match self.sortable {
            Some(sortable) => (
                sortable.offsets,
                sortable.dragging,
                sortable.measures,
                sortable.layers,
                Some((sortable.on_begin, sortable.suppress_click)),
            ),
            None => (Vec::new(), None, Vec::new(), Vec::new(), None),
        };
        let mut measures = measures.into_iter();
        let on_sort_key = self.on_sort_key;

        let spaces = self.spaces.into_iter().enumerate().map(|(index, space)| {
            let offset = offsets.get(index).copied().unwrap_or_default();
            let is_dragging = dragging.as_deref() == Some(space.id.as_str());
            let measure = measures.next();
            let drag_handlers = drag_handlers.clone();
            let on_sort_key = on_sort_key.clone();
            let key_select_space = self.on_select_space.clone();
            let key_space_id = space.id.clone();
            let sort_space_id = space.id.clone();
            let suppress_click = drag_handlers
                .as_ref()
                .map(|(_on_begin, suppress_click)| suppress_click.clone());
            let wrapper_id = SharedString::from(format!("space-{}-sortable", space.id));
            let group = SharedString::from(format!("space-slot-{}", space.id));
            let base_pill = if space.selected {
                PillType::Active
            } else if space.unread {
                PillType::Unread
            } else {
                PillType::None
            };
            let hover_group = (!space.selected).then(|| group.clone());
            let on_select_space = self.on_select_space.clone();
            let space_id = space.id.clone();
            let selected = space.selected;

            let slot = mutualzz_ui::Tooltip::new(
                SharedString::from(format!("space-{}-tooltip", space.id)),
                TooltipProps {
                    placement: mutualzz_ui::TooltipPlacement::Right,
                    paper_variant: mutualzz_ui::PaperVariant::Elevation,
                    elevation: SPACE_TOOLTIP_ELEVATION,
                    border_radius: px(SPACE_TOOLTIP_RADIUS),
                    border_color: Some(neutral_border),
                    disable_shadow: true,
                    typography_level: TypographyLevel::BodySm,
                    ..crate::components::tooltip::props(space.name.clone())
                },
            )
            .child(
                sidebar_rail_slot(group)
                    .child(sidebar_pill(
                        SharedString::from(format!("space-{}-pill", space.id)),
                        base_pill,
                        SIDEBAR_RAIL_ITEM_SIZE,
                        hover_group,
                        cx,
                    ))
                    .child(
                        div()
                            .id(SharedString::from(format!("space-{}-button", space.id)))
                            .relative()
                            .child(space_icon(
                                SharedString::from(format!("space-{}-icon", space.id)),
                                &space.name,
                                space.icon_url,
                                space.selected,
                                SIDEBAR_RAIL_ITEM_SIZE,
                                cx,
                            ))
                            .on_mouse_down(gpui::MouseButton::Right, {
                                let menu_space_id = space_id.clone();
                                move |event, window, cx| {
                                    cx.stop_propagation();
                                    crate::routes::authenticated::open_space_menu(
                                        menu_space_id.clone(),
                                        true,
                                        crate::routes::authenticated::SpaceMenuAnchor::Mouse(
                                            event.position,
                                        ),
                                        window,
                                        cx,
                                    );
                                }
                            })
                            .on_click(move |_event, window, cx| {
                                if selected
                                    || suppress_click.as_ref().is_some_and(|guard| guard(cx))
                                {
                                    return;
                                }
                                on_select_space(&space_id, window, cx);
                            })
                            .when(is_dragging, |button| button.cursor_grabbing())
                            .child(
                                mutualzz_ui::KeyTarget::new("space-open-key")
                                    .radius(px(SPACE_RING_RADIUS))
                                    .on_click(move |_event, window, cx| {
                                        if !selected {
                                            key_select_space(&key_space_id, window, cx);
                                        }
                                    }),
                            ),
                    ),
            );
            div()
                .id(wrapper_id)
                .flex_none()
                .relative()
                .left(offset.x)
                .top(offset.y)
                .when(is_dragging, |wrapper| wrapper.opacity(DRAGGING_OPACITY))
                .when_some(drag_handlers, |wrapper, (on_begin, _suppress_click)| {
                    let drag_space_id = space.id.clone();
                    wrapper.on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
                        on_begin(&drag_space_id, event.position, window, cx)
                    })
                })
                .children(on_sort_key.map(|on_sort_key| {
                    mutualzz_ui::KeyTarget::new("space-sort-key")
                        .radius(px(SPACE_RING_RADIUS))
                        .on_key(move |event, _window, cx| {
                            if on_sort_key(&sort_space_id, event.keystroke.key.as_str(), cx) {
                                cx.stop_propagation();
                            }
                        })
                }))
                .child(slot)
                .children(measure)
        });

        sidebar_rail_paper(cx)
            .child(sidebar_rail_logo(
                &t("space:sidebar.directMessages"),
                on_dms,
                self.show_unread_dms_pill,
                dm_badge,
                Rc::new(move |window, cx| {
                    if on_dms {
                        return;
                    }
                    on_select_dms(window, cx);
                }),
                cx,
            ))
            .child(sidebar_rail_divider(cx))
            .children(layers)
            .child(
                div()
                    .id("spaces-sidebar-scroll")
                    .flex()
                    .flex_col()
                    .items_center()
                    .w_full()
                    .min_h_0()
                    .gap(theme_spacing(2.0))
                    .overflow_y_scroll()
                    .children(spaces),
            )
            .child(
                sidebar_rail_tooltip("create-space", t("space:sidebar.createSpace")).child(
                    sidebar_rail_slot("create-space-slot").child(
                        IconButton::new(
                            "create-space",
                            Icon::new(IconName::PlusCircle).weight(Weight::Fill),
                            IconButtonProps {
                                size: SizeValue::Pixels(CREATE_BUTTON_SIZE),
                                variant: Variant::Soft,
                                ..icon_button::default_props(cx)
                            },
                        )
                        .on_click(|_event, window, cx| {
                            crate::routes::authenticated::open_space_create(window, cx)
                        }),
                    ),
                ),
            )
            .child(
                sidebar_rail_tooltip("explore-spaces", t("space:sidebar.explore")).child(
                    sidebar_rail_slot(explore_group.clone())
                        .child(sidebar_pill(
                            "explore-spaces-pill",
                            if explore_active {
                                PillType::Active
                            } else {
                                PillType::None
                            },
                            SIDEBAR_RAIL_ITEM_SIZE,
                            (!explore_active).then_some(explore_group),
                            cx,
                        ))
                        .child(
                            IconButton::new(
                                "explore-spaces",
                                Icon::new(IconName::Compass).weight(Weight::Fill),
                                IconButtonProps {
                                    size: SizeValue::Pixels(CREATE_BUTTON_SIZE),
                                    variant: if explore_active {
                                        Variant::Solid
                                    } else {
                                        Variant::Soft
                                    },
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .aria_label(t("space:sidebar.explore"))
                            .on_click(move |_event, window, cx| {
                                if explore_active {
                                    return;
                                }
                                on_select_explore(window, cx);
                            }),
                        ),
                ),
            )
    }
}
