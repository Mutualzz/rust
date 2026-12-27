use mutualzz_protocol::ChannelType;

use super::*;
use crate::components::channel::channel_list_item::ChannelListEntry;
use crate::components::sortable::pointer_capture;
use crate::components::voice::member_drag::{
    ChannelListVoiceDrag, VoiceDropRow, VoiceMemberOverlay,
};

impl ChatView {
    fn voice_drop_channel(&self, cx: &App) -> Option<String> {
        let drag = self.voice_member_drag.as_ref()?;
        let Section::Space(space_id) = &self.selected_section else {
            return None;
        };
        let collapsed = cx.global::<ChannelStore>().collapsed_categories(space_id);
        let bounds = self.channel_row_bounds.borrow();
        let rows: Vec<VoiceDropRow> = self
            .state
            .read(cx)
            .channel_list_channels(space_id, &collapsed, self.selected_channel_id.as_deref())
            .into_iter()
            .filter_map(|channel| {
                Some(VoiceDropRow {
                    channel_id: &channel.id,
                    is_voice: channel.channel_type == ChannelType::Voice,
                    bounds: *bounds.get(&channel.id)?,
                })
            })
            .collect();
        drag.drop_channel(&rows).map(str::to_owned)
    }

    pub(super) fn channel_list_voice_drag(
        &self,
        entries: &[ChannelListEntry],
        cx: &Context<Self>,
    ) -> ChannelListVoiceDrag {
        let begin_chat = cx.weak_entity();
        let active = self
            .voice_member_drag
            .as_ref()
            .filter(|drag| drag.is_active());
        ChannelListVoiceDrag {
            on_begin: Rc::new(move |drag, _window, cx| {
                let _ = begin_chat.update(cx, |chat, cx| {
                    chat.voice_member_drag = Some(drag);
                    cx.notify();
                });
            }),
            dragging_user_id: active.map(|drag| drag.user_id.clone()),
            over_channel_id: active.and_then(|_drag| self.voice_drop_channel(cx)),
            overlay: active.and_then(|drag| {
                let member = entries
                    .iter()
                    .flat_map(|entry| &entry.voice_members)
                    .find(|member| member.state.user_id == drag.user_id)?;
                Some(VoiceMemberOverlay {
                    member: member.clone(),
                    bounds: drag.overlay_bounds(),
                })
            }),
            row_bounds: self.channel_row_bounds.clone(),
            capture: self.voice_member_drag.is_some().then(|| {
                let move_chat = cx.weak_entity();
                let up_chat = cx.weak_entity();
                pointer_capture(
                    move |position, _window, cx| {
                        let _ = move_chat.update(cx, |chat, cx| {
                            if let Some(drag) = chat.voice_member_drag.as_mut() {
                                drag.move_to(position);
                            }
                            cx.notify();
                        });
                    },
                    move |_window, cx| {
                        let _ = up_chat.update(cx, |chat, cx| chat.end_voice_member_drag(cx));
                    },
                )
            }),
        }
    }

    fn end_voice_member_drag(&mut self, cx: &mut Context<Self>) {
        let target = self.voice_drop_channel(cx);
        let drag = self.voice_member_drag.take();
        cx.notify();
        let (Some(drag), Some(channel_id)) = (drag, target) else {
            return;
        };
        let Section::Space(space_id) = self.selected_section.clone() else {
            return;
        };
        if channel_id == drag.channel_id {
            return;
        }
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_member_voice(
                &space_id,
                &drag.user_id,
                &serde_json::json!({ "channelId": channel_id }),
            )
            .await
        });
        cx.spawn(async move |chat, cx| {
            if let Err(error) = request.await {
                let _ = chat.update(cx, |_chat, cx| {
                    crate::components::toast::show_error(
                        mutualzz_client::format_rest_error(
                            &error,
                            &t("space:channels.failedMoveMember"),
                        ),
                        cx,
                    );
                });
            }
        })
        .detach();
    }
}
