use std::time::Instant;

use mutualzz_client::member_access::MEMBER_SWEEP_INTERVAL;

use super::*;

impl ChatView {
    pub(super) fn start_member_sweep(&mut self, cx: &mut Context<Self>) {
        self.member_sweep_task = Some(cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor().timer(MEMBER_SWEEP_INTERVAL).await;
                if chat.update(cx, |chat, cx| chat.sweep_members(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    pub(super) fn stop_member_sweep(&mut self) {
        self.member_sweep_task = None;
    }

    fn sweep_members(&mut self, cx: &mut Context<Self>) {
        let mut authors_by_channel: Vec<(String, Vec<String>)> =
            crate::stores::message_store::author_ids_by_channel(cx);
        for pane in self.message_pane.iter().chain(self.thread_pane.iter()) {
            let pane = pane.read(cx);
            authors_by_channel.push((pane.channel_id().to_owned(), pane.author_ids()));
        }
        let now = Instant::now();
        self.state.update(cx, |state, _cx| {
            let space_ids: Vec<String> =
                state.spaces.iter().map(|space| space.id.clone()).collect();
            for space_id in space_ids {
                let mut keep_user_ids = state.member_sweep_keep_ids(&space_id);
                for (channel_id, author_ids) in &authors_by_channel {
                    let in_space = state.channels.get(channel_id).is_some_and(|channel| {
                        channel.space_id.as_deref() == Some(space_id.as_str())
                    });
                    if in_space {
                        keep_user_ids.extend(author_ids.iter().cloned());
                    }
                }
                state.sweep_space_members(&space_id, &keep_user_ids, now);
            }
        });
        crate::stores::member_search::prune_expired(cx);
    }
}
