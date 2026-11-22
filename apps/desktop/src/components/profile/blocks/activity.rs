use mutualzz_i18n::t;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Context, Entity, Task, Window, div, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_client::presence::PresenceActivity;
use mutualzz_client::recent_activity::{RecentActivity, activity_identity};
use mutualzz_ui::ActiveTheme;

use super::{BlockContext, BlockFrame, block_surface, block_title, element_key};
use crate::components::presence::activities_list::{ActivitiesListProps, presence_activities_list};
use crate::components::profile::shared::recent_activities_section::{
    RecentActivitiesProps, recent_activities_section,
};
use crate::components::small_activity_status::{StatusDisplayStyle, custom_status_display_styled};
use crate::stores::profile_store;

const TICK_INTERVAL: Duration = Duration::from_secs(1);
const PAPER_ELEVATION: u8 = 2;
const ACTIVITY_ICON_SIZE: f32 = 40.0;
const RECENT_ICON_SIZE: f32 = 36.0;
const EMOJI_SIZE: f32 = 20.0;

pub struct ActivityOptions {
    pub show_custom_status: Option<bool>,
    pub show_playing: Option<bool>,
    pub show_listening: Option<bool>,
}

struct ActivityBlockState {
    activities_expanded: bool,
    activities_signature: String,
    recent_expanded: bool,
    recent_signature: String,
    _tick: Task<()>,
}

impl ActivityBlockState {
    fn new(cx: &mut Context<Self>) -> Self {
        let tick = cx.spawn(async move |state, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                if state.update(cx, |_state, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            activities_expanded: false,
            activities_signature: String::new(),
            recent_expanded: false,
            recent_signature: String::new(),
            _tick: tick,
        }
    }
}

fn live_signature(activities: &[PresenceActivity]) -> String {
    activities
        .iter()
        .map(|activity| {
            activity_identity(
                &activity.activity_type,
                activity.application_id.as_deref(),
                activity.name.as_deref().unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn recent_signature(rows: &[RecentActivity]) -> String {
    rows.iter()
        .map(RecentActivity::identity)
        .collect::<Vec<_>>()
        .join("|")
}

fn toggle(
    state: &Entity<ActivityBlockState>,
    flip: fn(&mut ActivityBlockState),
) -> crate::components::presence::activities_list::ToggleExpanded {
    let state = state.clone();
    Rc::new(move |_window, cx| {
        state.update(cx, |state, cx| {
            flip(state);
            cx.notify();
        });
    })
}

pub fn activity_block(
    options: ActivityOptions,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let owner_id = context.owner_id.to_owned();
    let rest = context.rest.clone();
    let state =
        window.use_keyed_state(element_key(context, "activity-state"), cx, |_window, cx| {
            profile_store::resolve_recent_activities(&owner_id, &rest, cx);
            ActivityBlockState::new(cx)
        });
    let scale = frame.scale;
    let summary = crate::components::presence::summarize(
        context
            .client_state
            .read(cx)
            .presences
            .get(context.owner_id),
        false,
        context.rest,
        cx,
    );
    let is_active = summary
        .as_ref()
        .is_some_and(|summary| matches!(summary.status.as_str(), "online" | "idle" | "dnd"));
    let mut hidden_types: Vec<&'static str> = Vec::new();
    if options.show_playing == Some(false) {
        hidden_types.push("playing");
    }
    if options.show_listening == Some(false) {
        hidden_types.push("listening");
    }
    let other_activities: Vec<PresenceActivity> = summary
        .as_ref()
        .map(|summary| {
            summary
                .activities
                .iter()
                .filter(|activity| !hidden_types.contains(&activity.activity_type.as_str()))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let custom = summary
        .as_ref()
        .and_then(|summary| summary.custom.clone())
        .filter(|_| options.show_custom_status != Some(false));
    let show_activities = !other_activities.is_empty();
    let has_live_content = is_active && (custom.is_some() || show_activities);
    let live_for_recent: &[PresenceActivity] = if is_active { &other_activities } else { &[] };
    let rows = profile_store::read(cx).recent_activities(context.owner_id);
    let recent_presence: Vec<PresenceActivity> = rows
        .iter()
        .flatten()
        .map(RecentActivity::to_presence_activity)
        .collect();
    crate::components::presence::activity_icon::request_fallback_icons(
        other_activities.iter().chain(recent_presence.iter()),
        context.rest,
        cx,
    );
    let next_live_signature = live_signature(&other_activities);
    let next_recent_signature = rows.as_deref().map(recent_signature).unwrap_or_default();
    state.update(cx, |state, _cx| {
        if state.activities_signature != next_live_signature {
            state.activities_signature = next_live_signature;
            state.activities_expanded = false;
        }
        if state.recent_signature != next_recent_signature {
            state.recent_signature = next_recent_signature;
            state.recent_expanded = false;
        }
    });
    let (activities_expanded, recent_expanded) = {
        let state = state.read(cx);
        (state.activities_expanded, state.recent_expanded)
    };
    let now_ms = chrono::Utc::now().timestamp_millis();
    let primary = cx.theme().typography.colors.primary;
    let custom_element = custom.filter(|_| has_live_content).and_then(|custom| {
        custom_status_display_styled(
            &custom,
            StatusDisplayStyle {
                font_size: scale.font_xs(),
                emoji_size: scale.px(EMOJI_SIZE),
                gap: scale.spacing(0.75),
                text_color: primary,
            },
        )
    });
    let activities_element = (has_live_content && show_activities)
        .then(|| {
            presence_activities_list(
                ActivitiesListProps {
                    id: element_key(context, "activity-live"),
                    activities: &other_activities,
                    icon_size: ACTIVITY_ICON_SIZE,
                    expanded: activities_expanded,
                    now_ms,
                    on_toggle: toggle(&state, |state| {
                        state.activities_expanded = !state.activities_expanded
                    }),
                    scale: scale.0,
                    scroll_when_expanded: true,
                },
                context.rest,
                cx,
            )
        })
        .flatten()
        .map(|list| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(list)
        });
    let recent_element = recent_activities_section(
        RecentActivitiesProps {
            id: element_key(context, "activity-recent"),
            rows: rows.as_deref(),
            live: live_for_recent,
            hidden_types: &hidden_types,
            icon_size: RECENT_ICON_SIZE,
            show_empty: !has_live_content,
            compact: false,
            expanded: recent_expanded,
            now_ms,
            on_toggle: toggle(&state, |state| {
                state.recent_expanded = !state.recent_expanded
            }),
            scale: scale.0,
        },
        context.rest,
        cx,
    );
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .gap(scale.spacing(1.0))
                .p(frame.padding_or(1.5))
                .child(block_title(
                    IconName::Pulse,
                    &t("settings:profile.blocks.activity"),
                    scale,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(scale.spacing(0.75))
                        .min_w_0()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .children(custom_element)
                        .children(activities_element)
                        .children(recent_element),
                ),
        )
        .into_any_element()
}
