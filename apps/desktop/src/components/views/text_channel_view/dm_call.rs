use std::rc::Rc;

use gpui::Context;
use mutualzz_client::voice::VoiceConnectionStatus;

use super::MessagePane;
use crate::components::call::stage::CallStageData;
use crate::components::dm_channel::dm_channel_header::DmCallHeader;

impl MessagePane {
    pub(super) fn dm_call_parts(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (DmCallHeader, Option<CallStageData>) {
        let channel_id = self.channel_id.clone();
        let state = self.client_state.read(cx);
        let self_id = state.current_user.as_ref().map(|user| user.id.clone());
        let call_active = state.calls.is_active(&channel_id);
        let in_this_call = state.voice.current_channel_id() == Some(channel_id.as_str())
            && state.voice.status != VoiceConnectionStatus::Idle;
        let ringing_for_me = self_id
            .as_deref()
            .is_some_and(|self_id| state.calls.is_ringing_for_me(&channel_id, self_id));
        let outgoing = self_id
            .as_deref()
            .is_some_and(|self_id| state.calls.is_outgoing(&channel_id, self_id));
        let participant_count = state.voice_states.by_channel(&channel_id).len();

        if call_active != self.dm_call_active {
            self.dm_call_active = call_active;
            if call_active {
                self.dm_call_expanded = true;
            }
        }

        let chat = self.chat_view.clone();
        let header_toggle = cx.weak_entity();
        let header_chat = chat.clone();
        let header_channel = channel_id.clone();
        let header = DmCallHeader {
            call_active,
            in_this_call,
            ringing_for_me,
            outgoing,
            participant_count,
            expanded: self.dm_call_expanded,
            on_toggle_expanded: Rc::new(move |_window, cx| {
                let _ = header_toggle.update(cx, |pane, cx| {
                    pane.dm_call_expanded = !pane.dm_call_expanded;
                    cx.notify();
                });
            }),
            on_call: Rc::new(move |silent, _window, cx| {
                if in_this_call {
                    return;
                }
                let _ = header_chat.update(cx, |chat, cx| {
                    if ringing_for_me {
                        chat.accept_call(&header_channel, cx);
                    } else if call_active {
                        chat.join_voice(None, header_channel.clone(), cx);
                    } else {
                        chat.start_dm_call(&header_channel, silent, cx);
                    }
                });
            }),
        };
        let stage = (call_active && self.dm_call_expanded)
            .then(|| chat.upgrade())
            .flatten()
            .map(|chat_view| chat_view.read(cx).call_stage_data(&channel_id, chat, cx));
        (header, stage)
    }
}
