pub mod overlay_action_bar;
pub mod overlay_chat_panel;
pub mod overlay_draggable;
pub mod overlay_status_badge;
pub mod overlay_toast_card;
pub mod overlay_voice_widget;
pub mod types;

use gpui::{
    Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, Render, ScrollHandle,
    Window, div, prelude::*, px, rems, rgba,
};
use gpui_phosphor::IconName;
use mutualzz_ui::{ActiveTheme, InputState, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::contexts::app_theme::app_font_family;
use crate::main_process::overlay;
use crate::stores::app_store::AppStore;

use overlay_action_bar::overlay_action_bar;
use overlay_chat_panel::{OverlayChatPanelProps, overlay_chat_panel};
use overlay_draggable::{
    DraggableState, OverlayDraggableProps, SharedDraggableState, overlay_draggable,
};
use overlay_status_badge::overlay_status_badge;
use overlay_toast_card::overlay_toast_card;
use overlay_voice_widget::{OverlayVoiceDisplay, overlay_voice_widget};
use types::{OverlayAction, OverlayPosition, OverlayVoiceMembersFilter};

const VOICE_WIDGET_ID: &str = "voice";
const STATUS_WIDGET_ID: &str = "status";
const CHAT_WIDGET_ID: &str = "chat";
const TOASTS_WIDGET_ID: &str = "toasts";
const MAX_MESSAGE_LENGTH: usize = 2000;
const INTERACTIVE_BACKDROP: u32 = 0x00000099;
const TOAST_STACK_WIDTH_REMS: f32 = 20.0;

pub struct OverlayView {
    focus_handle: FocusHandle,
    voice_drag: SharedDraggableState,
    status_drag: SharedDraggableState,
    chat_drag: SharedDraggableState,
    toasts_drag: SharedDraggableState,
    chat_input: Entity<InputState>,
    chat_scroll: ScrollHandle,
    chat_scroll_key: Option<(String, String)>,
    chat_channel_id: Option<String>,
}

impl OverlayView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            voice_drag: DraggableState::shared(
                VOICE_WIDGET_ID,
                "chat:overlay.widgets.voice",
                OverlayPosition::new(0.0, 0.0),
                true,
                cx,
            ),
            status_drag: DraggableState::shared(
                STATUS_WIDGET_ID,
                "chat:overlay.widgets.status",
                OverlayPosition::new(0.5, 0.12),
                true,
                cx,
            ),
            chat_drag: DraggableState::shared(
                CHAT_WIDGET_ID,
                "chat:overlay.widgets.chat",
                OverlayPosition::new(0.0, 0.6),
                false,
                cx,
            ),
            toasts_drag: DraggableState::shared(
                TOASTS_WIDGET_ID,
                "chat:overlay.widgets.notifications",
                OverlayPosition::new(1.0, 0.0),
                true,
                cx,
            ),
            chat_input: cx.new(|cx| InputState::new(cx).with_max_length(MAX_MESSAGE_LENGTH - 1)),
            chat_scroll: ScrollHandle::new(),
            chat_scroll_key: None,
            chat_channel_id: None,
        }
    }

    fn send_chat(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "enter"
            || event.keystroke.modifiers.shift
            || !self.chat_input.focus_handle(cx).is_focused(window)
        {
            return;
        }
        let Some(channel_id) = self.chat_channel_id.clone() else {
            return;
        };
        let content = self.chat_input.read(cx).text().trim().to_string();
        if content.is_empty() || content.chars().count() >= MAX_MESSAGE_LENGTH {
            return;
        }
        cx.stop_propagation();
        self.chat_input
            .update(cx, |input, cx| input.clear(window, cx));
        overlay::run_action(
            OverlayAction::SendMessage {
                channel_id,
                content,
            },
            cx,
        );
    }

    fn sync_chat(
        &mut self,
        chat: &types::OverlayChatSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.chat_channel_id != chat.channel_id {
            self.chat_channel_id = chat.channel_id.clone();
            self.chat_input
                .update(cx, |input, cx| input.clear(window, cx));
        }
        self.chat_input.update(cx, |input, cx| {
            input.set_placeholder(Some(chat.placeholder.clone().into()), cx);
        });
        let scroll_key = chat
            .channel_id
            .clone()
            .zip(chat.messages.last().map(|message| message.id.clone()));
        if self.chat_scroll_key != scroll_key {
            self.chat_scroll_key = scroll_key;
            self.chat_scroll.scroll_to_bottom();
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
    }

    pub fn reset_positions(&mut self, cx: &mut Context<Self>) {
        for state in self.draggables() {
            state.borrow_mut().reset();
        }
        cx.notify();
    }

    fn draggables(&self) -> [&SharedDraggableState; 4] {
        [
            &self.voice_drag,
            &self.status_drag,
            &self.chat_drag,
            &self.toasts_drag,
        ]
    }
}

impl Render for OverlayView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let interactive = overlay::is_interactive(cx);
        let settings = cx.global::<AppStore>().overlay_settings.clone();
        let voice = overlay::voice(cx);
        let toasts = overlay::toasts(cx);
        let chat = overlay::chat_snapshot(cx);
        let rest = overlay::rest(cx);
        self.sync_chat(&chat, window, cx);

        let visible_members: Vec<_> = voice
            .members
            .iter()
            .filter(|member| {
                interactive
                    || settings.voice_members == OverlayVoiceMembersFilter::Everyone
                    || member.speaking
            })
            .collect();
        let voice_display = OverlayVoiceDisplay {
            names: settings.voice_names,
            avatar_size: settings.voice_avatar_size,
        };
        let in_call = !voice.members.is_empty();
        let show_status = in_call && voice.controls.has_status();

        let voice_widget = rest.as_ref().and_then(|rest| {
            overlay_draggable(
                &self.voice_drag,
                OverlayDraggableProps {
                    interactive,
                    is_empty: visible_members.is_empty(),
                    placeholder_icon: IconName::SpeakerHigh,
                },
                overlay_voice_widget(&visible_members, voice_display, interactive, rest, cx),
                cx,
            )
        });
        let status_widget = overlay_draggable(
            &self.status_drag,
            OverlayDraggableProps {
                interactive,
                is_empty: !show_status,
                placeholder_icon: IconName::MicrophoneSlash,
            },
            overlay_status_badge(voice.controls, cx),
            cx,
        );
        let chat_widget = match (rest.as_ref(), chat.channel_id.is_some()) {
            (Some(rest), true) => {
                let content = overlay_chat_panel(
                    OverlayChatPanelProps {
                        chat: &chat,
                        interactive,
                        input: &self.chat_input,
                        scroll_handle: &self.chat_scroll,
                        rest,
                    },
                    window,
                    cx,
                );
                overlay_draggable(
                    &self.chat_drag,
                    OverlayDraggableProps {
                        interactive,
                        is_empty: false,
                        placeholder_icon: IconName::ChatCircle,
                    },
                    content,
                    cx,
                )
            }
            _ => overlay_draggable(
                &self.chat_drag,
                OverlayDraggableProps {
                    interactive,
                    is_empty: true,
                    placeholder_icon: IconName::ChatCircle,
                },
                div().into_any_element(),
                cx,
            ),
        };
        let toasts_widget = rest.as_ref().and_then(|rest| {
            overlay_draggable(
                &self.toasts_drag,
                OverlayDraggableProps {
                    interactive,
                    is_empty: toasts.is_empty(),
                    placeholder_icon: IconName::Bell,
                },
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.0))
                    .w(rems(TOAST_STACK_WIDTH_REMS))
                    .children(
                        toasts
                            .iter()
                            .map(|toast| overlay_toast_card(toast, rest, cx)),
                    )
                    .into_any_element(),
                cx,
            )
        });

        div()
            .relative()
            .size_full()
            .track_focus(&self.focus_handle)
            .font_family(app_font_family(cx))
            .typography(TypographyLevel::BodyMd)
            .letter_spacing(px(0.0))
            .text_color(cx.theme().typography.colors.primary)
            .on_key_down(|event, _window, cx| {
                if event.keystroke.key == "escape" {
                    overlay::leave_interactive(cx);
                }
            })
            .capture_key_down(cx.listener(Self::send_chat))
            .on_mouse_move(
                cx.listener(|view, event: &gpui::MouseMoveEvent, _window, cx| {
                    let moved = view
                        .draggables()
                        .iter()
                        .any(|state| state.borrow_mut().drag_to(event.position));
                    if moved {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _event, _window, cx| {
                    let finished: Vec<_> = view
                        .draggables()
                        .iter()
                        .filter_map(|state| state.borrow_mut().finish_drag())
                        .collect();
                    if finished.is_empty() {
                        return;
                    }
                    cx.update_global::<AppStore, _>(|store, _cx| {
                        for (widget_id, position) in finished {
                            store.set_overlay_position(widget_id, position);
                        }
                    });
                    cx.notify();
                }),
            )
            .when(interactive, |root| {
                root.child(div().absolute().inset_0().bg(rgba(INTERACTIVE_BACKDROP)))
            })
            .when(interactive, |root| {
                root.child(overlay_action_bar(voice.controls, in_call, cx))
            })
            .children(voice_widget)
            .children(status_widget)
            .children(chat_widget)
            .children(toasts_widget)
    }
}
