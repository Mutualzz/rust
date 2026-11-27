use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Pixels, Point, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps};
use mutualzz_ui_core::{
    Size, SizeValue, SurfaceRole, Variant, WallpaperSurfaceRole, theme_spacing,
};

use crate::components::button;
use crate::components::channel::channel_list_header::{
    ChannelListHeaderProps, channel_list_header,
};
use crate::components::channel::channel_list_item::{
    ChannelListEntry, ChannelListItemHandlers, ChannelRowDrag, ChannelRowExtras,
    ChannelVoiceSection, channel_list_item,
};
use crate::components::dm_channel::bridge_channel_list::BridgeChannelList;
use crate::components::paper::{self, paper};
use crate::components::voice::member_row::{VoiceMemberRowContext, voice_channel_member_row};
use crate::stores::space_store::SpaceSidebarTab;

const CHANNEL_LIST_RADIUS: f32 = 12.0;
const TAB_SPACING: f32 = 4.0;
const LIST_PADDING_BLOCK: f32 = 40.0;
const TAB_UNREAD_DOT_SIZE: f32 = 8.0;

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
    pub bridges: Option<ChannelListBridges>,
    pub voice: Option<ChannelListVoice>,
}

fn sidebar_tab_button(id: &'static str, label: &str, icon: IconName, active: bool) -> Button {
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
        let sidebar_tab = self
            .bridges
            .as_ref()
            .map(|bridges| bridges.sidebar_tab)
            .unwrap_or_default();
        let primary_color = cx.theme().colors.primary;
        let (tab_buttons, bridge_list) = match self.bridges {
            Some(bridges) => {
                let channels_select = bridges.on_select_tab.clone();
                let bridges_select = bridges.on_select_tab;
                let show_dot = bridges.unread && sidebar_tab != SpaceSidebarTab::Bridges;
                (
                    vec![
                        sidebar_tab_button(
                            "tab-channels",
                            &t("space:sidebar.channels"),
                            IconName::Hash,
                            sidebar_tab == SpaceSidebarTab::Channels,
                        )
                        .on_click(move |_event, window, cx| {
                            channels_select(SpaceSidebarTab::Channels, window, cx)
                        }),
                        sidebar_tab_button(
                            "tab-bridges",
                            &t("space:sidebar.bridges"),
                            IconName::Cube,
                            sidebar_tab == SpaceSidebarTab::Bridges,
                        )
                        .when(show_dot, |tab| {
                            tab.end_decorator(
                                div()
                                    .size(px(TAB_UNREAD_DOT_SIZE))
                                    .rounded_full()
                                    .bg(primary_color),
                            )
                        })
                        .on_click(move |_event, window, cx| {
                            bridges_select(SpaceSidebarTab::Bridges, window, cx)
                        }),
                    ],
                    Some(bridges.list),
                )
            }
            None => (
                vec![sidebar_tab_button(
                    "tab-channels",
                    &t("space:sidebar.channels"),
                    IconName::Hash,
                    true,
                )],
                None,
            ),
        };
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
        let voice_context = self.voice.map(|voice| VoiceMemberRowContext {
            rest: voice.rest,
            on_open_profile: voice.on_open_profile,
            hover_state: hover_state.clone(),
        });
        let mut items = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            let hovered = hovered_id.as_deref() == Some(entry.id.as_str());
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
                        drag: drags.pop().flatten(),
                        voice,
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
                        .children(tab_buttons),
                ),
        )
        .when_some(
            bridge_list.filter(|_list| sidebar_tab == SpaceSidebarTab::Bridges),
            |channel_list, bridge_list| channel_list.child(bridge_list),
        )
        .when(sidebar_tab == SpaceSidebarTab::Channels, |channel_list| {
            channel_list.child(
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
        })
    }
}
