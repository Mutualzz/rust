use mutualzz_i18n::{t, t_count};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, FontWeight, Hsla, Image, ImageFormat,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, RenderImage,
    SharedString, Window, canvas, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::{
    SketchPoint, SketchState, SketchSvgOptions, StrokeStyle, export_sketch_png, export_sketch_svg,
    render_sketch_rgba, sketch_svg,
};
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, DividerProps, InputColor,
    InputColorProps, InputNumber, InputNumberProps, Modal, ModalCloseHandler, PaperProps, Select,
    SelectOption, SelectProps, StyledTypography, divider,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Orientation, Responsive, Size, SizeValue, TypographyLevel, Variant,
    breakpoint_for_width, theme_spacing,
};

use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};
use crate::stores::draft_store::DraftStore;

const EMBEDDED_CANVAS_SIZE: f32 = 360.0;
const MODAL_CANVAS_SIZE: f32 = 512.0;
const MOBILE_CANVAS_SIZE: f32 = 256.0;
const DEFAULT_BRUSH_COLOR: &str = "#000000";
const DEFAULT_BACKGROUND_COLOR: &str = "#ffffff";
const DEFAULT_SIZE: f64 = 6.0;
const AVATAR_FILENAME: &str = "new-avatar.png";
const AVATAR_CONTENT_TYPE: &str = "image/png";
const SIDEBAR_WIDTH: f32 = 168.0;
const PANEL_BORDER_ALPHA: f32 = 34.0 / 255.0;
const DIVIDER_OPACITY: f32 = 0.25;
const EMBEDDED_THUMBNAIL_SIZE: f32 = 40.0;
const MODAL_THUMBNAIL_SIZE: f32 = 64.0;
const HORIZONTAL_ACTION_SPACING: f32 = 1.0;
const VERTICAL_ACTION_SPACING: f32 = 10.0;
const MODAL_ELEVATION: u8 = 3;
const MODAL_WIDTH_FRACTION: f32 = 0.6;
const MODAL_DRAFTS_MIN_WIDTH: f32 = 250.0;
const MOBILE_DRAFTS_MIN_WIDTH: f32 = 200.0;
const MODAL_PADDING: Responsive<f32> = Responsive {
    xs: 8.0,
    sm: Some(16.0),
    md: Some(32.0),
    lg: None,
    xl: None,
};
const MODAL_RADIUS: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(24.0),
    md: None,
    lg: None,
    xl: None,
};

struct RenderedSketch {
    svg: String,
    pixel_size: u32,
    image: Arc<RenderImage>,
}

pub struct AvatarDrawState {
    sketch: SketchState,
    brush_color: SharedString,
    background_color: SharedString,
    eraser_mode: bool,
    empty_canvas: bool,
    selected_draft_id: Option<String>,
    size: f64,
    pending: bool,
    committed_render: Option<RenderedSketch>,
    canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

fn now_milliseconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

fn size_text(size: f64) -> SharedString {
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
            empty_canvas: true,
            selected_draft_id: None,
            size: DEFAULT_SIZE,
            pending: false,
            committed_render: None,
            canvas_bounds: Rc::new(Cell::new(None)),
        }
    }

    fn reset_controls(&mut self) {
        self.brush_color = DEFAULT_BRUSH_COLOR.into();
        self.background_color = DEFAULT_BACKGROUND_COLOR.into();
        self.size = DEFAULT_SIZE;
        self.eraser_mode = false;
        self.empty_canvas = true;
    }

    fn toggle_eraser(&mut self) {
        self.eraser_mode = !self.eraser_mode;
        self.sketch.set_erase_mode(self.eraser_mode);
    }

    fn clear_canvas(&mut self) {
        self.empty_canvas = true;
        self.sketch.clear();
    }

    fn select_draft(&mut self, id: &str, cx: &App) {
        let Some(draft) = cx.global::<DraftStore>().avatar_draft(id).cloned() else {
            return;
        };
        self.sketch.clear();
        self.sketch.load_paths(draft.paths);
        self.selected_draft_id = Some(id.to_owned());
    }

    fn delete_selected_draft(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_draft_id.take() else {
            return;
        };
        cx.update_global::<DraftStore, _>(|store, _cx| store.delete_avatar_draft(&id));
        self.sketch.clear();
    }

    fn save_draft(&self, canvas_size: f32, cx: &mut Context<Self>) {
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

    fn pointer_down(&mut self, position: Point<Pixels>) -> bool {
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

    fn pointer_move(&mut self, position: Point<Pixels>) {
        if let Some(point) = self.point_in_canvas(position) {
            self.sketch.pointer_move(point);
        }
    }

    fn pointer_up(&mut self) {
        if !self.sketch.pointer_up(now_milliseconds()) {
            return;
        }
        if self.sketch.sketching_time() != 0 {
            self.empty_canvas = false;
        }
    }

    fn save(
        &mut self,
        canvas_size: f32,
        scale_factor: f32,
        rest: RestClient,
        on_saved: FormDone,
        cx: &mut Context<Self>,
    ) {
        let paths = self.sketch.current_paths().to_vec();
        let background = self.background_color.to_string();
        self.pending = true;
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
                state.pending = false;
                if result.is_ok() {
                    state.sketch.clear();
                    state.reset_controls();
                    if let Some(id) = state.selected_draft_id.clone() {
                        cx.update_global::<DraftStore, _>(|store, _cx| {
                            store.delete_avatar_draft(&id)
                        });
                    }
                    on_saved(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn release_render(slot: &mut Option<RenderedSketch>, window: &mut Window) {
    if let Some(previous) = slot.take() {
        let _ = window.drop_image(previous.image);
    }
}

fn cached_render(
    slot: &mut Option<RenderedSketch>,
    svg: String,
    pixel_size: u32,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    if let Some(rendered) = slot.as_ref()
        && rendered.svg == svg
        && rendered.pixel_size == pixel_size
    {
        return Some(rendered.image.clone());
    }
    let mut pixels = render_sketch_rgba(&svg, pixel_size).ok()?;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(pixel_size, pixel_size, pixels)?;
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
    release_render(slot, window);
    *slot = Some(RenderedSketch {
        svg,
        pixel_size,
        image: image.clone(),
    });
    Some(image)
}

pub struct AvatarDrawProps {
    pub rest: RestClient,
    pub on_close: Option<ModalCloseHandler>,
    pub on_saved: FormDone,
}

struct DrawSnapshot {
    eraser_mode: bool,
    empty_canvas: bool,
    pending: bool,
    size: f64,
    brush_color: SharedString,
    background_color: SharedString,
    selected_draft_id: Option<String>,
}

fn sketch_canvas(
    state: &Entity<AvatarDrawState>,
    canvas_size: f32,
    pending: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let pixel_size = (canvas_size * window.scale_factor()).round().max(1.0) as u32;
    let (image, live_stroke) = state.update(cx, |state, _cx| {
        let paths = state.sketch.current_paths();
        let (committed_count, live_stroke) =
            crate::components::avatar::live_stroke::split_live_stroke(
                paths,
                state.sketch.is_drawing(),
                &state.background_color,
            );
        let committed = &paths[..committed_count];
        let options = SketchSvgOptions {
            width: f64::from(canvas_size),
            height: f64::from(canvas_size),
            canvas_color: &state.background_color,
            underlay_canvas_color: false,
            clip_circle: true,
            blurred: pending,
        };
        let committed_svg = sketch_svg(committed, options);
        let image = cached_render(
            &mut state.committed_render,
            committed_svg,
            pixel_size,
            window,
        );
        (image, live_stroke)
    });
    let bounds_cell = state.read(cx).canvas_bounds.clone();
    let drawing = state.read(cx).sketch.is_drawing();
    let capture_state = state.clone();
    let down_state = state.clone();
    div()
        .id("avatar-draw-canvas")
        .relative()
        .flex()
        .flex_none()
        .size(px(canvas_size))
        .children(image.map(|image| img(image).size_full()))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, (), window, _cx| {
                    bounds_cell.set(Some(bounds));
                    if let Some(stroke) = live_stroke.as_ref() {
                        crate::components::avatar::live_stroke::paint_live_stroke(
                            stroke, bounds, window,
                        );
                    }
                    if !drawing {
                        return;
                    }
                    let move_state = capture_state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        move_state.update(cx, |state, cx| {
                            state.pointer_move(event.position);
                            cx.notify();
                        });
                    });
                    let up_state = capture_state.clone();
                    window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        up_state.update(cx, |state, cx| {
                            state.pointer_up();
                            cx.notify();
                        });
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .when(!pending, |canvas| {
            canvas.on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, _window, cx| {
                    down_state.update(cx, |state, cx| {
                        if state.pointer_down(event.position) {
                            cx.notify();
                        }
                    });
                },
            )
        })
        .into_any_element()
}

fn draft_options(thumbnail_size: f32, cx: &App) -> Vec<SelectOption> {
    cx.global::<DraftStore>()
        .avatars
        .iter()
        .map(|draft| {
            let id: SharedString = draft.id.clone().into();
            let thumbnail = Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                draft.image.clone().into_bytes(),
            ));
            let label = id.clone();
            SelectOption {
                value: id.clone(),
                label: id,
                variant: Some(Variant::Plain),
                content: Some(Rc::new(move || {
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .justify_between()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .size(px(thumbnail_size))
                                .child(img(thumbnail.clone()).size_full()),
                        )
                        .into_any_element()
                })),
            }
        })
        .collect()
}

fn drafts_placeholder(count: usize, embedded: bool) -> SharedString {
    match (embedded, count) {
        (true, 0) => t("settings:profile.avatar.draw.noSavedDrafts").into(),
        (true, 1) => "1 draft".into(),
        (true, count) => t_count(
            "settings:profile.avatar.draw.draftsPlaceholder",
            (count) as i64,
            &[],
        )
        .into(),
        (false, 0) => t("settings:profile.avatar.draw.noSavedAvatars").into(),
        (false, 1) => "1 Avatar".into(),
        (false, count) => t_count(
            "settings:profile.avatar.draw.avatarsPlaceholder",
            (count) as i64,
            &[],
        )
        .into(),
    }
}

fn draft_select(
    state: &Entity<AvatarDrawState>,
    snapshot: &DrawSnapshot,
    embedded: bool,
    size: Size,
    cx: &App,
) -> Select {
    let count = cx.global::<DraftStore>().avatars.len();
    let thumbnail_size = if embedded {
        EMBEDDED_THUMBNAIL_SIZE
    } else {
        MODAL_THUMBNAIL_SIZE
    };
    let select_state = state.clone();
    Select::new(
        "avatar-draw-drafts",
        SelectProps {
            size: SizeValue::Size(size),
            disabled: count == 0 || snapshot.pending,
            ..SelectProps::default()
        },
        draft_options(thumbnail_size, cx),
        None,
    )
    .placeholder(drafts_placeholder(count, embedded))
    .on_change(move |value, _window, cx| {
        select_state.update(cx, |state, cx| {
            state.select_draft(&value, cx);
            cx.notify();
        });
    })
}

fn delete_draft_button(state: &Entity<AvatarDrawState>, label: &str, size: Size) -> Button {
    let delete_state = state.clone();
    Button::new(
        "avatar-draw-delete-draft",
        label,
        ButtonProps {
            color: Color::Danger.into(),
            variant: Variant::Outlined,
            size: SizeValue::Size(size),
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, cx| {
        delete_state.update(cx, |state, cx| {
            state.delete_selected_draft(cx);
            cx.notify();
        });
    })
}

fn controls(state: &Entity<AvatarDrawState>, snapshot: &DrawSnapshot, compact: bool) -> gpui::Div {
    let size = SizeValue::Size(if compact { Size::Sm } else { Size::Md });
    let eraser_state = state.clone();
    let size_state = state.clone();
    let brush_state = state.clone();
    let background_state = state.clone();
    let label = |level: TypographyLevel, text: &str| div().typography(level).child(text.to_owned());
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(theme_spacing(1.25))
        .child(
            Button::new(
                "avatar-draw-tool",
                if snapshot.eraser_mode {
                    t("settings:profile.avatar.draw.eraser")
                } else {
                    t("settings:profile.avatar.draw.brush")
                },
                ButtonProps {
                    color: Color::Neutral.into(),
                    full_width: true,
                    disabled: snapshot.pending,
                    size,
                    ..ButtonProps::default()
                },
            )
            .start_decorator(
                Icon::new(if snapshot.eraser_mode {
                    IconName::Eraser
                } else {
                    IconName::PaintBrush
                })
                .weight(Weight::Fill),
            )
            .on_click(move |_event, _window, cx| {
                eraser_state.update(cx, |state, cx| {
                    state.toggle_eraser();
                    cx.notify();
                });
            }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(label(
                    TypographyLevel::BodyXs,
                    &if snapshot.eraser_mode {
                        t("settings:profile.avatar.draw.eraserSize")
                    } else {
                        t("settings:profile.avatar.draw.brushSize")
                    },
                ))
                .child(
                    InputNumber::new(
                        "avatar-draw-size",
                        size_text(snapshot.size),
                        InputNumberProps {
                            disabled: snapshot.pending,
                            full_width: true,
                            size,
                            ..InputNumberProps::default()
                        },
                    )
                    .on_change(move |value, _window, cx| {
                        let parsed = value.trim().parse::<f64>().unwrap_or(f64::NAN);
                        size_state.update(cx, |state, cx| {
                            state.size = parsed;
                            cx.notify();
                        });
                    }),
                ),
        )
        .when(!snapshot.eraser_mode, |column| {
            column.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(label(
                        TypographyLevel::BodyXs,
                        &t("settings:profile.avatar.draw.brushColor"),
                    ))
                    .child(
                        InputColor::new(
                            "avatar-draw-brush-color",
                            snapshot.brush_color.clone(),
                            InputColorProps {
                                disabled: snapshot.pending,
                                size,
                                full_width: true,
                                show_random: true,
                                ..InputColorProps::default()
                            },
                        )
                        .on_change(move |color, _window, cx| {
                            brush_state.update(cx, |state, cx| {
                                state.brush_color = color;
                                cx.notify();
                            });
                        }),
                    ),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(label(
                    TypographyLevel::BodySm,
                    &t("settings:profile.avatar.draw.backgroundColor"),
                ))
                .child(
                    InputColor::new(
                        "avatar-draw-background-color",
                        snapshot.background_color.clone(),
                        InputColorProps {
                            disabled: snapshot.pending,
                            size,
                            show_random: true,
                            ..InputColorProps::default()
                        },
                    )
                    .on_change(move |color, _window, cx| {
                        background_state.update(cx, |state, cx| {
                            state.background_color = color;
                            cx.notify();
                        });
                    }),
                ),
        )
}

struct ActionContext {
    orientation: Orientation,
    size: Size,
    canvas_size: f32,
    rest: RestClient,
    on_saved: FormDone,
    on_cancel: Option<ModalCloseHandler>,
}

fn action_buttons(
    state: &Entity<AvatarDrawState>,
    snapshot: &DrawSnapshot,
    context: ActionContext,
) -> ButtonGroup {
    let ActionContext {
        orientation,
        size,
        canvas_size,
        rest,
        on_saved,
        on_cancel,
    } = context;
    let locked = snapshot.empty_canvas || snapshot.pending;
    let button_props = |color: Color, disabled: bool| ButtonProps {
        color: color.into(),
        size: SizeValue::Size(size),
        disabled,
        ..ButtonProps::default()
    };
    let clear_state = state.clone();
    let undo_state = state.clone();
    let redo_state = state.clone();
    let save_state = state.clone();
    let draft_state = state.clone();
    let group = ButtonGroup::new(ButtonGroupProps {
        orientation,
        spacing: match orientation {
            Orientation::Horizontal => HORIZONTAL_ACTION_SPACING,
            Orientation::Vertical => VERTICAL_ACTION_SPACING,
        },
        ..ButtonGroupProps::default()
    })
    .item(
        Button::new(
            "avatar-draw-clear",
            t("settings:profile.avatar.draw.clear"),
            button_props(Color::Danger, locked),
        )
        .on_click(move |_event, _window, cx| {
            clear_state.update(cx, |state, cx| {
                state.clear_canvas();
                cx.notify();
            });
        }),
    )
    .item(
        ButtonGroup::new(ButtonGroupProps {
            orientation,
            color: Color::Warning.into(),
            disabled: locked,
            ..ButtonGroupProps::default()
        })
        .item(
            Button::new(
                "avatar-draw-undo",
                t("settings:profile.avatar.draw.undo"),
                button_props(Color::Warning, locked),
            )
            .on_click(move |_event, _window, cx| {
                undo_state.update(cx, |state, cx| {
                    state.sketch.undo();
                    cx.notify();
                });
            }),
        )
        .item(
            Button::new(
                "avatar-draw-redo",
                t("settings:profile.avatar.draw.redo"),
                button_props(Color::Warning, locked),
            )
            .on_click(move |_event, _window, cx| {
                redo_state.update(cx, |state, cx| {
                    state.sketch.redo();
                    cx.notify();
                });
            }),
        ),
    )
    .item(
        Button::new(
            "avatar-draw-save",
            t("common:save"),
            button_props(Color::Success, locked),
        )
        .on_click(move |_event, window, cx| {
            let scale_factor = window.scale_factor();
            let rest = rest.clone();
            let on_saved = on_saved.clone();
            save_state.update(cx, |state, cx| {
                state.save(canvas_size, scale_factor, rest, on_saved, cx);
            });
        }),
    )
    .item(
        Button::new(
            "avatar-draw-save-draft",
            t("settings:profile.avatar.draw.saveDraft"),
            button_props(Color::Success, locked),
        )
        .on_click(move |_event, _window, cx| {
            draft_state.update(cx, |state, cx| {
                state.save_draft(canvas_size, cx);
                cx.notify();
            });
        }),
    );
    match on_cancel {
        Some(cancel) => group.item(
            Button::new(
                "avatar-draw-cancel",
                t("common:cancel"),
                button_props(Color::Danger, false),
            )
            .on_click(move |_event, window, cx| cancel(window, cx)),
        ),
        None => group,
    }
}

pub fn avatar_draw(props: AvatarDrawProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("avatar-draw-state", cx, |_window, _cx| {
        AvatarDrawState::new()
    });
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let mobile = matches!(breakpoint, Breakpoint::Xs | Breakpoint::Sm);
    let snapshot = {
        let state = state.read(cx);
        DrawSnapshot {
            eraser_mode: state.eraser_mode,
            empty_canvas: state.empty_canvas,
            pending: state.pending,
            size: state.size,
            brush_color: state.brush_color.clone(),
            background_color: state.background_color.clone(),
            selected_draft_id: state.selected_draft_id.clone(),
        }
    };
    let action_size = if mobile { Size::Sm } else { Size::Md };
    let border_color = Hsla {
        a: PANEL_BORDER_ALPHA,
        ..cx.theme().colors.neutral
    };

    let Some(on_close) = props.on_close.clone() else {
        let canvas = sketch_canvas(&state, EMBEDDED_CANVAS_SIZE, snapshot.pending, window, cx);
        return div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("avatar-draw-sidebar")
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .w(px(SIDEBAR_WIDTH))
                            .min_w(px(SIDEBAR_WIDTH))
                            .gap(theme_spacing(1.5))
                            .p(theme_spacing(1.5))
                            .overflow_y_scroll()
                            .border_r_1()
                            .border_color(border_color)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .w_full()
                                    .gap(theme_spacing(1.0))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(t("settings:profile.avatar.draw.savedDrafts")),
                                    )
                                    .child(draft_select(&state, &snapshot, true, Size::Sm, cx))
                                    .when(snapshot.selected_draft_id.is_some(), |column| {
                                        column.child(delete_draft_button(
                                            &state,
                                            &t("settings:profile.avatar.draw.deleteDraft"),
                                            Size::Sm,
                                        ))
                                    }),
                            )
                            .child(divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY))
                            .child(controls(&state, &snapshot, true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .justify_center()
                            .gap(theme_spacing(1.5))
                            .p(theme_spacing(2.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_center()
                                    .max_w_full()
                                    .child(canvas),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_shrink_0()
                    .justify_between()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .p(theme_spacing(1.5))
                    .border_t_1()
                    .border_color(border_color)
                    .child(action_buttons(
                        &state,
                        &snapshot,
                        ActionContext {
                            orientation: Orientation::Horizontal,
                            size: action_size,
                            canvas_size: EMBEDDED_CANVAS_SIZE,
                            rest: props.rest,
                            on_saved: props.on_saved,
                            on_cancel: None,
                        },
                    )),
            )
            .into_any_element();
    };

    let canvas_size = if mobile {
        MOBILE_CANVAS_SIZE
    } else {
        MODAL_CANVAS_SIZE
    };
    let canvas = sketch_canvas(&state, canvas_size, snapshot.pending, window, cx);
    let close_state = state.clone();
    let close_modal = on_close.clone();
    let on_cancel: ModalCloseHandler = Rc::new(move |window, cx| {
        close_state.update(cx, |state, cx| {
            state.selected_draft_id = None;
            state.sketch.clear();
            state.reset_controls();
            cx.notify();
        });
        close_modal(window, cx);
    });
    let control_size = if mobile { Size::Sm } else { Size::Md };
    let drafts = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .justify_center()
        .items_center()
        .min_w(px(if mobile {
            MOBILE_DRAFTS_MIN_WIDTH
        } else {
            MODAL_DRAFTS_MIN_WIDTH
        }))
        .when(!mobile, |drafts| {
            drafts
                .absolute()
                .left(theme_spacing(5.0))
                .top(theme_spacing(5.0))
        })
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .child(t("settings:profile.avatar.draw.savedAvatars")),
        )
        .child(draft_select(&state, &snapshot, false, control_size, cx))
        .when(snapshot.selected_draft_id.is_some(), |drafts| {
            drafts.child(delete_draft_button(
                &state,
                &t("settings:profile.avatar.draw.deleteSelectedAvatar"),
                control_size,
            ))
        });
    let viewport_width = f32::from(window.viewport_size().width);
    let content = paper(
        PaperProps {
            elevation: MODAL_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .relative()
    .map(|paper| {
        if mobile {
            paper.flex_col()
        } else {
            paper.flex_row()
        }
    })
    .justify_between()
    .items_center()
    .gap(theme_spacing(5.0))
    .w(px(viewport_width * MODAL_WIDTH_FRACTION))
    .p(px(MODAL_PADDING.resolve(breakpoint)))
    .rounded(px(MODAL_RADIUS.resolve(breakpoint)))
    .overflow_hidden()
    .child(drafts)
    .child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .when(mobile, |column| column.w_full())
            .child(controls(&state, &snapshot, mobile)),
    )
    .child(
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(canvas),
    )
    .child(action_buttons(
        &state,
        &snapshot,
        ActionContext {
            orientation: if mobile {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            },
            size: action_size,
            canvas_size,
            rest: props.rest,
            on_saved: props.on_saved,
            on_cancel: Some(on_cancel),
        },
    ));
    Modal::new("avatar-draw", on_close, content).into_any_element()
}
