use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Pixels, Point, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    ColorValue, SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing,
};

use crate::components::channel::channel_list_header::{
    ChannelListHeaderProps, channel_list_header,
};
use crate::components::channel::channel_list_item::{
    ChannelListEntry, ChannelListItemHandlers, ChannelRowDrag, ChannelRowDropTarget,
    ChannelRowExtras, ChannelVoiceSection, channel_list_item, channel_name_markdown,
};
use crate::components::dm_channel::bridge_channel_list::BridgeChannelList;
use crate::components::paper::{self, paper};
use crate::components::space::space_banner::{space_banner, url_resource};
use crate::components::unread_indicator::unread_indicator;
use crate::components::voice::member_drag::ChannelListVoiceDrag;
use crate::components::voice::member_row::{
    VoiceMemberRowContext, voice_channel_member_row, voice_member_overlay,
};
use crate::stores::space_store::SpaceSidebarTab;

const CHANNEL_LIST_RADIUS: f32 = 12.0;
const LIST_PADDING_BLOCK: f32 = 40.0;
const NAV_ROW_GAP: f32 = 6.0;
const NAV_ROW_RADIUS: f32 = 6.0;
const NAV_ROW_MIN_HEIGHT: f32 = 24.0;
const NAV_ROW_ICON_SIZE: f32 = 14.0;
const NAV_ROW_WEIGHT: f32 = 600.0;
const NAV_ROW_EMPHASIZED_WEIGHT: f32 = 700.0;

pub type ChannelDragBegin = Rc<dyn Fn(&str, Point<Pixels>, &mut Window, &mut App)>;
pub type ChannelClickGuard = Rc<dyn Fn(&App) -> bool>;
pub type SidebarTabHandler = Rc<dyn Fn(SpaceSidebarTab, &mut Window, &mut App)>;

pub struct ChannelListBridges {
    pub sidebar_tab: SpaceSidebarTab,
    pub unread: bool,
    pub on_select_tab: SidebarTabHandler,
    pub list: BridgeChannelList,
}

pub struct ChannelListVoice {
    pub rest: mutualzz_client::RestClient,
    pub on_open_profile: Option<crate::routes::authenticated::ProfilePopoutOpener>,
    pub drag: Option<ChannelListVoiceDrag>,
}

pub(crate) struct VoiceClock {
    _tick: gpui::Task<()>,
}

const VOICE_CLOCK_TICK: std::time::Duration = std::time::Duration::from_secs(1);

impl VoiceClock {
    pub(crate) fn new(cx: &mut gpui::Context<Self>) -> Self {
        let tick = cx.spawn(async move |clock, cx| {
            loop {
                cx.background_executor().timer(VOICE_CLOCK_TICK).await;
                if clock.update(cx, |_clock, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self { _tick: tick }
    }
}

pub(crate) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

pub struct ChannelListSortable {
    pub offsets: Vec<Point<Pixels>>,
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
    pub banner_url: Option<String>,
    pub banner_color: Option<gpui::Hsla>,
    pub space_flags: u64,
    pub menu_open: bool,
    pub can_invite: bool,
    pub can_manage: bool,
    pub active_channel_id: Option<String>,
    pub entries: Vec<ChannelListEntry>,
    pub handlers: ChannelListItemHandlers,
    pub sortable: Option<ChannelListSortable>,
    pub bridges: Option<ChannelListBridges>,
    pub voice: Option<ChannelListVoice>,
}

type NavRowSelect = Rc<dyn Fn(&mut Window, &mut App)>;

struct SidebarNavRow {
    id: &'static str,
    label: SharedString,
    icon: IconName,
    active: bool,
    unread: bool,
    on_select: Option<NavRowSelect>,
}

fn sidebar_nav_row(row: SidebarNavRow, window: &mut Window, cx: &mut App) -> AnyElement {
    let focus_handle = window
        .use_keyed_state(
            SharedString::from(format!("{}-focus", row.id)),
            cx,
            |_window, cx| cx.focus_handle().tab_stop(true),
        )
        .read(cx)
        .clone();
    let text_colors = cx.theme().typography.colors;
    let weight = if row.unread || row.active {
        NAV_ROW_EMPHASIZED_WEIGHT
    } else {
        NAV_ROW_WEIGHT
    };
    let inner = mutualzz_ui::paper(
        PaperProps {
            variant: if row.active {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            color: if row.active {
                ColorValue::Custom(text_colors.primary)
            } else {
                PaperProps::default().color
            },
            surface_role: (row.active && mutualzz_ui::has_wallpaper())
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("{}-paper", row.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .w_full()
    .flex_row()
    .items_center()
    .justify_between()
    .rounded(px(NAV_ROW_RADIUS))
    .px(theme_spacing(1.5))
    .py(theme_spacing(0.5))
    .min_h(px(NAV_ROW_MIN_HEIGHT))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(1.5))
            .child(icon_slot(
                NAV_ROW_ICON_SIZE,
                Icon::new(row.icon).weight(Weight::Fill),
            ))
            .child(
                div()
                    .typography(TypographyLevel::LabelSm)
                    .font_weight(FontWeight(weight))
                    .text_color(text_colors.secondary)
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(row.label.clone()),
            ),
    )
    .children(unread_indicator(0, row.unread && !row.active, cx));

    let click_select = row.on_select.clone();
    let key_select = row.on_select;
    div()
        .id(row.id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(row.label)
        .track_focus(&focus_handle)
        .flex()
        .flex_col()
        .flex_none()
        .ml(theme_spacing(1.5))
        .mr(theme_spacing(2.5))
        .px(theme_spacing(1.5))
        .cursor_pointer()
        .on_click(move |_event, window, cx| {
            if let Some(select) = &click_select {
                select(window, cx);
            }
        })
        .on_key_down(move |event, window, cx| {
            if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                return;
            }
            cx.stop_propagation();
            if let Some(select) = &key_select {
                select(window, cx);
            }
        })
        .child(inner)
        .into_any_element()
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
                space_flags: self.space_flags,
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
        let banner = self
            .banner_url
            .as_deref()
            .map(|url| space_banner(url_resource(url), self.banner_color, window, cx));
        let sidebar_tab = self
            .bridges
            .as_ref()
            .map(|bridges| bridges.sidebar_tab)
            .unwrap_or_default();
        let (nav_rows, bridge_list) = match self.bridges {
            Some(bridges) => {
                let channels_select = bridges.on_select_tab.clone();
                let bridges_select = bridges.on_select_tab;
                (
                    vec![
                        SidebarNavRow {
                            id: "tab-channels",
                            label: t("space:sidebar.channels").into(),
                            icon: IconName::Hash,
                            active: sidebar_tab == SpaceSidebarTab::Channels,
                            unread: false,
                            on_select: Some(Rc::new(move |window, cx| {
                                channels_select(SpaceSidebarTab::Channels, window, cx)
                            })),
                        },
                        SidebarNavRow {
                            id: "tab-bridges",
                            label: t("space:sidebar.bridges").into(),
                            icon: IconName::Cube,
                            active: sidebar_tab == SpaceSidebarTab::Bridges,
                            unread: bridges.unread,
                            on_select: Some(Rc::new(move |window, cx| {
                                bridges_select(SpaceSidebarTab::Bridges, window, cx)
                            })),
                        },
                    ],
                    Some(bridges.list),
                )
            }
            None => (
                vec![SidebarNavRow {
                    id: "tab-channels",
                    label: t("space:sidebar.channels").into(),
                    icon: IconName::Hash,
                    active: true,
                    unread: false,
                    on_select: None,
                }],
                None,
            ),
        };
        let nav_rows: Vec<AnyElement> = nav_rows
            .into_iter()
            .map(|row| sidebar_nav_row(row, window, cx))
            .collect();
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
                            offset: offsets.get(index).map_or(px(0.0), |offset| offset.y),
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
        let occupied = self
            .entries
            .iter()
            .any(|entry| !entry.voice_members.is_empty());
        let now = occupied.then(|| {
            let clock = window.use_keyed_state("channel-list-voice-clock", cx, |_window, cx| {
                VoiceClock::new(cx)
            });
            clock.read(cx);
            now_millis()
        });
        let (voice_rest, on_open_profile, voice_drag) = match self.voice {
            Some(voice) => (Some(voice.rest), voice.on_open_profile, voice.drag),
            None => (None, None, None),
        };
        let mut drag_layers: Vec<AnyElement> = Vec::new();
        let (on_begin_drag, dragging_user_id, over_channel_id, row_bounds) = match voice_drag {
            Some(drag) => {
                if let (Some(overlay), Some(rest)) = (&drag.overlay, &voice_rest) {
                    drag_layers.push(voice_member_overlay(overlay, rest, window, cx));
                }
                drag_layers.extend(drag.capture);
                (
                    Some(drag.on_begin),
                    drag.dragging_user_id,
                    drag.over_channel_id,
                    Some(drag.row_bounds),
                )
            }
            None => (None, None, None, None),
        };
        let voice_context = voice_rest.map(|rest| VoiceMemberRowContext {
            rest,
            on_open_profile,
            hover_state: hover_state.clone(),
            on_begin_drag,
            dragging_user_id,
        });
        let mut items = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            let hovered = hovered_id.as_deref() == Some(entry.id.as_str());
            let name = voice_context
                .as_ref()
                .map(|context| channel_name_markdown(&entry, hovered, &context.rest, window, cx));
            let drop_target = row_bounds.clone().map(|bounds| ChannelRowDropTarget {
                bounds,
                over: over_channel_id.as_deref() == Some(entry.id.as_str()),
            });
            let voice = match (&voice_context, now) {
                (Some(context), Some(now)) if !entry.voice_members.is_empty() => {
                    ChannelVoiceSection {
                        elapsed: mutualzz_client::voice::channel_occupied_at(
                            entry.voice_members.iter().map(|member| &member.state),
                        )
                        .map(|occupied_at| {
                            mutualzz_client::voice::format_voice_elapsed(now - occupied_at)
                        }),
                        rows: entry
                            .voice_members
                            .iter()
                            .map(|member| {
                                let member_hovered = hovered_id.as_deref()
                                    == Some(format!("voice-{}", member.state.user_id).as_str());
                                voice_channel_member_row(
                                    member,
                                    member_hovered,
                                    context,
                                    window,
                                    cx,
                                )
                            })
                            .collect(),
                    }
                }
                _ => ChannelVoiceSection::default(),
            };
            items.push(
                channel_list_item(
                    entry,
                    hovered,
                    hover_state.clone(),
                    &self.handlers,
                    &self.space_id,
                    ChannelRowExtras {
                        name,
                        drag: drags.pop().flatten(),
                        voice,
                        drop_target,
                    },
                    cx,
                )
                .into_any_element(),
            );
        }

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
        .children(drag_layers)
        .child(header)
        .child(
            div()
                .id("channel-list-scroll")
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .children(banner)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_shrink_0()
                        .pt(theme_spacing(1.25))
                        .pb(theme_spacing(0.5))
                        .gap(px(NAV_ROW_GAP))
                        .children(nav_rows),
                )
                .when_some(
                    bridge_list.filter(|_list| sidebar_tab == SpaceSidebarTab::Bridges),
                    |scroller, bridge_list| scroller.child(bridge_list),
                )
                .when(sidebar_tab == SpaceSidebarTab::Channels, |scroller| {
                    scroller.child(
                        div()
                            .id("channel-list-channels")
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
                            .flex_shrink_0()
                            .pt(px(LIST_PADDING_BLOCK))
                            .pb(px(LIST_PADDING_BLOCK))
                            .children(items),
                    )
                }),
        )
    }
}
