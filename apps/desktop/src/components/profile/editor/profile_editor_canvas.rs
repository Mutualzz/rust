use mutualzz_i18n::t;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, CursorStyle, DispatchPhase, Entity, FontWeight, MouseButton,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window, div, fill, hsla, point,
    prelude::*, px, rgb, size,
};
use mutualzz_protocol::ProfileBlock;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::profile_canvas::{
    BlockRect, CanvasRect, PROFILE_CANVAS_REF_WIDTH, PROFILE_FOLD_UNITS, PixelRect,
    ProfileBlockKind, clamp_block, clamp_pixel_rect, is_profile_block_not_shown_on_desktop,
    percent_to_pixels, pixels_to_percent, profile_block_rotation, rotated_bounds,
    snap_rect_to_grid,
};
use mutualzz_ui_core::with_alpha;

use crate::components::profile::editor::profile_block_context_menu::{
    BlockMenuProps, profile_block_context_menu, profile_block_menu_elevation,
};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::utils::block_groups::{
    can_group_selection, can_ungroup_selection, expand_selection_to_groups,
};
use crate::components::profile::editor::utils::snap_guides::{
    GuideAxis, SnapGuide, bounding_rect, clamp_rect_position, rects_intersect, snap_rect_to_guides,
    snap_resize_to_guides,
};
use crate::components::profile::viewer::profile_block_renderer::BlockEditing;
use crate::components::profile::viewer::profile_viewer_page::{CanvasGeometry, EditorCanvas};

const BLOCK_DRAG_THRESHOLD: f64 = 4.0;
const SNAP_GUIDE_THRESHOLD: f64 = 6.0;
const HANDLES: [&str; 8] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const HANDLE_SIZE: f32 = 10.0;
const HANDLE_BORDER: f32 = 2.0;
const HANDLE_ACCENT: u32 = 0x6366f1;
const GRID_LINE_ALPHA: f32 = 0.07;
const MARQUEE_FILL_ALPHA: u8 = 12;
const FOLD_LINE_ALPHA: u8 = 40;
const FOLD_LINE_WIDTH: f32 = 1.5;
const FOLD_LABEL_SURFACE_ALPHA: u8 = 85;
const FOLD_LABEL_OPACITY: f32 = 0.75;
const FOLD_LABEL_SIZE: f32 = 11.0;

pub struct DragState {
    block_id: String,
    resize_handle: Option<&'static str>,
    start: Point<Pixels>,
    origin: ProfileBlock,
    group_origins: Vec<ProfileBlock>,
    active: bool,
}

pub struct MarqueeState {
    origin: (f64, f64),
    base_selection: Vec<String>,
    additive: bool,
    active: bool,
}

#[derive(Default)]
pub struct CanvasInteraction {
    pub display_blocks: Option<Vec<ProfileBlock>>,
    drag: Option<DragState>,
    marquee: Option<MarqueeState>,
    marquee_rect: Option<PixelRect>,
    guides: Vec<SnapGuide>,
    geometry: Option<CanvasGeometry>,
    origin: Option<Point<Pixels>>,
}

impl CanvasInteraction {
    fn is_capturing(&self) -> bool {
        self.drag.is_some() || self.marquee.is_some()
    }
}

fn block_kind(block: &ProfileBlock) -> Option<ProfileBlockKind> {
    ProfileBlockKind::from_type_name(block.content.type_name())
}

fn block_rect(block: &ProfileBlock) -> BlockRect {
    BlockRect {
        x: block.x,
        y: block.y,
        width: block.width,
        height: block.height,
    }
}

fn block_bounds(block: &ProfileBlock, canvas: CanvasRect) -> PixelRect {
    let rotation = block_kind(block)
        .map(|kind| profile_block_rotation(kind, block.rotation))
        .unwrap_or(0.0);
    rotated_bounds(percent_to_pixels(block_rect(block), canvas), rotation)
}

impl ProfileEditorState {
    pub(crate) fn is_manipulating_block(&self) -> bool {
        self.canvas.drag.as_ref().is_some_and(|drag| drag.active)
    }

    pub(crate) fn current_blocks(&self) -> Vec<ProfileBlock> {
        self.canvas
            .display_blocks
            .clone()
            .or_else(|| self.draft().map(|draft| draft.blocks.clone()))
            .unwrap_or_default()
    }

    pub(crate) fn canvas_point(&self, position: Point<Pixels>) -> Option<(f64, f64)> {
        let origin = self.canvas.origin?;
        let scale = f64::from(self.canvas.geometry?.scale);
        Some((
            f64::from(f32::from(position.x - origin.x)) / scale,
            f64::from(f32::from(position.y - origin.y)) / scale,
        ))
    }

    fn other_block_rects(
        &self,
        blocks: &[ProfileBlock],
        excluded: &[String],
        canvas: CanvasRect,
    ) -> Vec<PixelRect> {
        blocks
            .iter()
            .filter(|block| {
                !is_profile_block_not_shown_on_desktop(
                    block.hidden,
                    block.visibility.as_deref(),
                    block.hidden_on_desktop,
                ) && !excluded.contains(&block.id)
            })
            .map(|block| block_bounds(block, canvas))
            .collect()
    }

    fn apply_patches(&mut self, patches: Vec<(String, BlockRect)>) {
        let snap = self.snap_to_grid.then_some(self.grid_step);
        let Some(blocks) = self.canvas.display_blocks.as_mut() else {
            return;
        };
        for block in blocks.iter_mut() {
            let Some((_id, patch)) = patches.iter().find(|(id, _patch)| *id == block.id) else {
                continue;
            };
            let Some(kind) = block_kind(block) else {
                continue;
            };
            let merged = match snap {
                Some(step) => snap_rect_to_grid(*patch, step),
                None => *patch,
            };
            let clamped = clamp_block(kind, merged);
            block.x = clamped.x;
            block.y = clamped.y;
            block.width = clamped.width;
            block.height = clamped.height;
        }
    }

    pub(crate) fn block_mouse_down(
        &mut self,
        block_id: &str,
        position: Point<Pixels>,
        shift: bool,
    ) {
        let blocks = self.current_blocks();
        let selected = self.selected_block_ids.iter().any(|id| id == block_id);
        let members = expand_selection_to_groups(&[block_id.to_owned()], &blocks);
        if shift {
            if selected {
                self.selected_block_ids.retain(|id| !members.contains(id));
            } else {
                for member in members {
                    if !self.selected_block_ids.contains(&member) {
                        self.selected_block_ids.push(member);
                    }
                }
            }
            return;
        }
        if !selected {
            self.selected_block_ids = members;
        }
        self.start_drag(block_id, None, position);
    }

    pub(crate) fn start_drag(
        &mut self,
        block_id: &str,
        resize_handle: Option<&'static str>,
        position: Point<Pixels>,
    ) {
        let blocks = self.current_blocks();
        let Some(block) = blocks.iter().find(|block| block.id == block_id) else {
            return;
        };
        if block.locked == Some(true) {
            return;
        }
        let group_ids = if resize_handle.is_some() {
            vec![block_id.to_owned()]
        } else if self.selected_block_ids.iter().any(|id| id == block_id) {
            self.selected_block_ids.clone()
        } else {
            expand_selection_to_groups(&[block_id.to_owned()], &blocks)
        };
        let resizing = resize_handle.is_some();
        self.canvas.drag = Some(DragState {
            block_id: block_id.to_owned(),
            resize_handle,
            start: position,
            origin: block.clone(),
            group_origins: blocks
                .iter()
                .filter(|item| group_ids.contains(&item.id) && item.locked != Some(true))
                .cloned()
                .collect(),
            active: resizing,
        });
        if resizing {
            self.canvas.display_blocks = Some(blocks);
        }
    }

    fn drag_move(&mut self, position: Point<Pixels>, alt: bool) {
        let Some(geometry) = self.canvas.geometry else {
            return;
        };
        let canvas = geometry.canvas_rect;
        let scale = f64::from(geometry.scale);
        let blocks = self.current_blocks();
        let Some(drag) = self.canvas.drag.as_mut() else {
            return;
        };
        let delta_x = f64::from(f32::from(position.x - drag.start.x));
        let delta_y = f64::from(f32::from(position.y - drag.start.y));
        if !drag.active {
            if delta_x.hypot(delta_y) < BLOCK_DRAG_THRESHOLD {
                return;
            }
            drag.active = true;
            self.canvas.display_blocks = Some(blocks.clone());
        }
        let Some(drag) = self.canvas.drag.as_ref() else {
            return;
        };
        let offset_x = delta_x / scale;
        let offset_y = delta_y / scale;
        let use_guides = !self.snap_to_grid && !alt;
        match drag.resize_handle {
            None => {
                let group_ids: Vec<String> = drag
                    .group_origins
                    .iter()
                    .map(|item| item.id.clone())
                    .collect();
                let origin_rects: Vec<PixelRect> = drag
                    .group_origins
                    .iter()
                    .map(|item| percent_to_pixels(block_rect(item), canvas))
                    .collect();
                let origin_bounds = bounding_rect(
                    &drag
                        .group_origins
                        .iter()
                        .map(|item| block_bounds(item, canvas))
                        .collect::<Vec<_>>(),
                );
                let moved = PixelRect {
                    left: origin_bounds.left + offset_x,
                    top: origin_bounds.top + offset_y,
                    ..origin_bounds
                };
                let snapped = if use_guides {
                    let others = self.other_block_rects(&blocks, &group_ids, canvas);
                    snap_rect_to_guides(moved, &others, canvas, SNAP_GUIDE_THRESHOLD / scale)
                } else {
                    crate::components::profile::editor::utils::snap_guides::SnapResult {
                        rect: moved,
                        guides: Vec::new(),
                    }
                };
                let final_bounds = clamp_rect_position(snapped.rect, canvas);
                let shift_x = final_bounds.left - origin_bounds.left;
                let shift_y = final_bounds.top - origin_bounds.top;
                let patches = drag
                    .group_origins
                    .iter()
                    .zip(origin_rects)
                    .map(|(item, rect)| {
                        (
                            item.id.clone(),
                            pixels_to_percent(
                                PixelRect {
                                    left: rect.left + shift_x,
                                    top: rect.top + shift_y,
                                    ..rect
                                },
                                canvas,
                                block_kind(item),
                            ),
                        )
                    })
                    .collect();
                self.canvas.guides = snapped.guides;
                self.apply_patches(patches);
            }
            Some(handle) => {
                let origin_rect = percent_to_pixels(block_rect(&drag.origin), canvas);
                let kind = block_kind(&drag.origin);
                let block_id = drag.block_id.clone();
                let PixelRect {
                    mut left,
                    mut top,
                    mut width,
                    mut height,
                } = origin_rect;
                if handle.contains('w') {
                    left += offset_x;
                    width -= offset_x;
                }
                if handle.contains('e') {
                    width += offset_x;
                }
                if handle.contains('n') {
                    top += offset_y;
                    height -= offset_y;
                }
                if handle.contains('s') {
                    height += offset_y;
                }
                let resized = PixelRect {
                    left,
                    top,
                    width,
                    height,
                };
                let snapped = if use_guides {
                    let others =
                        self.other_block_rects(&blocks, std::slice::from_ref(&block_id), canvas);
                    snap_resize_to_guides(
                        resized,
                        handle,
                        &others,
                        canvas,
                        SNAP_GUIDE_THRESHOLD / scale,
                    )
                } else {
                    crate::components::profile::editor::utils::snap_guides::SnapResult {
                        rect: resized,
                        guides: Vec::new(),
                    }
                };
                let patch =
                    pixels_to_percent(clamp_pixel_rect(snapped.rect, canvas, kind), canvas, kind);
                self.canvas.guides = snapped.guides;
                self.apply_patches(vec![(block_id, patch)]);
            }
        }
    }

    fn drag_end(&mut self) {
        let Some(drag) = self.canvas.drag.take() else {
            return;
        };
        if drag.active {
            if let Some(blocks) = self.canvas.display_blocks.take() {
                self.history
                    .update(Instant::now(), |draft| draft.blocks = blocks);
            }
        } else if drag.resize_handle.is_none() && drag.group_origins.len() > 1 {
            let blocks = self.current_blocks();
            self.selected_block_ids = expand_selection_to_groups(&[drag.block_id], &blocks);
        }
        self.canvas.display_blocks = None;
        self.canvas.guides.clear();
    }

    fn marquee_down(&mut self, position: Point<Pixels>, shift: bool) {
        let Some(origin) = self.canvas_point(position) else {
            return;
        };
        self.canvas.marquee = Some(MarqueeState {
            origin,
            base_selection: if shift {
                self.selected_block_ids.clone()
            } else {
                Vec::new()
            },
            additive: shift,
            active: false,
        });
    }

    fn marquee_move(&mut self, position: Point<Pixels>) {
        let Some(point) = self.canvas_point(position) else {
            return;
        };
        let Some(geometry) = self.canvas.geometry else {
            return;
        };
        let blocks = self.current_blocks();
        let Some(marquee) = self.canvas.marquee.as_mut() else {
            return;
        };
        let rect = PixelRect {
            left: marquee.origin.0.min(point.0),
            top: marquee.origin.1.min(point.1),
            width: (point.0 - marquee.origin.0).abs(),
            height: (point.1 - marquee.origin.1).abs(),
        };
        if !marquee.active {
            if rect.width.hypot(rect.height) < BLOCK_DRAG_THRESHOLD / f64::from(geometry.scale) {
                return;
            }
            marquee.active = true;
        }
        let hits: Vec<String> = blocks
            .iter()
            .filter(|block| {
                !is_profile_block_not_shown_on_desktop(
                    block.hidden,
                    block.visibility.as_deref(),
                    block.hidden_on_desktop,
                ) && rects_intersect(&rect, &block_bounds(block, geometry.canvas_rect))
            })
            .map(|block| block.id.clone())
            .collect();
        let mut selection = marquee.base_selection.clone();
        for id in expand_selection_to_groups(&hits, &blocks) {
            if !selection.contains(&id) {
                selection.push(id);
            }
        }
        self.canvas.marquee_rect = Some(rect);
        self.selected_block_ids = selection;
    }

    fn marquee_up(&mut self) {
        let marquee = self.canvas.marquee.take();
        self.canvas.marquee_rect = None;
        if let Some(marquee) = marquee
            && !marquee.active
            && !marquee.additive
        {
            self.selected_block_ids.clear();
        }
    }

    fn pointer_move(&mut self, position: Point<Pixels>, alt: bool) {
        if self.canvas.drag.is_some() {
            self.drag_move(position, alt);
        } else if self.canvas.marquee.is_some() {
            self.marquee_move(position);
        }
    }

    pub(crate) fn open_block_menu(
        &mut self,
        block_id: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let blocks = self.current_blocks();
        if !self.selected_block_ids.iter().any(|id| id == block_id) {
            self.selected_block_ids = expand_selection_to_groups(&[block_id.to_owned()], &blocks);
        }
        self.block_menu_target = Some(block_id.to_owned());
        let entries = profile_block_context_menu(
            BlockMenuProps {
                selected_count: self.selected_block_ids.len(),
                can_group: can_group_selection(&blocks, &self.selected_block_ids),
                can_ungroup: can_ungroup_selection(&blocks, &self.selected_block_ids),
            },
            cx.entity().downgrade(),
        );
        self.block_menu.update(cx, |menu, cx| {
            menu.show(
                position,
                profile_block_menu_elevation(),
                entries,
                window,
                cx,
            );
        });
        cx.notify();
    }

    fn pointer_up(&mut self) {
        if self.canvas.drag.is_some() {
            self.drag_end();
        } else if self.canvas.marquee.is_some() {
            self.marquee_up();
        }
    }
}

fn handle_position<Element: Styled>(handle: &str, element: Element) -> Element {
    let offset = -px(HANDLE_SIZE / 2.0);
    let element = if handle.contains('n') {
        element.top(offset)
    } else if handle.contains('s') {
        element.bottom(offset)
    } else {
        element.top(gpui::relative(0.5)).mt(offset)
    };
    if handle.contains('w') {
        element.left(offset)
    } else if handle.contains('e') {
        element.right(offset)
    } else {
        element.left(gpui::relative(0.5)).ml(offset)
    }
}

fn handle_cursor(handle: &str) -> CursorStyle {
    match handle {
        "nw" | "se" => CursorStyle::ResizeUpLeftDownRight,
        "ne" | "sw" => CursorStyle::ResizeUpRightDownLeft,
        "n" | "s" => CursorStyle::ResizeUpDown,
        _ => CursorStyle::ResizeLeftRight,
    }
}

fn block_handles(state: &Entity<ProfileEditorState>, block_id: &str) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .children(HANDLES.map(|handle| {
            let handle_state = state.clone();
            let block_id = block_id.to_owned();
            handle_position(
                handle,
                div()
                    .id(SharedString::from(format!(
                        "profile-handle-{block_id}-{handle}"
                    )))
                    .absolute()
                    .size(px(HANDLE_SIZE))
                    .rounded_full()
                    .bg(gpui::white())
                    .border(px(HANDLE_BORDER))
                    .border_color(rgb(HANDLE_ACCENT))
                    .cursor(handle_cursor(handle))
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        cx.stop_propagation();
                        handle_state.update(cx, |state, cx| {
                            state.focus_editor(window, cx);
                            state.start_drag(&block_id, Some(handle), event.position);
                            cx.notify();
                        });
                    }),
            )
        }))
        .into_any_element()
}

fn grid_layer(step: f64, geometry: CanvasGeometry, height: f32) -> AnyElement {
    let spacing = (step / 100.0 * PROFILE_CANVAS_REF_WIDTH) as f32 * geometry.scale;
    let color = hsla(0.0, 0.0, 1.0, GRID_LINE_ALPHA);
    gpui::canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            if spacing <= 0.0 {
                return;
            }
            let mut x = 0.0;
            while x <= f32::from(bounds.size.width) {
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.origin.x + px(x), bounds.origin.y),
                        size(px(1.0), bounds.size.height),
                    ),
                    color,
                ));
                x += spacing;
            }
            let mut y = 0.0;
            while y <= height {
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.origin.x, bounds.origin.y + px(y)),
                        size(bounds.size.width, px(1.0)),
                    ),
                    color,
                ));
                y += spacing;
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn fold_line(geometry: CanvasGeometry, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let top = (PROFILE_FOLD_UNITS / 100.0 * PROFILE_CANVAS_REF_WIDTH) as f32 * geometry.scale;
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(top))
        .border_t(px(FOLD_LINE_WIDTH))
        .border_dashed()
        .border_color(with_alpha(theme.colors.primary, FOLD_LINE_ALPHA))
        .child(
            div().absolute().right(px(12.0)).top(px(4.0)).child(
                mutualzz_ui::Tooltip::new(
                    "profile-editor-fold-line",
                    mutualzz_ui::TooltipProps {
                        placement: mutualzz_ui::TooltipPlacement::Left,
                        ..crate::components::tooltip::props(t(
                            "settings:profile.editor.foldLineHint",
                        ))
                    },
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .text_size(px(FOLD_LABEL_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.primary)
                        .bg(with_alpha(
                            theme.colors.surface.solid(),
                            FOLD_LABEL_SURFACE_ALPHA,
                        ))
                        .opacity(FOLD_LABEL_OPACITY)
                        .cursor(CursorStyle::Arrow)
                        .child(t("settings:profile.editor.foldLine")),
                ),
            ),
        )
        .into_any_element()
}

pub fn editor_canvas(state: &Entity<ProfileEditorState>) -> EditorCanvas {
    let editing_state = state.clone();
    let layers_state = state.clone();
    EditorCanvas {
        block_editing: Rc::new(move |block, _window, cx| {
            let snapshot = editing_state.read(cx);
            let selected = snapshot.selected_block_ids.contains(&block.id);
            let show_handles =
                selected && snapshot.selected_block_ids.len() == 1 && block.locked != Some(true);
            let down_state = editing_state.clone();
            let menu_state = editing_state.clone();
            let block_id = block.id.clone();
            let menu_block_id = block.id.clone();
            BlockEditing {
                selected,
                handles: show_handles.then(|| block_handles(&editing_state, &block.id)),
                on_mouse_down: Rc::new(move |event, window, cx| {
                    down_state.update(cx, |state, cx| {
                        state.focus_editor(window, cx);
                        state.block_mouse_down(&block_id, event.position, event.modifiers.shift);
                        cx.notify();
                    });
                }),
                on_right_click: Rc::new(move |event, window, cx| {
                    menu_state.update(cx, |state, cx| {
                        state.open_block_menu(&menu_block_id, event.position, window, cx);
                    });
                }),
            }
        }),
        layers: Rc::new(move |geometry, _window, cx| {
            layers_state.update(cx, |state, _cx| state.canvas.geometry = Some(geometry));
            let snapshot = layers_state.read(cx);
            let theme = cx.theme();
            let capturing = snapshot.canvas.is_capturing();
            let canvas_height = geometry.canvas_rect.height as f32 * geometry.scale;
            let origin_state = layers_state.clone();
            let marquee_state = layers_state.clone();
            let behind = div()
                .id("profile-editor-marquee-layer")
                .absolute()
                .inset_0()
                .child(
                    gpui::canvas(
                        move |bounds, _window, cx| {
                            origin_state.update(cx, |state, _cx| {
                                state.canvas.origin = Some(bounds.origin);
                            });
                        },
                        |_bounds, (), _window, _cx| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    marquee_state.update(cx, |state, cx| {
                        state.focus_editor(window, cx);
                        state.marquee_down(event.position, event.modifiers.shift);
                        cx.notify();
                    });
                })
                .into_any_element();
            let mut above: Vec<AnyElement> = Vec::new();
            if snapshot.snap_to_grid {
                above.push(grid_layer(snapshot.grid_step, geometry, canvas_height));
            }
            for guide in &snapshot.canvas.guides {
                let position = guide.position as f32 * geometry.scale;
                above.push(match guide.axis {
                    GuideAxis::Vertical => div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(position))
                        .w(px(1.0))
                        .bg(theme.colors.primary)
                        .into_any_element(),
                    GuideAxis::Horizontal => div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(position))
                        .h(px(1.0))
                        .bg(theme.colors.primary)
                        .into_any_element(),
                });
            }
            above.push(fold_line(geometry, cx));
            if let Some(rect) = snapshot.canvas.marquee_rect {
                above.push(
                    div()
                        .absolute()
                        .left(px(rect.left as f32 * geometry.scale))
                        .top(px(rect.top as f32 * geometry.scale))
                        .w(px(rect.width as f32 * geometry.scale))
                        .h(px(rect.height as f32 * geometry.scale))
                        .border_1()
                        .border_color(theme.colors.primary)
                        .bg(with_alpha(theme.colors.primary, MARQUEE_FILL_ALPHA))
                        .into_any_element(),
                );
            }
            if capturing {
                let move_state = layers_state.clone();
                let up_state = layers_state.clone();
                above.push(
                    gpui::canvas(
                        |_bounds, _window, _cx| {},
                        move |_bounds, (), window, _cx| {
                            let move_state = move_state.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, _window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    move_state.update(cx, |state, cx| {
                                        state.pointer_move(event.position, event.modifiers.alt);
                                        cx.notify();
                                    });
                                },
                            );
                            let up_state = up_state.clone();
                            window.on_mouse_event(
                                move |_event: &MouseUpEvent, phase, _window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    up_state.update(cx, |state, cx| {
                                        state.pointer_up();
                                        cx.notify();
                                    });
                                },
                            );
                        },
                    )
                    .absolute()
                    .inset_0()
                    .into_any_element(),
                );
            }
            (vec![behind], above)
        }),
    }
}
