use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    Bounds, Context, DispatchPhase, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, RenderImage, SharedString, Window, canvas, div, img, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::avatar::{
    SketchPoint, SketchState, SketchSvgOptions, StrokeStyle, export_sketch_svg, render_sketch_rgba,
    sketch_svg,
};
use mutualzz_client::profile::draw::{
    DEFAULT_DRAW_CANVAS_SIZE, parse_profile_draw_paths, process_exported_svg,
};
use mutualzz_ui::{
    Button, ButtonProps, InputColor, InputColorProps, Slider, SliderProps, SliderValueLabelDisplay,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, parse_css_color, theme_spacing};

const DEFAULT_BRUSH_COLOR: &str = "#ffffff";
const DEFAULT_BACKGROUND_COLOR: &str = "#1a1a2e";
const DEFAULT_STROKE_SIZE: f64 = 6.0;
const MIN_STROKE_SIZE: f32 = 1.0;
const MAX_STROKE_SIZE: f32 = 40.0;
const CANVAS_RADIUS: f32 = 10.0;
const LABEL_OPACITY: f32 = 0.7;
const MIN_MEASURED_WIDTH: f32 = 10.0;
const FRAME_BORDER: f32 = 1.0;

pub struct DrawApplied {
    pub svg_data: String,
    pub paths: String,
    pub background_color: String,
}

struct RenderedSketch {
    svg: String,
    pixel_size: u32,
    image: Arc<RenderImage>,
}

pub struct ProfileDrawEditor {
    sketch: SketchState,
    brush_color: SharedString,
    background_color: SharedString,
    size: f64,
    eraser_mode: bool,
    empty_canvas: bool,
    canvas_size: Option<f32>,
    canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    committed_render: Option<RenderedSketch>,
}

impl EventEmitter<DrawApplied> for ProfileDrawEditor {}

fn now_milliseconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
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

impl ProfileDrawEditor {
    pub fn new(paths: Option<&str>, background_color: Option<&str>) -> Self {
        let mut sketch = SketchState::default();
        let mut empty_canvas = true;
        if let Some(loaded) =
            paths.and_then(|paths| parse_profile_draw_paths(paths, DEFAULT_DRAW_CANVAS_SIZE))
        {
            sketch.load_paths(loaded);
            empty_canvas = false;
        }
        Self {
            sketch,
            brush_color: DEFAULT_BRUSH_COLOR.into(),
            background_color: background_color
                .unwrap_or(DEFAULT_BACKGROUND_COLOR)
                .to_owned()
                .into(),
            size: DEFAULT_STROKE_SIZE,
            eraser_mode: false,
            empty_canvas,
            canvas_size: None,
            canvas_bounds: Rc::new(Cell::new(None)),
            committed_render: None,
        }
    }

    fn canvas_size(&self) -> f32 {
        self.canvas_size.unwrap_or(DEFAULT_DRAW_CANVAS_SIZE as f32)
    }

    fn point_in_canvas(&self, position: Point<Pixels>) -> Option<SketchPoint> {
        let bounds = self.canvas_bounds.get()?;
        Some(SketchPoint {
            x: f64::from(f32::from(position.x - bounds.origin.x)),
            y: f64::from(f32::from(position.y - bounds.origin.y)),
        })
    }

    fn pointer_down(&mut self, position: Point<Pixels>) {
        let Some(point) = self.point_in_canvas(position) else {
            return;
        };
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
    }

    fn pointer_move(&mut self, position: Point<Pixels>) {
        if let Some(point) = self.point_in_canvas(position) {
            self.sketch.pointer_move(point);
        }
    }

    fn pointer_up(&mut self) {
        if self.sketch.pointer_up(now_milliseconds()) {
            self.empty_canvas = self.sketch.sketching_time() == 0;
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let paths = self.sketch.current_paths().to_vec();
        let Ok(paths_json) = serde_json::to_string(&paths) else {
            return;
        };
        let svg = export_sketch_svg(
            &paths,
            f64::from(self.canvas_size()),
            &self.background_color,
        );
        cx.emit(DrawApplied {
            svg_data: process_exported_svg(&svg),
            paths: paths_json,
            background_color: self.background_color.to_string(),
        });
    }

    fn sketch_canvas(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let canvas_size = self.canvas_size();
        let pixel_size = (canvas_size * window.scale_factor()).round().max(1.0) as u32;
        let paths = self.sketch.current_paths();
        let (committed_count, live_stroke) =
            crate::components::avatar::live_stroke::split_live_stroke(
                paths,
                self.sketch.is_drawing(),
                &self.background_color,
            );
        let committed = &paths[..committed_count];
        let options = SketchSvgOptions {
            width: f64::from(canvas_size),
            height: f64::from(canvas_size),
            canvas_color: &self.background_color,
            underlay_canvas_color: false,
            clip_circle: false,
            blurred: false,
        };
        let committed_svg = sketch_svg(committed, options);
        let image = cached_render(
            &mut self.committed_render,
            committed_svg,
            pixel_size,
            window,
        );
        let bounds_cell = self.canvas_bounds.clone();
        let drawing = self.sketch.is_drawing();
        let editor = cx.entity();
        div()
            .id("profile-draw-canvas")
            .relative()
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
                        let move_editor = editor.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            move_editor.update(cx, |editor, cx| {
                                editor.pointer_move(event.position);
                                cx.notify();
                            });
                        });
                        let up_editor = editor.clone();
                        window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            up_editor.update(cx, |editor, cx| {
                                editor.pointer_up();
                                cx.notify();
                            });
                        });
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|editor, event: &MouseDownEvent, _window, cx| {
                    editor.pointer_down(event.position);
                    cx.notify();
                }),
            )
    }
}

fn color_field(label: &str, input: InputColor) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .opacity(LABEL_OPACITY)
                .child(label.to_owned()),
        )
        .child(input)
}

fn small_button(id: &'static str, label: &str, color: Color, disabled: bool) -> Button {
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: color.into(),
            disabled,
            ..ButtonProps::default()
        },
    )
}

impl Render for ProfileDrawEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let eraser_mode = self.eraser_mode;
        let empty = self.empty_canvas;
        let background = parse_css_color(&self.background_color);
        let measured = self.canvas_size.is_some();
        let sketch_canvas = self.sketch_canvas(window, cx);
        let editor = cx.entity();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(
                        small_button(
                            "profile-draw-mode",
                            &if eraser_mode {
                                t("settings:profile.draw.eraser")
                            } else {
                                t("settings:profile.draw.brush")
                            },
                            Color::Neutral,
                            false,
                        )
                        .start_decorator(
                            Icon::new(if eraser_mode {
                                IconName::Eraser
                            } else {
                                IconName::PaintBrush
                            })
                            .weight(Weight::Fill),
                        )
                        .on_click(cx.listener(
                            |editor, _event, _window, cx| {
                                editor.eraser_mode = !editor.eraser_mode;
                                editor.sketch.set_erase_mode(editor.eraser_mode);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div().flex().flex_row().flex_1().items_center().child(
                            Slider::new(
                                "profile-draw-size",
                                SliderProps {
                                    min: MIN_STROKE_SIZE,
                                    max: MAX_STROKE_SIZE,
                                    value_label_display: SliderValueLabelDisplay::Auto,
                                    ..SliderProps::default()
                                },
                                self.size as f32,
                            )
                            .on_change({
                                let editor = cx.entity();
                                move |value, _window, cx| {
                                    editor.update(cx, |editor, cx| {
                                        editor.size = f64::from(value);
                                        cx.notify();
                                    });
                                }
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_around()
                    .when(!eraser_mode, |row| {
                        row.child(color_field(
                            &t("settings:profile.draw.brush"),
                            InputColor::new(
                                "profile-draw-brush-color",
                                self.brush_color.clone(),
                                InputColorProps {
                                    size: SizeValue::Size(Size::Sm),
                                    ..InputColorProps::default()
                                },
                            )
                            .on_change({
                                let editor = cx.entity();
                                move |color, _window, cx| {
                                    editor.update(cx, |editor, cx| {
                                        editor.brush_color = color;
                                        cx.notify();
                                    });
                                }
                            }),
                        ))
                    })
                    .child(color_field(
                        &t("settings:profile.draw.background"),
                        InputColor::new(
                            "profile-draw-background-color",
                            self.background_color.clone(),
                            InputColorProps {
                                size: SizeValue::Size(Size::Sm),
                                ..InputColorProps::default()
                            },
                        )
                        .on_change({
                            let editor = cx.entity();
                            move |color, _window, cx| {
                                editor.update(cx, |editor, cx| {
                                    editor.background_color = color;
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            )
            .child(
                div()
                    .on_children_prepainted(move |children_bounds, _window, cx| {
                        if measured {
                            return;
                        }
                        let Some(bounds) = children_bounds.first() else {
                            return;
                        };
                        let width = (f32::from(bounds.size.width) - FRAME_BORDER * 2.0).floor();
                        if width > MIN_MEASURED_WIDTH {
                            editor.update(cx, |editor, cx| {
                                editor.canvas_size = Some(width);
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        div()
                            .w_full()
                            .aspect_ratio(1.0)
                            .rounded(px(CANVAS_RADIUS))
                            .overflow_hidden()
                            .border(px(FRAME_BORDER))
                            .border_color(gpui::hsla(0.0, 0.0, 1.0, 0.12))
                            .when_some(background, |frame, background| frame.bg(background))
                            .child(sketch_canvas),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(0.75))
                    .child(
                        small_button(
                            "profile-draw-undo",
                            &t("common:undo"),
                            Color::Neutral,
                            empty,
                        )
                        .on_click(cx.listener(
                            |editor, _event, _window, cx| {
                                editor.sketch.undo();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        small_button(
                            "profile-draw-redo",
                            &t("common:redo"),
                            Color::Neutral,
                            empty,
                        )
                        .on_click(cx.listener(
                            |editor, _event, _window, cx| {
                                editor.sketch.redo();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        small_button(
                            "profile-draw-clear",
                            &t("common:clear"),
                            Color::Danger,
                            empty,
                        )
                        .on_click(cx.listener(
                            |editor, _event, _window, cx| {
                                editor.sketch.clear();
                                editor.empty_canvas = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div().ml_auto().child(
                            small_button(
                                "profile-draw-apply",
                                &t("common:apply"),
                                Color::Primary,
                                false,
                            )
                            .on_click(cx.listener(|editor, _event, _window, cx| editor.apply(cx))),
                        ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;

    struct Host {
        editor: Entity<ProfileDrawEditor>,
        in_modal: bool,
    }

    impl Render for Host {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let content = div().w(px(480.0)).child(self.editor.clone());
            if self.in_modal {
                div().size_full().child(
                    mutualzz_ui::Modal::new("draw-test-modal", Rc::new(|_window, _cx| {}), content)
                        .show_close_button(false),
                )
            } else {
                div().size_full().child(content)
            }
        }
    }

    fn drawn_paths(cx: &mut TestAppContext, in_modal: bool) -> usize {
        cx.update(mutualzz_ui::init);
        let editor = cx.new(|_cx| ProfileDrawEditor::new(None, None));
        let host_editor = editor.clone();
        let (_view, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_window, _cx| Host {
            editor: host_editor,
            in_modal,
        });
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let bounds = editor
            .read_with(cx, |editor, _cx| editor.canvas_bounds.get())
            .expect("canvas was painted");
        let start = bounds.center();
        let end = start + point(px(40.0), px(30.0));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        cx.run_until_parked();
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        editor.read_with(cx, |editor, _cx| editor.sketch.current_paths().len())
    }

    #[gpui::test]
    fn drawing_records_a_stroke(cx: &mut TestAppContext) {
        assert_eq!(drawn_paths(cx, false), 1);
    }

    #[gpui::test]
    fn drawing_inside_a_modal_records_a_stroke(cx: &mut TestAppContext) {
        assert_eq!(drawn_paths(cx, true), 1);
    }
}
