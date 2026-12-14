use mutualzz_i18n::{t, t_count};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, FontWeight, SharedString, Window, anchored, deferred, div, point,
    prelude::*, px, rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, PaperProps, PaperVariant,
    StyledTypography, icon_slot,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, SurfaceRole, TypographyLevel, WallpaperSurfaceRole,
    theme_spacing,
};

use super::ChatView;

const PANEL_WIDTH: f32 = 400.0;
const PANEL_ELEVATION: i8 = 8;
const PANEL_RADIUS: f32 = 4.0;
const PANEL_OFFSET: f32 = 10.0;
const VIEWPORT_MARGIN: f32 = 16.0;
const LIST_MAX_HEIGHT: f32 = 520.0;
const LIST_MAX_HEIGHT_FRACTION: f32 = 0.6;
const HEADER_ICON_SIZE: f32 = 18.0;
const HEADER_BORDER: u32 = 0xFFFF_FF0F;
const ROW_HOVER: u32 = 0xFFFF_FF0D;
const ROW_RADIUS: f32 = 6.0;
const ROW_ICON_SIZE: f32 = 18.0;
const BADGE_ICON_SIZE: f32 = 14.0;
const BADGE_OPACITY: f32 = 0.6;
const POPOVER_PRIORITY: usize = 3;
const REOPEN_GUARD: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThreadsTab {
    Active,
    Archived,
}

pub(super) struct ThreadsPopoverState {
    channel_id: String,
    tab: ThreadsTab,
    archived_ids: Vec<String>,
    archived_requested: bool,
    archived_has_more: bool,
    archived_loading: bool,
}

impl ChatView {
    pub(crate) fn toggle_threads_popover(&mut self, channel_id: String, cx: &mut Context<Self>) {
        if self.threads_popover.is_some() {
            self.close_threads_popover(cx);
            return;
        }
        if self
            .threads_popover_closed_at
            .is_some_and(|closed_at| closed_at.elapsed() < REOPEN_GUARD)
        {
            return;
        }
        self.threads_popover = Some(ThreadsPopoverState {
            channel_id: channel_id.clone(),
            tab: ThreadsTab::Active,
            archived_ids: Vec::new(),
            archived_requested: false,
            archived_has_more: false,
            archived_loading: false,
        });
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.threads(&channel_id, false, None, &[]).await
        });
        cx.spawn(async move |chat, cx| {
            let Ok(response) = request.await else {
                return;
            };
            let _ = chat.update(cx, |chat, cx| {
                chat.state.update(cx, |state, _cx| {
                    for thread in response.threads {
                        state.upsert_channel(thread);
                    }
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn close_threads_popover(&mut self, cx: &mut Context<Self>) {
        if self.threads_popover.take().is_some() {
            self.threads_popover_closed_at = Some(Instant::now());
            cx.notify();
        }
    }

    fn select_threads_tab(&mut self, tab: ThreadsTab, cx: &mut Context<Self>) {
        let Some(popover) = self.threads_popover.as_mut() else {
            return;
        };
        popover.tab = tab;
        let needs_first_page = tab == ThreadsTab::Archived && !popover.archived_requested;
        cx.notify();
        if needs_first_page {
            self.load_archived_threads(cx);
        }
    }

    fn load_archived_threads(&mut self, cx: &mut Context<Self>) {
        let Some(popover) = self.threads_popover.as_mut() else {
            return;
        };
        if popover.archived_loading {
            return;
        }
        let before = popover
            .archived_ids
            .last()
            .and_then(|thread_id| self.state.read(cx).channels.get(thread_id))
            .and_then(|thread| thread.thread.as_ref())
            .and_then(|metadata| metadata.archived_at.clone());
        popover.archived_requested = true;
        popover.archived_loading = true;
        let channel_id = popover.channel_id.clone();
        let rest = self.rest.clone();
        let request_channel_id = channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.threads(&request_channel_id, true, before.as_deref(), &[])
                .await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                let response = result.ok();
                if let Some(response) = &response {
                    chat.state.update(cx, |state, _cx| {
                        for thread in response.threads.clone() {
                            state.upsert_channel(thread);
                        }
                    });
                }
                if let Some(popover) = chat
                    .threads_popover
                    .as_mut()
                    .filter(|popover| popover.channel_id == channel_id)
                {
                    popover.archived_loading = false;
                    if let Some(response) = response {
                        popover.archived_has_more = response.has_more;
                        popover
                            .archived_ids
                            .extend(response.threads.into_iter().map(|thread| thread.id));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn threads_row(
        &self,
        thread_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let focus = crate::components::thread::keyboard_focus(
            &format!("threads-popover-row-{thread_id}"),
            window,
            cx,
        );
        let state = self.state.read(cx);
        let thread = state.channels.get(thread_id)?;
        let unread = state.channel_is_unread(thread);
        let muted = cx.theme().typography.colors.muted;
        let open_chat = cx.weak_entity();
        let open_thread_id = thread_id.to_owned();
        let menu_thread_id = thread_id.to_owned();
        let key_chat = cx.weak_entity();
        let key_thread_id = thread_id.to_owned();
        let ring = focus
            .ring_visible
            .then(|| crate::components::thread::focus_ring(px(ROW_RADIUS), cx));
        Some(
            div()
                .id(SharedString::from(format!(
                    "threads-popover-row-{thread_id}"
                )))
                .role(gpui::accesskit::Role::Button)
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.25))
                .rounded(px(ROW_RADIUS))
                .relative()
                .track_focus(&focus.handle)
                .cursor_pointer()
                .hover(|style| style.bg(rgba(ROW_HOVER)))
                .on_click(move |_event, window, cx| {
                    let open_thread_id = open_thread_id.clone();
                    let _ = open_chat.update(cx, |chat, cx| {
                        chat.close_threads_popover(cx);
                        chat.open_thread_in_panel(open_thread_id, window, cx);
                    });
                })
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key != "enter" {
                        return;
                    }
                    cx.stop_propagation();
                    let key_thread_id = key_thread_id.clone();
                    let _ = key_chat.update(cx, |chat, cx| {
                        chat.close_threads_popover(cx);
                        chat.open_thread_in_panel(key_thread_id, window, cx);
                    });
                })
                .children(ring)
                .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                    crate::routes::authenticated::open_thread_menu(
                        menu_thread_id.clone(),
                        event.position,
                        window,
                        cx,
                    );
                })
                .child(icon_slot(
                    ROW_ICON_SIZE,
                    Icon::new(if thread.is_private_thread() {
                        IconName::LockKey
                    } else {
                        IconName::ChatsCircle
                    })
                    .weight(Weight::Fill),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(if unread {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(thread.name.clone().unwrap_or_default()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(t_count(
                                    "chat:threads.messages",
                                    i64::from(thread.thread_message_count()),
                                    &[],
                                )),
                        ),
                )
                .when(thread.thread_locked(), |row| {
                    row.child(div().opacity(BADGE_OPACITY).child(icon_slot(
                        BADGE_ICON_SIZE,
                        Icon::new(IconName::LockSimple).weight(Weight::Fill),
                    )))
                })
                .when(thread.thread_archived(), |row| {
                    row.child(div().opacity(BADGE_OPACITY).child(icon_slot(
                        BADGE_ICON_SIZE,
                        Icon::new(IconName::Archive).weight(Weight::Fill),
                    )))
                })
                .into_any_element(),
        )
    }

    pub(super) fn threads_popover_element(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let popover = self.threads_popover.as_ref()?;
        let channel_id = popover.channel_id.clone();
        if self.selected_channel_id.as_deref() != Some(channel_id.as_str()) {
            self.threads_popover = None;
            return None;
        }
        let trigger = self.threads_trigger_bounds.get()?;
        let tab = popover.tab;
        let archived_has_more = popover.archived_has_more;
        let archived_loading = popover.archived_loading;
        let archived_ids = popover.archived_ids.clone();
        let viewport = window.viewport_size();
        let width = PANEL_WIDTH.min(f32::from(viewport.width) - VIEWPORT_MARGIN);
        let list_max_height =
            (f32::from(viewport.height) * LIST_MAX_HEIGHT_FRACTION).min(LIST_MAX_HEIGHT);
        let shown_ids: Vec<String> = {
            let state = self.state.read(cx);
            match tab {
                ThreadsTab::Active => state
                    .active_threads_for_parent(&channel_id)
                    .into_iter()
                    .filter(|thread| state.can_view_channel(&thread.id))
                    .map(|thread| thread.id.clone())
                    .collect(),
                ThreadsTab::Archived => {
                    let mut archived: Vec<&mutualzz_protocol::Channel> = state
                        .threads_for_parent(&channel_id)
                        .into_iter()
                        .filter(|thread| {
                            thread.thread_archived() && archived_ids.contains(&thread.id)
                        })
                        .collect();
                    archived.sort_by(|first, second| {
                        let archived_at = |thread: &mutualzz_protocol::Channel| {
                            thread
                                .thread
                                .as_ref()
                                .and_then(|metadata| metadata.archived_at.clone())
                                .unwrap_or_default()
                        };
                        archived_at(second).cmp(&archived_at(first))
                    });
                    archived
                        .into_iter()
                        .map(|thread| thread.id.clone())
                        .collect()
                }
            }
        };
        let can_create = self.state.read(cx).can_create_thread(&channel_id, false);
        let muted = cx.theme().typography.colors.muted;
        let body = if shown_ids.is_empty() {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .text_center()
                .px(theme_spacing(3.0))
                .py(theme_spacing(5.0))
                .child(match tab {
                    ThreadsTab::Active => t("chat:threads.emptyActive"),
                    ThreadsTab::Archived => t("chat:threads.emptyArchived"),
                })
                .into_any_element()
        } else {
            let rows: Vec<AnyElement> = shown_ids
                .iter()
                .filter_map(|thread_id| self.threads_row(thread_id, window, cx))
                .collect();
            let load_more = cx.weak_entity();
            div()
                .id("threads-popover-list")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .max_h(px(list_max_height))
                .overflow_x_hidden()
                .overflow_y_scroll()
                .p(theme_spacing(1.0))
                .children(rows)
                .when(tab == ThreadsTab::Archived && archived_has_more, |list| {
                    list.child(
                        Button::new(
                            "threads-popover-load-more",
                            t("chat:threads.loadMore"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                loading: archived_loading,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            let _ = load_more.update(cx, |chat, cx| chat.load_archived_threads(cx));
                        }),
                    )
                })
                .into_any_element()
        };
        let tab_button =
            |id: &'static str, label: String, button_tab: ThreadsTab, cx: &mut Context<Self>| {
                let chat = cx.weak_entity();
                Button::new(
                    id,
                    label,
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: if tab == button_tab {
                            Color::Primary.into()
                        } else {
                            Color::Neutral.into()
                        },
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    let _ = chat.update(cx, |chat, cx| chat.select_threads_tab(button_tab, cx));
                })
            };
        let active_button = tab_button(
            "threads-popover-active",
            t("chat:threads.active"),
            ThreadsTab::Active,
            cx,
        );
        let archived_button = tab_button(
            "threads-popover-archived",
            t("chat:threads.archived"),
            ThreadsTab::Archived,
            cx,
        );
        let close_outside = cx.weak_entity();
        let close_escape = cx.weak_entity();
        let create_chat = cx.weak_entity();
        let create_parent_id = channel_id.clone();
        let content = mutualzz_ui::paper(
            PaperProps {
                color: ColorValue::Theme(Color::Primary),
                variant: PaperVariant::Elevation,
                elevation: PANEL_ELEVATION,
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)),
                ..PaperProps::default()
            },
            cx,
        )
        .id("threads-popover")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .occlude()
        .flex_col()
        .w(px(width))
        .rounded(px(PANEL_RADIUS))
        .overflow_hidden()
        .on_mouse_down_out(move |_event, _window, cx| {
            let _ = close_outside.update(cx, |chat, cx| chat.close_threads_popover(cx));
        })
        .on_key_down(move |event: &gpui::KeyDownEvent, _window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                let _ = close_escape.update(cx, |chat, cx| chat.close_threads_popover(cx));
            }
        })
        .child(mutualzz_ui::occluder())
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(theme_spacing(1.0))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.75))
                .border_b_1()
                .border_color(rgba(HEADER_BORDER))
                .child(icon_slot(
                    HEADER_ICON_SIZE,
                    Icon::new(IconName::ChatsCircle).weight(Weight::Fill),
                ))
                .child(
                    div()
                        .flex_1()
                        .typography(TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .child(t("chat:threads.title")),
                )
                .child(
                    ButtonGroup::new(ButtonGroupProps::default())
                        .item(active_button)
                        .item(archived_button),
                )
                .when(can_create, |header| {
                    header.child(
                        Button::new(
                            "threads-popover-create",
                            t("chat:threads.create"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            let parent_id = create_parent_id.clone();
                            let _ = create_chat.update(cx, |chat, cx| {
                                chat.close_threads_popover(cx);
                                chat.show_create_thread(parent_id, None, window, cx);
                            });
                        }),
                    )
                }),
        )
        .child(body);
        let center = trigger.center().x;
        Some(
            deferred(
                anchored()
                    .position(point(
                        center - px(width / 2.0),
                        trigger.bottom() + px(PANEL_OFFSET),
                    ))
                    .snap_to_window()
                    .child(content),
            )
            .with_priority(POPOVER_PRIORITY)
            .into_any_element(),
        )
    }
}
