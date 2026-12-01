use std::time::Instant;

use super::*;
use crate::components::channel::channel_list::ChannelListSortable;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};

const SPACE_DRAG_ACTIVATION_DISTANCE: f32 = 8.0;

pub(super) fn space_sortable() -> SortableList {
    SortableList::new(SortableAxis::Free, SPACE_DRAG_ACTIVATION_DISTANCE)
}

impl ChatView {
    fn space_keys(&self, cx: &App) -> Vec<SharedString> {
        self.state
            .read(cx)
            .positioned_spaces()
            .into_iter()
            .map(|space| SharedString::from(space.id.clone()))
            .collect()
    }

    pub(super) fn spaces_sidebar_sortable(&self, cx: &Context<Self>) -> ChannelListSortable {
        let now = Instant::now();
        let keys = self.space_keys(cx);
        let mut layers: Vec<AnyElement> = self
            .space_sortable
            .animation_frames(now)
            .into_iter()
            .collect();
        if self.space_sortable.is_capturing() && !self.space_sortable.is_keyboard_dragging() {
            let move_chat = cx.weak_entity();
            let up_chat = cx.weak_entity();
            layers.push(pointer_capture(
                move |position, _window, cx| {
                    let _ = move_chat.update(cx, |chat, cx| {
                        chat.space_sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    let _ = up_chat.update(cx, |chat, cx| chat.end_space_drag(cx));
                },
            ));
        }
        let begin_chat = cx.weak_entity();
        let click_chat = cx.weak_entity();
        ChannelListSortable {
            offsets: self.space_sortable.offsets(&keys, now),
            dragging: self.space_sortable.dragging_key().cloned(),
            measures: (0..keys.len())
                .map(|index| self.space_sortable.measure(index, keys.len(), now))
                .collect(),
            layers,
            on_begin: Rc::new(move |space_id, position, _window, cx| {
                let _ = begin_chat.update(cx, |chat, cx| {
                    chat.space_drag_released = false;
                    chat.space_sortable
                        .begin(SharedString::from(space_id.to_owned()), position);
                    cx.notify();
                });
            }),
            suppress_click: Rc::new(move |cx| {
                click_chat.upgrade().is_some_and(|chat| {
                    let chat = chat.read(cx);
                    chat.space_drag_released || chat.space_sortable.dragging_key().is_some()
                })
            }),
        }
    }

    pub(super) fn spaces_sidebar_key_handler(
        &self,
        cx: &Context<Self>,
    ) -> crate::components::space::spaces_sidebar::SpaceKeyHandler {
        let chat = cx.weak_entity();
        Rc::new(move |space_id, key, cx| {
            chat.update(cx, |chat, cx| chat.sort_space_by_key(space_id, key, cx))
                .unwrap_or(false)
        })
    }

    fn sort_space_by_key(&mut self, space_id: &str, key: &str, cx: &mut Context<Self>) -> bool {
        let keys = self.space_keys(cx);
        if !self.space_sortable.is_keyboard_dragging() {
            if !matches!(key, "enter" | "space") {
                return false;
            }
            self.space_sortable
                .begin_keyboard(SharedString::from(space_id.to_owned()), &keys);
            cx.notify();
            return true;
        }
        match key {
            "down" => self.space_sortable.step_keyboard(true, &keys),
            "up" => self.space_sortable.step_keyboard(false, &keys),
            "enter" | "space" | "tab" => self.end_space_drag(cx),
            "escape" => self.space_sortable.cancel(),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn end_space_drag(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let keys = self.space_keys(cx);
        self.space_drag_released = self.space_sortable.dragging_key().is_some()
            && !self.space_sortable.is_keyboard_dragging();
        cx.notify();
        let Some(drop) = self.space_sortable.release(&keys, now) else {
            return;
        };
        let moved = self.state.update(cx, |state, cx| {
            let order = state.move_space(drop.old_index, drop.new_index);
            cx.notify();
            order
        });
        let has_moved = moved.is_some();
        if let Some(space_ids) = moved {
            self.save_settings(serde_json::json!({ "spacePositions": space_ids }), cx);
        }
        self.space_sortable
            .settle(drop, has_moved, DropAnimation::SlideIntoPlace, now);
    }
}
