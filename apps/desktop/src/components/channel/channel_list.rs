use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Pixels, Point, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{Button, ButtonProps, PaperProps};
use mutualzz_ui_core::{
    Size, SizeValue, SurfaceRole, Variant, WallpaperSurfaceRole, theme_spacing,
};

use crate::components::button;
use crate::components::channel::channel_list_header::{
    ChannelListHeaderProps, channel_list_header,
};
use crate::components::channel::channel_list_item::{
    ChannelListEntry, ChannelListItemHandlers, ChannelRowDrag, channel_list_item,
};
use crate::components::paper::{self, paper};

const CHANNEL_LIST_RADIUS: f32 = 12.0;
const TAB_SPACING: f32 = 4.0;
const LIST_PADDING_BLOCK: f32 = 40.0;

pub type ChannelDragBegin = Rc<dyn Fn(&str, Point<Pixels>, &mut Window, &mut App)>;
pub type ChannelClickGuard = Rc<dyn Fn(&App) -> bool>;

pub struct ChannelListSortable {
    pub offsets: Vec<Pixels>,
    pub dragging: Option<SharedString>,
    pub measures: Vec<AnyElement>,
    pub layers: Vec<AnyElement>,
    pub on_begin: ChannelDragBegin,
    pub suppress_click: ChannelClickGuard,
}

#[derive(IntoElement)]
pub struct ChannelList {
    pub space_id: String,
    pub space_name: SharedString,
    pub menu_open: bool,
    pub can_invite: bool,
    pub can_manage: bool,
    pub active_channel_id: Option<String>,
    pub entries: Vec<ChannelListEntry>,
    pub handlers: ChannelListItemHandlers,
    pub sortable: Option<ChannelListSortable>,
}

fn sidebar_tab(id: &'static str, label: &str, icon: IconName, active: bool) -> Button {
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: if active {
                Variant::Soft
            } else {
                Variant::Plain
            },
            expand: true,
            ..button::default_props()
        },
    )
    .start_decorator(Icon::new(icon).weight(Weight::Fill))
}

impl RenderOnce for ChannelList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover_state = window.use_keyed_state("channel-list-hovered", cx, |_window, _cx| {
            Option::<String>::None
        });
        let hovered_id = hover_state.read(cx).clone();

        let header = channel_list_header(
            ChannelListHeaderProps {
                space_id: self.space_id.clone(),
                space_name: self.space_name,
                menu_open: self.menu_open,
                can_invite: self.can_invite,
                can_manage: self.can_manage,
                active_channel_id: self.active_channel_id,
            },
            window,
            cx,
        )
        .into_any_element();
        let list_space_id = self.space_id.clone();
        let in_channel = self.entries.iter().any(|entry| entry.active);
        let (mut drags, layers) = match self.sortable {
            Some(sortable) => {
                let ChannelListSortable {
                    offsets,
                    dragging,
                    measures,
                    layers,
                    on_begin,
                    suppress_click,
                } = sortable;
                let drags: Vec<Option<ChannelRowDrag>> = self
                    .entries
                    .iter()
                    .zip(measures)
                    .enumerate()
                    .map(|(index, (entry, measure))| {
                        Some(ChannelRowDrag {
                            offset: offsets.get(index).copied().unwrap_or(px(0.0)),
                            dragging: dragging.as_deref() == Some(entry.id.as_str()),
                            measure,
                            on_begin: on_begin.clone(),
                            suppress_click: suppress_click.clone(),
                        })
                    })
                    .collect();
                (drags, layers)
            }
            None => (Vec::new(), Vec::new()),
        };
        drags.reverse();
        let items: Vec<_> = self
            .entries
            .into_iter()
            .map(|entry| {
                let hovered = hovered_id.as_deref() == Some(entry.id.as_str());
                channel_list_item(
                    entry,
                    hovered,
                    hover_state.clone(),
                    &self.handlers,
                    &self.space_id,
                    drags.pop().flatten(),
                    cx,
                )
            })
            .collect();

        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .w_full()
        .h_full()
        .rounded_tl(px(CHANNEL_LIST_RADIUS))
        .border_b_0()
        .when(in_channel, |list| list.border_r_0())
        .relative()
        .children(layers)
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .px(theme_spacing(1.5))
                .pt(theme_spacing(1.25))
                .pb(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_stretch()
                        .gap(px(TAB_SPACING))
                        .child(sidebar_tab(
                            "tab-channels",
                            &t("space:sidebar.channels"),
                            IconName::Hash,
                            true,
                        )),
                ),
        )
        .child(
            div()
                .id("channel-list-scroll")
                .on_mouse_down(gpui::MouseButton::Right, {
                    let menu_space = list_space_id.clone();
                    move |event, window, cx| {
                        crate::routes::authenticated::open_channel_list_menu(
                            menu_space.clone(),
                            event.position,
                            window,
                            cx,
                        );
                    }
                })
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .pt(px(LIST_PADDING_BLOCK))
                .pb(px(LIST_PADDING_BLOCK))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .children(items),
        )
    }
}
