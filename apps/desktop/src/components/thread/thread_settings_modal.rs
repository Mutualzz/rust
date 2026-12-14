use gpui::{
    Context, Entity, EventEmitter, Focusable, FontWeight, Subscription, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::slowmode::{SLOWMODE_OPTIONS_SECONDS, format_slowmode_duration};
use mutualzz_client::threads::{
    DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES, THREAD_NAME_MAX_LENGTH, thread_label_key,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::FORUM_POST_MAX_TAGS;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, Select,
    SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};
use std::rc::Rc;

use super::{auto_archive_select, labeled_column, switch_row, thread_error_message};
use crate::components::forum::forum_tags::{TagPickerProps, forum_tag_picker};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 12.0;
const CARD_WIDTH: f32 = 460.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;

pub enum ThreadSettingsEvent {
    Close,
}

pub struct ThreadSettingsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    thread_id: String,
    name: Entity<InputState>,
    auto_archive_minutes: u32,
    rate_limit_per_user: u32,
    invitable: bool,
    locked: bool,
    is_forum_post: bool,
    parent_id: Option<String>,
    initial_tag_ids: Vec<String>,
    tag_ids: Vec<String>,
    pinned: bool,
    pending: bool,
    _subscription: Subscription,
}

impl EventEmitter<ThreadSettingsEvent> for ThreadSettingsModal {}

impl ThreadSettingsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        thread_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (initial_name, auto_archive_minutes, rate_limit_per_user, invitable, locked) = {
            let state = client_state.read(cx);
            let thread = state.channels.get(&thread_id);
            let metadata = thread.and_then(|thread| thread.thread.as_ref());
            (
                thread
                    .and_then(|thread| thread.name.clone())
                    .unwrap_or_default(),
                metadata.map_or(DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES, |metadata| {
                    metadata.auto_archive_minutes
                }),
                thread.map_or(0, |thread| thread.rate_limit_seconds()),
                metadata.is_none_or(|metadata| metadata.invitable),
                thread.is_some_and(|thread| thread.thread_locked()),
            )
        };
        let (is_forum_post, parent_id, initial_tag_ids, pinned) = {
            let state = client_state.read(cx);
            let thread = state.channels.get(&thread_id);
            (
                state.is_forum_post(&thread_id),
                thread.and_then(|thread| thread.parent_id.clone()),
                thread
                    .map(|thread| thread.applied_tag_ids().to_vec())
                    .unwrap_or_default(),
                thread.is_some_and(|thread| thread.is_pinned_post()),
            )
        };
        if is_forum_post && let Some(parent_id) = parent_id.as_deref() {
            crate::stores::forum_queries::ensure_forum(&rest, parent_id, cx);
        }
        let name = cx.new(|cx| {
            let mut input = InputState::new(cx).with_max_length(THREAD_NAME_MAX_LENGTH);
            input.set_content(initial_name, window, cx);
            input
        });
        window.focus(&name.focus_handle(cx), cx);
        let subscription = cx.subscribe(&name, |_modal, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        Self {
            rest,
            client_state,
            thread_id,
            name,
            auto_archive_minutes,
            rate_limit_per_user,
            invitable,
            locked,
            is_forum_post,
            parent_id,
            tag_ids: initial_tag_ids.clone(),
            initial_tag_ids,
            pinned,
            pending: false,
            _subscription: subscription,
        }
    }

    fn permissions(&self, cx: &gpui::App) -> (bool, bool) {
        let state = self.client_state.read(cx);
        let can_manage = state.can_manage_threads(&self.thread_id);
        (
            can_manage,
            can_manage || state.is_thread_owner(&self.thread_id),
        )
    }

    fn changes(&self, cx: &gpui::App) -> serde_json::Map<String, serde_json::Value> {
        let (can_manage, can_edit_basics) = self.permissions(cx);
        let state = self.client_state.read(cx);
        let mut changes = serde_json::Map::new();
        let Some(thread) = state.channels.get(&self.thread_id) else {
            return changes;
        };
        let metadata = thread.thread.as_ref();
        let trimmed_name = self.name.read(cx).text().trim().to_owned();
        if can_edit_basics
            && !trimmed_name.is_empty()
            && Some(trimmed_name.as_str()) != thread.name.as_deref()
        {
            changes.insert("name".into(), trimmed_name.into());
        }
        if can_edit_basics
            && Some(self.auto_archive_minutes)
                != metadata.map(|metadata| metadata.auto_archive_minutes)
        {
            changes.insert(
                "autoArchiveMinutes".into(),
                self.auto_archive_minutes.into(),
            );
        }
        if can_manage && self.rate_limit_per_user != thread.rate_limit_seconds() {
            changes.insert("rateLimitPerUser".into(), self.rate_limit_per_user.into());
        }
        if thread.is_private_thread()
            && can_edit_basics
            && Some(self.invitable) != metadata.map(|metadata| metadata.invitable)
        {
            changes.insert("invitable".into(), self.invitable.into());
        }
        if can_manage && self.locked != thread.thread_locked() {
            changes.insert("locked".into(), self.locked.into());
        }
        let tags_changed = self.tag_ids.len() != self.initial_tag_ids.len()
            || self
                .tag_ids
                .iter()
                .any(|tag_id| !self.initial_tag_ids.contains(tag_id));
        if self.is_forum_post && can_edit_basics && tags_changed {
            changes.insert("appliedTagIds".into(), self.tag_ids.clone().into());
        }
        if self.is_forum_post && can_manage && self.pinned != thread.is_pinned_post() {
            changes.insert("pinned".into(), self.pinned.into());
        }
        changes
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let changes = self.changes(cx);
        if changes.is_empty() {
            cx.emit(ThreadSettingsEvent::Close);
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let thread_id = self.thread_id.clone();
        let patch = serde_json::Value::Object(changes);
        let task = Tokio::spawn_result(
            cx,
            async move { rest.update_thread(&thread_id, &patch).await },
        );
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(thread) => {
                        modal
                            .client_state
                            .update(cx, |state, _cx| state.upsert_channel(thread));
                        cx.emit(ThreadSettingsEvent::Close);
                    }
                    Err(error) => {
                        crate::components::toast::show_error(thread_error_message(&error), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ThreadSettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (can_manage, can_edit_basics) = self.permissions(cx);
        let is_private = self
            .client_state
            .read(cx)
            .channels
            .get(&self.thread_id)
            .is_some_and(|thread| thread.is_private_thread());
        let pending = self.pending;
        let muted = cx.theme().typography.colors.muted;
        let is_forum_post = self.is_forum_post;
        let label = |key: &str| t(&thread_label_key(is_forum_post, key));
        let forum_tags = self
            .parent_id
            .as_deref()
            .filter(|_parent_id| is_forum_post && can_edit_basics)
            .and_then(|parent_id| crate::stores::forum_queries::forum(parent_id, cx))
            .map(|forum| forum.sorted_tags())
            .unwrap_or_default();
        let tag_picker = (!forum_tags.is_empty()).then(|| {
            let modal = cx.weak_entity();
            forum_tag_picker(
                TagPickerProps {
                    id_prefix: "thread-settings",
                    tags: &forum_tags,
                    value: &self.tag_ids,
                    can_use_moderated: can_manage,
                    initial_value: &self.initial_tag_ids,
                    max: FORUM_POST_MAX_TAGS,
                    on_change: Rc::new(move |next, _window, cx| {
                        let _ = modal.update(cx, |modal, cx| {
                            modal.tag_ids = next;
                            cx.notify();
                        });
                    }),
                },
                self.client_state.read(cx),
                &self.rest,
                cx,
            )
        });
        let slowmode_options: Vec<SelectOption> = SLOWMODE_OPTIONS_SECONDS
            .iter()
            .map(|seconds| SelectOption {
                value: seconds.to_string().into(),
                label: if *seconds == 0 {
                    t("space:channels.slowmodeOff")
                } else {
                    format_slowmode_duration(*seconds)
                }
                .into(),
                variant: None,
                content: None,
            })
            .collect();
        paper(
            PaperProps {
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .id("thread-settings-card")
        .flex_col()
        .gap(theme_spacing(2.5))
        .p(theme_spacing(5.0))
        .rounded(px(CARD_RADIUS))
        .w(px(CARD_WIDTH))
        .max_w_full()
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(label("settings")),
        )
        .when(can_edit_basics, |card| {
            let modal = cx.weak_entity();
            card.child(input_with_label(
                InputWithLabelProps {
                    id: "thread-settings-name".into(),
                    label: label("name").into(),
                    description: None,
                    required: false,
                    api_error: None,
                    disabled: false,
                    end_decorator: None,
                },
                &self.name,
                window,
                cx,
            ))
            .child(auto_archive_select(
                "thread-settings-auto-archive",
                self.auto_archive_minutes,
                move |minutes, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.auto_archive_minutes = minutes;
                        cx.notify();
                    });
                },
            ))
        })
        .when_some(tag_picker, |card, picker| {
            card.child(labeled_column(t("chat:forum.tags"), picker))
        })
        .when(can_manage, |card| {
            let modal = cx.weak_entity();
            card.child(labeled_column(
                t("space:channels.slowmode"),
                Select::new(
                    "thread-settings-slowmode",
                    SelectProps::default(),
                    slowmode_options,
                    Some(self.rate_limit_per_user.to_string().into()),
                )
                .on_change(move |value, _window, cx| {
                    let Ok(seconds) = value.parse::<u32>() else {
                        return;
                    };
                    let _ = modal.update(cx, |modal, cx| {
                        modal.rate_limit_per_user = seconds;
                        cx.notify();
                    });
                })
                .into_any_element(),
            ))
        })
        .when(is_private && can_edit_basics, |card| {
            let modal = cx.weak_entity();
            card.child(switch_row(
                "thread-settings-invitable",
                t("chat:threads.invitable"),
                Some(t("chat:threads.invitableHint")),
                self.invitable,
                muted,
                move |checked, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.invitable = checked;
                        cx.notify();
                    });
                },
            ))
        })
        .when(is_forum_post && can_manage, |card| {
            let modal = cx.weak_entity();
            card.child(switch_row(
                "thread-settings-pinned",
                t("chat:forum.pinPost"),
                Some(t("chat:forum.pinHint")),
                self.pinned,
                muted,
                move |checked, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.pinned = checked;
                        cx.notify();
                    });
                },
            ))
        })
        .when(can_manage, |card| {
            let modal = cx.weak_entity();
            card.child(switch_row(
                "thread-settings-locked",
                label("lock"),
                Some(label("lockedNotice")),
                self.locked,
                muted,
                move |checked, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.locked = checked;
                        cx.notify();
                    });
                },
            ))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "thread-settings-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|_modal, _event, _window, cx| {
                        cx.emit(ThreadSettingsEvent::Close);
                    })),
                )
                .child(
                    Button::new(
                        "thread-settings-save",
                        t("common:save"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            expand: true,
                            loading: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.save(cx))),
                ),
        )
    }
}
