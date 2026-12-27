use mutualzz_i18n::t;
use std::time::Instant;

use gpui::{
    AnyElement, App, Entity, HighlightStyle, MouseButton, Point, SharedString, StyledText, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::{ProfileBlock, ProfileBlockContent};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::profile_canvas::{
    ProfileBlockKind, is_profile_block_not_shown_on_desktop, is_profile_block_only_me,
};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing, with_alpha};

use crate::components::icon_button;
use crate::components::profile::editor::profile_editor_page::{ProfileEditorState, palette_icon};
use crate::components::profile::editor::utils::block_groups::{
    expand_selection_to_groups, grouped_block_ids,
};
use crate::components::profile::editor::utils::default_block::PALETTE_BLOCKS;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};

const PREVIEW_LENGTH: usize = 24;
const ROW_GAP: f32 = 1.5;
const ROW_PADDING_Y: f32 = 1.0;
const ROW_PADDING_X: f32 = 1.5;
const ROW_RADIUS: f32 = 8.0;
const SELECTED_ALPHA: u8 = 15;
const DRAGGING_OPACITY: f32 = 0.6;
const ONLY_ME_OPACITY: f32 = 0.45;
const GRIP_SIZE: f32 = 16.0;
const GRIP_OPACITY: f32 = 0.5;
const BLOCK_ICON_SIZE: f32 = 14.0;
const PREVIEW_FADE: f32 = 0.4;
const EMPTY_OPACITY: f32 = 0.6;
const DRAG_ACTIVATION_DISTANCE: f32 = 4.0;

pub fn layer_sortable() -> SortableList {
    SortableList::new(SortableAxis::Vertical, DRAG_ACTIVATION_DISTANCE)
}

fn layer_keys(layers: &[ProfileBlock]) -> Vec<SharedString> {
    layers
        .iter()
        .map(|block| SharedString::from(block.id.clone()))
        .collect()
}

fn block_preview(block: &ProfileBlock) -> Option<String> {
    let content = match &block.content {
        ProfileBlockContent::Text { content } | ProfileBlockContent::Quote { content, .. } => {
            content
        }
        _ => return None,
    };
    let preview = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if preview.is_empty() {
        return None;
    }
    if preview.encode_utf16().count() <= PREVIEW_LENGTH {
        return Some(preview);
    }
    let mut units = 0;
    let truncated: String = preview
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= PREVIEW_LENGTH
        })
        .collect();
    Some(format!("{truncated}…"))
}

fn is_only_me(block: &ProfileBlock) -> bool {
    is_profile_block_only_me(block.hidden, block.visibility.as_deref())
}

fn is_not_shown_on_desktop(block: &ProfileBlock) -> bool {
    is_profile_block_not_shown_on_desktop(
        block.hidden,
        block.visibility.as_deref(),
        block.hidden_on_desktop,
    )
}

fn layer_order(blocks: &[ProfileBlock]) -> Vec<ProfileBlock> {
    let mut layers = blocks.to_vec();
    layers.sort_by(|first, second| first.z_index.total_cmp(&second.z_index));
    layers.reverse();
    layers
}

pub fn reorder_layers(
    blocks: &[ProfileBlock],
    layers: &[ProfileBlock],
    old_index: usize,
    new_index: usize,
) -> Vec<ProfileBlock> {
    let mut reordered: Vec<&ProfileBlock> = layers.iter().collect();
    let moved = reordered.remove(old_index);
    reordered.insert(new_index, moved);
    let count = reordered.len();
    blocks
        .iter()
        .cloned()
        .map(|mut block| {
            if let Some(index) = reordered.iter().position(|layer| layer.id == block.id) {
                block.z_index = (count - 1 - index) as f64;
            }
            block
        })
        .collect()
}

impl ProfileEditorState {
    fn select_layer(&mut self, block_id: &str, additive: bool) {
        if !additive {
            self.selected_block_ids = vec![block_id.to_owned()];
            return;
        }
        if let Some(position) = self
            .selected_block_ids
            .iter()
            .position(|selected_id| selected_id == block_id)
        {
            self.selected_block_ids.remove(position);
        } else {
            self.selected_block_ids.push(block_id.to_owned());
        }
    }

    fn select_layer_group(&mut self, block_id: &str) {
        let blocks = self.current_blocks();
        self.selected_block_ids = expand_selection_to_groups(&[block_id.to_owned()], &blocks);
    }

    fn toggle_layer_locked(&mut self, block_id: &str, cx: &mut gpui::Context<Self>) {
        let block_id = block_id.to_owned();
        self.set_blocks(cx, |blocks| {
            blocks
                .iter()
                .cloned()
                .map(|mut block| {
                    if block.id == block_id {
                        block.locked = Some(block.locked != Some(true));
                    }
                    block
                })
                .collect()
        });
    }

    fn toggle_layer_hidden(&mut self, block_id: &str, cx: &mut gpui::Context<Self>) {
        let block_id = block_id.to_owned();
        self.set_blocks(cx, |blocks| {
            blocks
                .iter()
                .cloned()
                .map(|mut block| {
                    if block.id == block_id {
                        let only_me = is_only_me(&block);
                        block.hidden = None;
                        block.visibility = (!only_me).then(|| "nobody".to_owned());
                    }
                    block
                })
                .collect()
        });
    }

    fn layer_drag_end(&mut self, cx: &mut gpui::Context<Self>) {
        let now = Instant::now();
        let blocks = self.current_blocks();
        let layers = layer_order(&blocks);
        let Some(drop) = self.layer_sortable.release(&layer_keys(&layers), now) else {
            return;
        };
        let moved = drop.is_move();
        if moved {
            let (old_index, new_index) = (drop.old_index, drop.new_index);
            self.set_blocks(cx, |blocks| {
                reorder_layers(blocks, &layers, old_index, new_index)
            });
        }
        self.layer_sortable
            .settle(drop, moved, DropAnimation::SlideIntoPlace, now);
    }
}

fn layer_icon_button(
    id: SharedString,
    label: &str,
    icon: Icon,
    on_click: impl Fn(&mut App) + 'static,
    cx: &App,
) -> AnyElement {
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        crate::components::tooltip::props(label),
    )
    .child(
        IconButton::new(
            id,
            icon,
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Plain,
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(label.to_owned())
        .on_click(move |_event, _window, cx| {
            cx.stop_propagation();
            on_click(cx);
        }),
    )
    .into_any_element()
}

pub fn profile_layers_panel(state: &Entity<ProfileEditorState>, cx: &App) -> AnyElement {
    let snapshot = state.read(cx);
    let blocks = snapshot.current_blocks();
    let layers = layer_order(&blocks);
    if layers.is_empty() {
        return div()
            .typography(TypographyLevel::BodySm)
            .opacity(EMPTY_OPACITY)
            .child(t("settings:profile.inspector.layers.empty"))
            .into_any_element();
    }
    let theme = cx.theme();
    let grouped = grouped_block_ids(&blocks);
    let now = Instant::now();
    let keys = layer_keys(&layers);
    let offsets = snapshot.layer_sortable.offsets(&keys, now);
    let dragging_id = snapshot.layer_sortable.dragging_key().cloned();
    let capturing = snapshot.layer_sortable.is_capturing();
    let frames = snapshot.layer_sortable.animation_frames(now);
    let layer_count = layers.len();
    let selected_background = with_alpha(theme.colors.primary, SELECTED_ALPHA);
    let primary_text = theme.typography.colors.primary;

    let rows: Vec<AnyElement> = layers
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let selected = snapshot.selected_block_ids.contains(&block.id);
            let dragging = dragging_id.as_deref() == Some(block.id.as_str());
            let measure = snapshot.layer_sortable.measure(index, layer_count, now);
            let only_me = is_only_me(block);
            let not_shown_on_desktop = is_not_shown_on_desktop(block);
            let kind = ProfileBlockKind::from_type_name(block.content.type_name());
            let label = PALETTE_BLOCKS
                .iter()
                .find(|(palette_kind, _)| Some(*palette_kind) == kind)
                .map_or_else(
                    || block.content.type_name().to_owned(),
                    |(_, label)| t(label),
                );
            let preview = block_preview(block);
            let text = match &preview {
                Some(preview) => format!("{label} · {preview}"),
                None => label.to_owned(),
            };
            let preview_start = label.len();
            let highlights = preview.as_ref().map(|_| {
                (
                    preview_start..text.len(),
                    HighlightStyle {
                        fade_out: Some(PREVIEW_FADE),
                        ..HighlightStyle::default()
                    },
                )
            });
            let offset = offsets.get(index).copied().unwrap_or(Point::default());
            let select_state = state.clone();
            let grip_state = state.clone();
            let group_state = state.clone();
            let lock_state = state.clone();
            let hide_state = state.clone();
            let select_id = block.id.clone();
            let grip_id = block.id.clone();
            let group_id = block.id.clone();
            let lock_id = block.id.clone();
            let hide_id = block.id.clone();
            let locked = block.locked == Some(true);
            div()
                .id(SharedString::from(format!("profile-layer-{}", block.id)))
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(ROW_GAP))
                .py(theme_spacing(ROW_PADDING_Y))
                .px(theme_spacing(ROW_PADDING_X))
                .rounded(px(ROW_RADIUS))
                .cursor_pointer()
                .user_select_none()
                .relative()
                .top(offset.y)
                .opacity(if dragging {
                    DRAGGING_OPACITY
                } else if not_shown_on_desktop {
                    ONLY_ME_OPACITY
                } else {
                    1.0
                })
                .when(selected, |row| row.bg(selected_background))
                .on_click(move |event, _window, cx| {
                    let additive = event.modifiers().shift;
                    select_state.update(cx, |state, cx| {
                        state.select_layer(&select_id, additive);
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "profile-layer-grip-{}",
                            block.id
                        )))
                        .flex()
                        .cursor_grab()
                        .opacity(GRIP_OPACITY)
                        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                            cx.stop_propagation();
                            let position = event.position;
                            grip_state.update(cx, |state, cx| {
                                state
                                    .layer_sortable
                                    .begin(SharedString::from(grip_id.clone()), position);
                                cx.notify();
                            });
                        })
                        .on_click(|_event, _window, cx| cx.stop_propagation())
                        .child(
                            Icon::new(IconName::DotsSixVertical)
                                .size(px(GRIP_SIZE))
                                .color(primary_text),
                        ),
                )
                .child(div().flex().children(kind.map(|kind| {
                    Icon::new(palette_icon(kind))
                        .size(px(BLOCK_ICON_SIZE))
                        .color(primary_text)
                })))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(StyledText::new(text).with_highlights(highlights)),
                )
                .when(grouped.contains(&block.id), |row| {
                    row.child(layer_icon_button(
                        SharedString::from(format!("profile-layer-group-{}", block.id)),
                        &t("settings:profile.inspector.layers.selectGroup"),
                        Icon::new(IconName::BoundingBox).weight(Weight::Bold),
                        move |cx| {
                            group_state.update(cx, |state, cx| {
                                state.select_layer_group(&group_id);
                                cx.notify();
                            });
                        },
                        cx,
                    ))
                })
                .child(layer_icon_button(
                    SharedString::from(format!("profile-layer-lock-{}", block.id)),
                    &if locked {
                        t("settings:profile.inspector.layers.unlock")
                    } else {
                        t("settings:profile.inspector.layers.lock")
                    },
                    if locked {
                        Icon::new(IconName::LockSimple).weight(Weight::Fill)
                    } else {
                        Icon::new(IconName::LockSimpleOpen)
                    },
                    move |cx| {
                        lock_state.update(cx, |state, cx| state.toggle_layer_locked(&lock_id, cx));
                    },
                    cx,
                ))
                .child(layer_icon_button(
                    SharedString::from(format!("profile-layer-visibility-{}", block.id)),
                    &if only_me {
                        t("settings:profile.inspector.layers.show")
                    } else {
                        t("settings:profile.inspector.layers.hide")
                    },
                    Icon::new(if only_me {
                        IconName::EyeSlash
                    } else {
                        IconName::Eye
                    }),
                    move |cx| {
                        hide_state.update(cx, |state, cx| state.toggle_layer_hidden(&hide_id, cx));
                    },
                    cx,
                ))
                .child(measure)
                .into_any_element()
        })
        .collect();

    let move_state = state.clone();
    let up_state = state.clone();
    div()
        .relative()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(mutualzz_ui_core::theme_spacing(0.25))
                .children(rows),
        )
        .children(frames)
        .when(capturing, |panel| {
            panel.child(pointer_capture(
                move |position, _window, cx| {
                    move_state.update(cx, |state, cx| {
                        state.layer_sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    up_state.update(cx, |state, cx| {
                        state.layer_drag_end(cx);
                        cx.notify();
                    });
                },
            ))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str, z_index: f64, content: &str) -> ProfileBlock {
        serde_json::from_value(serde_json::json!({
            "id": id, "type": "text", "content": content,
            "x": 0, "y": 0, "width": 20, "height": 5, "zIndex": z_index
        }))
        .unwrap()
    }

    #[test]
    fn previews_collapse_whitespace_and_truncate() {
        assert_eq!(
            block_preview(&block("a", 1.0, "  hello \n  world ")).as_deref(),
            Some("hello world")
        );
        assert_eq!(
            block_preview(&block("a", 1.0, "abcdefghijklmnopqrstuvwxyz")).as_deref(),
            Some("abcdefghijklmnopqrstuvwx…")
        );
        assert_eq!(block_preview(&block("a", 1.0, "   ")), None);
    }

    #[test]
    fn reordering_assigns_z_indexes_top_first() {
        let blocks = vec![
            block("a", 1.0, ""),
            block("b", 2.0, ""),
            block("c", 3.0, ""),
        ];
        let layers = layer_order(&blocks);
        let reordered = reorder_layers(&blocks, &layers, 2, 0);
        let z_of = |id: &str| {
            reordered
                .iter()
                .find(|block| block.id == id)
                .map(|block| block.z_index)
        };
        assert_eq!(z_of("a"), Some(2.0));
        assert_eq!(z_of("c"), Some(1.0));
        assert_eq!(z_of("b"), Some(0.0));
    }
}
