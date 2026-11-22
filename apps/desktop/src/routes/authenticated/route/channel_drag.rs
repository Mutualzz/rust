use std::time::Instant;

use super::*;
use crate::components::channel::channel_list::ChannelListSortable;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};
use mutualzz_client::channel_order::{channel_order_updates, reorder_flat_channels};
use mutualzz_protocol::Channel;

const CHANNEL_DRAG_ACTIVATION_DISTANCE: f32 = 8.0;

pub(super) fn channel_sortable() -> SortableList {
    SortableList::new(SortableAxis::Vertical, CHANNEL_DRAG_ACTIVATION_DISTANCE)
}

impl ChatView {
    pub(super) fn channel_list_sortable(
        &self,
        keys: &[SharedString],
        cx: &Context<Self>,
    ) -> ChannelListSortable {
        let now = Instant::now();
        let mut layers: Vec<AnyElement> = self
            .channel_sortable
            .animation_frames(now)
            .into_iter()
            .collect();
        if self.channel_sortable.is_capturing() {
            let move_chat = cx.weak_entity();
            let up_chat = cx.weak_entity();
            layers.push(pointer_capture(
                move |position, _window, cx| {
                    let _ = move_chat.update(cx, |chat, cx| {
                        chat.channel_sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    let _ = up_chat.update(cx, |chat, cx| chat.end_channel_drag(cx));
                },
            ));
        }
        let begin_chat = cx.weak_entity();
        let click_chat = cx.weak_entity();
        ChannelListSortable {
            offsets: self
                .channel_sortable
                .offsets(keys, now)
                .into_iter()
                .map(|offset| offset.y)
                .collect(),
            dragging: self.channel_sortable.dragging_key().cloned(),
            measures: (0..keys.len())
                .map(|index| self.channel_sortable.measure(index, keys.len(), now))
                .collect(),
            layers,
            on_begin: Rc::new(move |channel_id, position, _window, cx| {
                let _ = begin_chat.update(cx, |chat, cx| {
                    chat.channel_drag_released = false;
                    chat.channel_sortable
                        .begin(SharedString::from(channel_id.to_owned()), position);
                    cx.notify();
                });
            }),
            suppress_click: Rc::new(move |cx| {
                click_chat.upgrade().is_some_and(|chat| {
                    let chat = chat.read(cx);
                    chat.channel_drag_released || chat.channel_sortable.dragging_key().is_some()
                })
            }),
        }
    }

    fn end_channel_drag(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let Section::Space(space_id) = self.selected_section.clone() else {
            let _ = self.channel_sortable.release(&[], now);
            cx.notify();
            return;
        };
        let was_dragging = self.channel_sortable.dragging_key().is_some();
        let collapsed = cx.global::<ChannelStore>().collapsed_categories(&space_id);
        let flat: Vec<Channel> = self
            .state
            .read(cx)
            .flattened_space_channels(&space_id, &collapsed)
            .into_iter()
            .cloned()
            .collect();
        let keys: Vec<SharedString> = flat
            .iter()
            .map(|channel| SharedString::from(channel.id.clone()))
            .collect();
        self.channel_drag_released = was_dragging;
        let Some(drop) = self.channel_sortable.release(&keys, now) else {
            cx.notify();
            return;
        };
        let channels: Vec<&Channel> = flat.iter().collect();
        let order = reorder_flat_channels(&channels, drop.old_index, drop.new_index);
        let new_keys: Vec<SharedString> = order
            .iter()
            .map(|channel| SharedString::from(channel.id.clone()))
            .collect();
        if drop.is_move() {
            let updates = channel_order_updates(&order);
            self.state.update(cx, |state, cx| {
                state.apply_channel_order(&updates);
                cx.notify();
            });
            let rest = self.rest.clone();
            Tokio::spawn_result(cx, async move {
                rest.reorder_channels(&space_id, &updates).await
            })
            .detach();
        }
        self.channel_sortable
            .settle_into(drop, &new_keys, DropAnimation::SlideIntoPlace, now);
        cx.notify();
    }
}
