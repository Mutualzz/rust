pub mod member_list_item;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Entity, ListAlignment, ListScrollEvent, ListState, SharedString, Task, Window,
    div, list, prelude::*, px,
};
use mutualzz_client::typing_emojis::ResolvedTypingEmojis;
use mutualzz_client::{
    MemberListRow, MemberListSegments, RestClient, SpaceMemberWindow, VisibleMemberRow,
    build_member_list_segments, member_list_group_name,
};
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{SurfaceRole, WallpaperSurfaceRole, theme_spacing};

use crate::components::list_section::list_section_header;
use crate::components::paper::{self, paper};
use crate::components::skeletons::member_row_skeleton::{
    member_list_placeholder, member_row_skeleton,
};
use crate::utils::list_splice::sync_list;
use member_list_item::{MemberListItemData, member_list_item};

const MEMBER_LIST_WIDTH: f32 = 240.0;
const HEADER_PADDING_TOP: f32 = 6.0;
const SIDE_PADDING: f32 = 2.0;
const LIST_OVERDRAW: f32 = 400.0;
const WINDOW_DEBOUNCE: Duration = Duration::from_millis(100);
const MIN_ROW_HEIGHT: f32 = 36.0;

#[derive(Clone, Default)]
pub struct MemberRoles {
    pub highest: Option<mutualzz_protocol::Role>,
    pub icon: Option<mutualzz_protocol::Role>,
}

pub type SubscribeMemberChunks = Rc<dyn Fn(Vec<usize>, &mut App)>;

pub struct MemberListData {
    pub key: String,
    pub window: SpaceMemberWindow,
    pub owner_id: Option<String>,
    pub viewer_id: Option<String>,
    pub viewer_can_moderate: bool,
    pub statuses: HashMap<String, String>,
    pub member_roles: HashMap<String, MemberRoles>,
    pub pending_rules: HashSet<String>,
    pub summaries: HashMap<String, crate::components::presence::ActivitySummary>,
    pub typing: HashMap<String, Option<ResolvedTypingEmojis>>,
    pub on_open_profile: Option<crate::routes::authenticated::ProfilePopoutOpener>,
    pub rest: RestClient,
    pub subscribe: SubscribeMemberChunks,
}

#[derive(Default)]
struct WindowRequest {
    segments: MemberListSegments,
    subscribe: Option<SubscribeMemberChunks>,
    debounce: Option<Task<()>>,
}

struct MemberListView {
    list_state: ListState,
    keys: Vec<String>,
    request: Rc<RefCell<WindowRequest>>,
    layout_key: Option<(usize, Vec<String>)>,
}

impl MemberListView {
    fn new() -> Self {
        let list_state = ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW));
        let request = Rc::new(RefCell::new(WindowRequest::default()));
        let scroll_request = request.clone();
        list_state.set_scroll_handler(move |event: &ListScrollEvent, _window, cx| {
            let (chunks, subscribe) = {
                let request = scroll_request.borrow();
                (
                    request
                        .segments
                        .chunks_for_range(event.visible_range.clone()),
                    request.subscribe.clone(),
                )
            };
            let Some(subscribe) = subscribe else {
                return;
            };
            let task = cx.spawn(async move |cx| {
                cx.background_executor().timer(WINDOW_DEBOUNCE).await;
                cx.update(|cx| subscribe(chunks, cx));
            });
            scroll_request.borrow_mut().debounce = Some(task);
        });
        Self {
            list_state,
            keys: Vec::new(),
            request,
            layout_key: None,
        }
    }
}

struct RenderData {
    segments: MemberListSegments,
    window: SpaceMemberWindow,
    owner_id: Option<String>,
    viewer_id: Option<String>,
    viewer_can_moderate: bool,
    statuses: HashMap<String, String>,
    member_roles: HashMap<String, MemberRoles>,
    pending_rules: HashSet<String>,
    summaries: HashMap<String, crate::components::presence::ActivitySummary>,
    typing: HashMap<String, Option<ResolvedTypingEmojis>>,
    on_open_profile: Option<crate::routes::authenticated::ProfilePopoutOpener>,
    rest: RestClient,
    hovered_id: Option<String>,
    hover_state: Entity<Option<String>>,
    collapsed_state: Entity<HashSet<String>>,
}

fn row_key(data: &RenderData, visible_index: usize) -> String {
    match data.segments.resolve_row(visible_index) {
        Some(VisibleMemberRow::Header(segment_index)) => {
            format!("header-{}", data.segments.segments[segment_index].group.id)
        }
        Some(VisibleMemberRow::Member { absolute_index, .. }) => {
            match data.window.rows.get(absolute_index).cloned().flatten() {
                Some(MemberListRow::Member(member)) => format!("member-{}", member.user_id),
                _ => format!("row-{absolute_index}"),
            }
        }
        None => format!("empty-{visible_index}"),
    }
}

fn render_row(
    data: &RenderData,
    visible_index: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match data.segments.resolve_row(visible_index) {
        Some(VisibleMemberRow::Header(segment_index)) => {
            let segment = &data.segments.segments[segment_index];
            let group_id = segment.group.id.clone();
            let toggle_state = data.collapsed_state.clone();
            div()
                .pt(theme_spacing(HEADER_PADDING_TOP))
                .px(theme_spacing(SIDE_PADDING))
                .child(list_section_header(
                    SharedString::from(format!("member-group-{group_id}")),
                    member_group_header(&segment.group, window, cx),
                    segment.open,
                    move |_window, cx| {
                        toggle_state.update(cx, |collapsed, cx| {
                            if !collapsed.remove(&group_id) {
                                collapsed.insert(group_id.clone());
                            }
                            cx.notify();
                        });
                    },
                ))
                .into_any_element()
        }
        Some(VisibleMemberRow::Member {
            absolute_index,
            is_first_in_section,
        }) => {
            let content = match data.window.rows.get(absolute_index).cloned().flatten() {
                Some(MemberListRow::Member(member)) => {
                    let hovered = data.hovered_id.as_deref() == Some(member.user_id.as_str());
                    let timeout_ends_at =
                        mutualzz_client::permissions::is_timed_out(member.timeout_until.as_deref())
                            .then(|| {
                                mutualzz_client::permissions::timeout_ends_at(
                                    member.timeout_until.as_deref(),
                                )
                            })
                            .flatten()
                            .filter(|_| {
                                data.viewer_can_moderate
                                    || data.viewer_id.as_deref() == Some(member.user_id.as_str())
                            });
                    let item = MemberListItemData {
                        timeout_ends_at,
                        pending_rules: data.pending_rules.contains(&member.user_id),
                        status: data.statuses.get(&member.user_id).cloned(),
                        summary: data.summaries.get(&member.user_id).cloned(),
                        is_owner: data.owner_id.as_deref() == Some(member.user_id.as_str()),
                        roles: data
                            .member_roles
                            .get(&member.user_id)
                            .cloned()
                            .unwrap_or_default(),
                        typing: data.typing.get(&member.user_id).cloned(),
                        member: *member,
                    };
                    member_list_item(
                        item,
                        hovered,
                        data.hover_state.clone(),
                        data.on_open_profile.clone(),
                        &data.rest,
                        window,
                        cx,
                    )
                    .into_any_element()
                }
                _ => member_row_skeleton(absolute_index),
            };
            div()
                .px(theme_spacing(SIDE_PADDING))
                .when(!is_first_in_section, |row| row.pt(theme_spacing(1.25)))
                .child(content)
                .into_any_element()
        }
        None => div().into_any_element(),
    }
}

#[derive(IntoElement)]
pub struct MemberList {
    pub data: MemberListData,
}

impl RenderOnce for MemberList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = self.data;
        let hover_state = window.use_keyed_state("member-list-hovered", cx, |_window, _cx| {
            Option::<String>::None
        });
        let collapsed_state =
            window.use_keyed_state("member-list-collapsed", cx, |_window, _cx| {
                HashSet::<String>::new()
            });
        let view = window.use_keyed_state(
            SharedString::from(format!("member-list-view-{}", data.key)),
            cx,
            |_window, _cx| MemberListView::new(),
        );
        let collapsed = collapsed_state.read(cx).clone();
        let segments = build_member_list_segments(&data.window.groups, &collapsed);
        let render_data = Rc::new(RenderData {
            segments: segments.clone(),
            window: data.window,
            owner_id: data.owner_id,
            viewer_id: data.viewer_id,
            viewer_can_moderate: data.viewer_can_moderate,
            statuses: data.statuses,
            member_roles: data.member_roles,
            pending_rules: data.pending_rules,
            summaries: data.summaries,
            typing: data.typing,
            on_open_profile: data.on_open_profile,
            rest: data.rest,
            hovered_id: hover_state.read(cx).clone(),
            hover_state,
            collapsed_state,
        });
        let keys: Vec<String> = (0..segments.visible_total)
            .map(|visible_index| row_key(&render_data, visible_index))
            .collect();
        let subscribe = data.subscribe;
        let mut collapsed_ids: Vec<String> = collapsed.iter().cloned().collect();
        collapsed_ids.sort();
        let layout_key = (segments.visible_total, collapsed_ids);
        let (list_state, resubscribe) = view.update(cx, |view, _cx| {
            {
                let mut request = view.request.borrow_mut();
                request.segments = segments.clone();
                request.subscribe = Some(subscribe.clone());
            }
            sync_list(&view.list_state, &mut view.keys, keys);
            let changed = view
                .layout_key
                .as_ref()
                .is_some_and(|previous| *previous != layout_key);
            view.layout_key = Some(layout_key);
            let resubscribe = changed.then(|| {
                let start = view.list_state.logical_scroll_top().item_ix;
                let viewport = f32::from(view.list_state.viewport_bounds().size.height);
                let visible = (viewport / MIN_ROW_HEIGHT).ceil() as usize + 1;
                let end = (start + visible).min(segments.visible_total);
                segments.chunks_for_range(start..end.max(start + 1))
            });
            (view.list_state.clone(), resubscribe)
        });
        if let Some(chunks) = resubscribe {
            subscribe(chunks, cx);
        }
        let item_data = render_data.clone();
        let content = if segments.visible_total == 0 {
            member_list_placeholder(mutualzz_i18n::t("chat:loading"))
        } else {
            list(list_state, move |visible_index, window, cx| {
                render_row(&item_data, visible_index, window, cx)
            })
            .flex_1()
            .min_h_0()
            .into_any_element()
        };

        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .id("member-list")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .w(px(MEMBER_LIST_WIDTH))
        .h_full()
        .overflow_x_hidden()
        .child(content)
    }
}

fn member_group_header(
    group: &mutualzz_protocol::MemberListGroupSummary,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label = format!("{} - {}", member_list_group_name(group), group.count);
    if group.id == "online" || group.id == "offline" {
        return label.into_any_element();
    }
    let text_color = mutualzz_ui::ActiveTheme::theme(cx)
        .typography
        .colors
        .primary;
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .child(crate::components::role::role_name::role_name(
            crate::components::role::role_name::RoleNameProps {
                id: SharedString::from(format!("member-group-name-{}", group.id)),
                name: &group.name,
                text_color,
                level: Some(mutualzz_ui_core::TypographyLevel::LabelXs),
                name_style: None,
                prefix: None,
                font_scale: 1.0,
                font_weight: None,
            },
            window,
            cx,
        ))
        .child(format!(" - {}", group.count))
        .into_any_element()
}
