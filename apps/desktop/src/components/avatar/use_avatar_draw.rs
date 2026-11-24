use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    App, Bounds, Context, Entity, Pixels, Point, RenderImage, SharedString, Window, prelude::*,
};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::{
    SketchPoint, SketchState, StrokeStyle, export_sketch_png, export_sketch_svg,
};
use mutualzz_client::{AvatarFile, RestClient};

use crate::components::modals::modal_form::FormDone;
use crate::stores::draft_store::DraftStore;

const DEFAULT_BRUSH_COLOR: &str = "#000000";
const DEFAULT_BACKGROUND_COLOR: &str = "#ffffff";
const DEFAULT_SIZE: f64 = 6.0;
const AVATAR_FILENAME: &str = "new-avatar.png";
const AVATAR_CONTENT_TYPE: &str = "image/png";

pub(crate) struct RenderedSketch {
    pub(crate) svg: String,
    pub(crate) pixel_size: u32,
    pub(crate) image: Arc<RenderImage>,
}

pub struct AvatarDrawState {
    pub(crate) sketch: SketchState,
    pub(crate) brush_color: SharedString,
    pub(crate) background_color: SharedString,
    pub(crate) eraser_mode: bool,
    pub(crate) selected_draft_id: Option<String>,
    pub(crate) size: f64,
    pub(crate) saving: bool,
    pub(crate) committed_render: Option<RenderedSketch>,
    pub(crate) canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

fn now_milliseconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

pub(crate) fn size_text(size: f64) -> SharedString {
    if size.is_nan() {
        SharedString::default()
    } else {
        size.to_string().into()
    }
}

impl AvatarDrawState {
    fn new() -> Self {
        Self {
            sketch: SketchState::default(),
            brush_color: DEFAULT_BRUSH_COLOR.into(),
            background_color: DEFAULT_BACKGROUND_COLOR.into(),
            eraser_mode: false,
            selected_draft_id: None,
            size: DEFAULT_SIZE,
            saving: false,
            committed_render: None,
            canvas_bounds: Rc::new(Cell::new(None)),
        }
    }

    pub(crate) fn empty_canvas(&self) -> bool {
        self.sketch.current_paths().is_empty()
    }

    pub(crate) fn set_eraser_mode(&mut self, enabled: bool) {
        self.eraser_mode = enabled;
        self.sketch.set_erase_mode(enabled);
    }

    pub(crate) fn toggle_eraser(&mut self) {
        self.set_eraser_mode(!self.eraser_mode);
    }

    pub(crate) fn reset(&mut self) {
        self.sketch.reset_canvas();
        self.brush_color = DEFAULT_BRUSH_COLOR.into();
        self.background_color = DEFAULT_BACKGROUND_COLOR.into();
        self.size = DEFAULT_SIZE;
        self.set_eraser_mode(false);
        self.selected_draft_id = None;
    }

    pub(crate) fn clear(&mut self) {
        self.sketch.clear();
    }

    pub(crate) fn undo(&mut self) {
        self.sketch.undo();
    }

    pub(crate) fn redo(&mut self) {
        self.sketch.redo();
    }

    pub(crate) fn load_draft(&mut self, id: &str, cx: &App) {
        let Some(draft) = cx.global::<DraftStore>().avatar_draft(id).cloned() else {
            return;
        };
        self.sketch.clear();
        self.sketch.load_paths(draft.paths);
        self.selected_draft_id = Some(id.to_owned());
    }

    pub(crate) fn delete_selected_draft(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_draft_id.take() else {
            return;
        };
        cx.update_global::<DraftStore, _>(|store, _cx| store.delete_avatar_draft(&id));
        self.sketch.clear();
    }

    pub(crate) fn save_draft(&self, canvas_size: f32, cx: &mut Context<Self>) {
        let paths = self.sketch.current_paths().to_vec();
        let image = export_sketch_svg(&paths, f64::from(canvas_size), &self.background_color);
        cx.update_global::<DraftStore, _>(|store, _cx| {
            store.save_avatar_draft(image, paths);
        });
    }

    fn point_in_canvas(&self, position: Point<Pixels>) -> Option<SketchPoint> {
        let bounds = self.canvas_bounds.get()?;
        Some(SketchPoint {
            x: f64::from(f32::from(position.x - bounds.origin.x)),
            y: f64::from(f32::from(position.y - bounds.origin.y)),
        })
    }

    pub(crate) fn pointer_down(&mut self, position: Point<Pixels>) -> bool {
        let Some((point, bounds)) = self.point_in_canvas(position).zip(self.canvas_bounds.get())
        else {
            return false;
        };
        let radius_x = f64::from(f32::from(bounds.size.width)) / 2.0;
        let radius_y = f64::from(f32::from(bounds.size.height)) / 2.0;
        let inside_circle = ((point.x - radius_x) / radius_x).powi(2)
            + ((point.y - radius_y) / radius_y).powi(2)
            <= 1.0;
        if !inside_circle {
            return false;
        }
        let brush_color = self.brush_color.clone();
        self.sketch.pointer_down(
            point,
            StrokeStyle {
                stroke_color: &brush_color,
                stroke_width: self.size,
                eraser_width: self.size,
            },
            now_milliseconds(),
        );
        true
    }

    pub(crate) fn pointer_move(&mut self, position: Point<Pixels>) {
        if let Some(point) = self.point_in_canvas(position) {
            self.sketch.pointer_move(point);
        }
    }

    pub(crate) fn pointer_up(&mut self) {
        self.sketch.pointer_up(now_milliseconds());
    }

    pub(crate) fn save(
        &mut self,
        canvas_size: f32,
        scale_factor: f32,
        rest: RestClient,
        on_saved: FormDone,
        cx: &mut Context<Self>,
    ) {
        let paths = self.sketch.current_paths().to_vec();
        let background = self.background_color.to_string();
        self.saving = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            let bytes = export_sketch_png(
                &paths,
                f64::from(canvas_size),
                &background,
                f64::from(scale_factor),
            )?;
            rest.update_avatar(
                AvatarFile {
                    bytes,
                    filename: AVATAR_FILENAME.to_owned(),
                    content_type: AVATAR_CONTENT_TYPE.to_owned(),
                },
                None,
            )
            .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                if result.is_ok() {
                    if let Some(id) = state.selected_draft_id.clone() {
                        cx.update_global::<DraftStore, _>(|store, _cx| {
                            store.delete_avatar_draft(&id)
                        });
                    }
                    state.reset();
                    on_saved(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn use_avatar_draw(
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<AvatarDrawState> {
    window.use_keyed_state(key, cx, |_window, _cx| AvatarDrawState::new())
}
