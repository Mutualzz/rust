use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Image, ImageFormat, ImageSource, MouseButton,
    MouseDownEvent, MouseMoveEvent, ObjectFit, PinchEvent, Pixels, Point, ScrollEvent,
    Subscription, Window, canvas, div, fill, img, point, prelude::*, px, rgb, rgba, size,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::{
    AreaSize, CropPosition, CroppedAreaPixels, MediaSize, ZoomRequest, crop_avatar_image,
    cropped_area_pixels, media_size, restrict_position, rotate_image_bytes, rotate_size,
    zoom_at_point,
};
use mutualzz_client::expressions::{
    EXPRESSION_CROP_SIZE, EXPRESSION_MAX_ZOOM, EXPRESSION_MIN_ZOOM, EXPRESSION_ZOOM_SPEED,
    EXPRESSION_ZOOM_STEP, sanitize_expression_name, sanitize_expression_name_input,
};
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_protocol::EXPRESSION_TYPE_STICKER;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, InputState, InputStateEvent,
    Modal, ModalCloseHandler, PaperProps, Slider, SliderProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, OverlaySurfaceRole, Responsive, SizeValue, SurfaceRole, Variant,
    breakpoint_for_width, theme_spacing,
};

use crate::components::button;
use crate::components::icon_button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::paper::{self, paper};
use crate::utils::pinch::PinchWheel;

const ASPECT: f64 = 1.0;
const GIF_CONTENT_TYPE: &str = "image/gif";
const PNG_CONTENT_TYPE: &str = "image/png";
const WHEEL_ZOOM_DIVISOR: f64 = 200.0;
const WHEEL_LINE_HEIGHT: f32 = 40.0;
const ROTATION_STEP: i32 = 90;
const FULL_TURN: i32 = 360;
const CHECKER_SQUARE: f32 = 8.0;
const CHECKER_BACKGROUND: u32 = 0x333333;
const OVERLAY_ALPHA: u32 = 0x0000_0080;
const CROP_BORDER_WIDTH: f32 = 2.0;
const PREVIEW_SIZE: f32 = 64.0;
const CLEAR_ICON_SIZE: f32 = 8.0;
const MODAL_RADIUS: f32 = 8.0;
const MODAL_MIN_HEIGHT: f32 = 400.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const EXTRA_SMALL_WIDTH_FRACTION: f32 = 0.9;
const CONTROLS_WIDTH_FRACTION: f32 = 0.75;
const CROPPER_SIZE: Responsive<f32> = Responsive {
    xs: 64.0,
    sm: Some(128.0),
    md: Some(512.0),
    lg: None,
    xl: None,
};
const MODAL_MIN_WIDTH: Responsive<f32> = Responsive {
    xs: 0.0,
    sm: Some(150.0),
    md: Some(200.0),
    lg: Some(800.0),
    xl: None,
};

#[derive(Clone)]
pub struct PendingExpression {
    pub id: String,
    pub bytes: Arc<Vec<u8>>,
    pub filename: String,
    pub content_type: String,
    pub expression_type: u8,
    pub name: String,
    pub space_id: Option<String>,
}

struct LoadedMedia {
    natural_width: f64,
    natural_height: f64,
    original: Arc<Image>,
    rotated: Arc<Image>,
}

struct DragStart {
    pointer: Point<Pixels>,
    crop: CropPosition,
}

pub struct ExpressionEditorState {
    pending: PendingExpression,
    media: Option<LoadedMedia>,
    crop: CropPosition,
    zoom: f64,
    rotation: i32,
    drag: Option<DragStart>,
    pinch: PinchWheel,
    creating: bool,
    name: Entity<InputState>,
    name_error: Option<gpui::SharedString>,
    cropper_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _subscription: Subscription,
}

impl ExpressionEditorState {
    fn new(pending: PendingExpression, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sticker = pending.expression_type == EXPRESSION_TYPE_STICKER;
        let name = cx.new(|cx| {
            InputState::new(cx).with_placeholder(if sticker {
                t("settings:expressions.stickerNamePlaceholder")
            } else {
                "expression_name".to_owned()
            })
        });
        let initial = sanitize_expression_name(&pending.name, pending.expression_type);
        name.update(cx, |input, cx| input.set_content(initial, window, cx));
        let expression_type = pending.expression_type;
        let subscription = cx.subscribe_in(
            &name,
            window,
            move |_state, input, _event: &InputStateEvent, window, cx| {
                let text = input.read(cx).text().to_owned();
                let sanitized = sanitize_expression_name_input(&text, expression_type);
                if sanitized != text {
                    input.update(cx, |input, cx| input.set_content(sanitized, window, cx));
                }
                cx.notify();
            },
        );
        let mut state = Self {
            pending,
            media: None,
            crop: CropPosition::default(),
            zoom: 1.0,
            rotation: 0,
            drag: None,
            pinch: PinchWheel::default(),
            creating: false,
            name_error: None,
            name,
            cropper_bounds: Rc::new(Cell::new(None)),
            _subscription: subscription,
        };
        state.load(cx);
        state
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let bytes = self.pending.bytes.clone();
        let rotation = self.rotation;
        let task = cx.background_spawn(async move {
            let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes.as_slice()))
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()?;
            let format = image::guess_format(&bytes).ok()?;
            let gpui_format = match format {
                image::ImageFormat::Gif => ImageFormat::Gif,
                image::ImageFormat::Jpeg => ImageFormat::Jpeg,
                image::ImageFormat::WebP => ImageFormat::Webp,
                _ => ImageFormat::Png,
            };
            let rotated = rotate_image_bytes(&bytes, rotation)?;
            Some((width, height, gpui_format, rotated))
        });
        let original_bytes = self.pending.bytes.clone();
        cx.spawn(async move |state, cx| {
            let Some((width, height, format, rotated)) = task.await else {
                return;
            };
            let _ = state.update(cx, |state, cx| {
                let rotated_image = if rotation.rem_euclid(FULL_TURN) == 0 {
                    Arc::new(Image::from_bytes(format, original_bytes.as_ref().clone()))
                } else {
                    Arc::new(Image::from_bytes(ImageFormat::Png, rotated))
                };
                state.media = Some(LoadedMedia {
                    natural_width: f64::from(width),
                    natural_height: f64::from(height),
                    original: Arc::new(Image::from_bytes(format, original_bytes.as_ref().clone())),
                    rotated: rotated_image,
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn media_size(&self, container: f32) -> Option<MediaSize> {
        let media = self.media.as_ref()?;
        Some(media_size(
            AreaSize {
                width: f64::from(container),
                height: f64::from(container),
            },
            media.natural_width,
            media.natural_height,
        ))
    }

    fn crop_area() -> AreaSize {
        AreaSize {
            width: EXPRESSION_CROP_SIZE,
            height: EXPRESSION_CROP_SIZE,
        }
    }

    fn cropped_area(&self, container: f32) -> Option<CroppedAreaPixels> {
        let media = self.media_size(container)?;
        Some(cropped_area_pixels(
            self.crop,
            &media,
            Self::crop_area(),
            ASPECT,
            self.zoom,
            f64::from(self.rotation),
        ))
    }

    fn set_zoom(&mut self, zoom: f64, container: f32, cx: &mut Context<Self>) {
        self.zoom = zoom.clamp(EXPRESSION_MIN_ZOOM, EXPRESSION_MAX_ZOOM);
        if let Some(media) = self.media_size(container) {
            self.crop = restrict_position(
                self.crop,
                &media,
                Self::crop_area(),
                self.zoom,
                f64::from(self.rotation),
            );
        }
        cx.notify();
    }

    fn rotate(&mut self, cx: &mut Context<Self>) {
        self.rotation = if self.rotation == FULL_TURN {
            0
        } else {
            self.rotation + ROTATION_STEP
        };
        self.load(cx);
        cx.notify();
    }

    fn drag_to(&mut self, pointer: Point<Pixels>, container: f32, cx: &mut Context<Self>) {
        let (Some(drag), Some(media)) = (self.drag.as_ref(), self.media_size(container)) else {
            return;
        };
        let requested = CropPosition {
            x: drag.crop.x + f64::from(f32::from(pointer.x - drag.pointer.x)),
            y: drag.crop.y + f64::from(f32::from(pointer.y - drag.pointer.y)),
        };
        self.crop = restrict_position(
            requested,
            &media,
            Self::crop_area(),
            self.zoom,
            f64::from(self.rotation),
        );
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, container: f32, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE_HEIGHT));
        self.zoom_by(f64::from(f32::from(delta.y)), event.position, container, cx);
    }

    fn pinch(&mut self, event: &PinchEvent, container: f32, cx: &mut Context<Self>) {
        let wheel_pixels = self.pinch.wheel_pixels(event);
        self.zoom_by(wheel_pixels, event.position, container, cx);
    }

    fn zoom_by(
        &mut self,
        wheel_pixels: f64,
        pointer: Point<Pixels>,
        container: f32,
        cx: &mut Context<Self>,
    ) {
        let (Some(media), Some(bounds)) = (self.media_size(container), self.cropper_bounds.get())
        else {
            return;
        };
        let (position, zoom) = zoom_at_point(
            ZoomRequest {
                crop: self.crop,
                zoom: self.zoom,
                new_zoom: self.zoom + wheel_pixels * EXPRESSION_ZOOM_SPEED / WHEEL_ZOOM_DIVISOR,
                point: CropPosition {
                    x: f64::from(f32::from(pointer.x - bounds.left())),
                    y: f64::from(f32::from(pointer.y - bounds.top())),
                },
                container: AreaSize {
                    width: f64::from(container),
                    height: f64::from(container),
                },
                min_zoom: EXPRESSION_MIN_ZOOM,
                max_zoom: EXPRESSION_MAX_ZOOM,
            },
            &media,
            Self::crop_area(),
            f64::from(self.rotation),
        );
        self.crop = position;
        self.zoom = zoom;
        cx.notify();
    }

    fn finish(
        &mut self,
        container: f32,
        rest: RestClient,
        on_done: ModalCloseHandler,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(area) = self.cropped_area(container) else {
            return;
        };
        let name =
            sanitize_expression_name(self.name.read(cx).text(), self.pending.expression_type);
        if name.is_empty() {
            self.name_error = Some(t("settings:expressions.nameEmpty").into());
            cx.notify();
            return;
        }
        let pending = self.pending.clone();
        let rotation = self.rotation;
        let is_gif = pending.content_type == GIF_CONTENT_TYPE;
        self.creating = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            let file = if is_gif {
                AvatarFile {
                    bytes: pending.bytes.as_ref().clone(),
                    filename: pending.filename,
                    content_type: pending.content_type,
                }
            } else {
                AvatarFile {
                    bytes: crop_avatar_image(&pending.bytes, &area, rotation)?,
                    filename: pending.filename,
                    content_type: PNG_CONTENT_TYPE.to_owned(),
                }
            };
            rest.create_expression(
                file,
                &name,
                pending.expression_type,
                pending.space_id.as_deref(),
                is_gif.then_some(area),
            )
            .await
        });
        cx.spawn_in(window, async move |state, cx| {
            let result = request.await;
            let _ = state.update_in(cx, |state, window, cx| {
                state.creating = false;
                match result {
                    Ok(_) => {
                        state.name_error = None;
                        on_done(window, cx);
                    }
                    Err(error) => {
                        if let Some(message) = error
                            .downcast_ref::<mutualzz_client::RestError>()
                            .and_then(|rest_error| rest_error.field("name"))
                        {
                            state.name_error = Some(message.to_owned().into());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn checkerboard(surface: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            window.paint_quad(fill(bounds, rgb(CHECKER_BACKGROUND)));
            let columns = (f32::from(bounds.size.width) / CHECKER_SQUARE).ceil() as i32;
            let rows = (f32::from(bounds.size.height) / CHECKER_SQUARE).ceil() as i32;
            for row in 0..rows {
                for column in 0..columns {
                    if (row + column) % 2 != 0 {
                        continue;
                    }
                    window.paint_quad(fill(
                        Bounds::new(
                            point(
                                bounds.left() + px(column as f32 * CHECKER_SQUARE),
                                bounds.top() + px(row as f32 * CHECKER_SQUARE),
                            ),
                            size(px(CHECKER_SQUARE), px(CHECKER_SQUARE)),
                        ),
                        surface,
                    ));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

fn preview_box(state: &ExpressionEditorState, container: f32) -> AnyElement {
    let (Some(media), Some(area)) = (state.media.as_ref(), state.cropped_area(container)) else {
        return div().into_any_element();
    };
    if area.width <= 0 || area.height <= 0 {
        return div().into_any_element();
    }
    let scale_x = f64::from(PREVIEW_SIZE) / area.width as f64;
    let scale_y = f64::from(PREVIEW_SIZE) / area.height as f64;
    div()
        .relative()
        .flex()
        .flex_none()
        .size(px(PREVIEW_SIZE))
        .overflow_hidden()
        .child(
            img(ImageSource::Image(media.original.clone()))
                .absolute()
                .left(px((-(area.x as f64) * scale_x) as f32))
                .top(px((-(area.y as f64) * scale_y) as f32))
                .w(px((media.natural_width * scale_x) as f32))
                .h(px((media.natural_height * scale_y) as f32))
                .object_fit(ObjectFit::Fill),
        )
        .into_any_element()
}

pub struct ExpressionEditorProps {
    pub pending: PendingExpression,
    pub rest: RestClient,
    pub on_close: ModalCloseHandler,
}

pub fn expression_editor(
    props: ExpressionEditorProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ExpressionEditorProps {
        pending,
        rest,
        on_close,
    } = props;
    let key = gpui::SharedString::from(format!("expression-editor-{}", pending.id));
    let sticker = pending.expression_type == EXPRESSION_TYPE_STICKER;
    let state = window.use_keyed_state(key, cx, move |window, cx| {
        ExpressionEditorState::new(pending, window, cx)
    });
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let container = CROPPER_SIZE.resolve(breakpoint);
    let theme = cx.theme().clone();
    let snapshot = state.read(cx);
    let creating = snapshot.creating;
    let zoom = snapshot.zoom;
    let name_input = snapshot.name.clone();
    let name_error = snapshot.name_error.clone();
    let has_name = !name_input.read(cx).text().trim().is_empty();
    let preview = preview_box(snapshot, container);

    let media_layer = snapshot
        .media
        .as_ref()
        .zip(snapshot.media_size(container))
        .map(|(media, media_size)| {
            let rotation = f64::from(snapshot.rotation);
            let crop = restrict_position(
                snapshot.crop,
                &media_size,
                ExpressionEditorState::crop_area(),
                snapshot.zoom,
                rotation,
            );
            let shown = rotate_size(media_size.width, media_size.height, rotation);
            let image_width = shown.width * snapshot.zoom;
            let image_height = shown.height * snapshot.zoom;
            img(ImageSource::Image(media.rotated.clone()))
                .absolute()
                .left(px(
                    (f64::from(container) / 2.0 + crop.x - image_width / 2.0) as f32,
                ))
                .top(px(
                    (f64::from(container) / 2.0 + crop.y - image_height / 2.0) as f32,
                ))
                .w(px(image_width as f32))
                .h(px(image_height as f32))
                .object_fit(ObjectFit::Fill)
        });
    let crop_offset = (f64::from(container) - EXPRESSION_CROP_SIZE) / 2.0;
    let ring = f64::from(container) * 2.0;
    let bounds_cell = snapshot.cropper_bounds.clone();
    let down_state = state.clone();
    let move_state = state.clone();
    let up_state = state.clone();
    let up_out_state = state.clone();
    let wheel_state = state.clone();
    let pinch_state = state.clone();
    let cropper = div()
        .on_children_prepainted(move |bounds, _window, _cx| {
            bounds_cell.set(bounds.first().copied());
        })
        .child(
            div()
                .id("expression-cropper")
                .relative()
                .flex()
                .flex_none()
                .size(px(container))
                .overflow_hidden()
                .when(creating, |cropper| cropper.opacity(0.6))
                .child(checkerboard(theme.colors.surface.solid()))
                .children(media_layer)
                .child(
                    div()
                        .absolute()
                        .left(px((crop_offset - ring) as f32))
                        .top(px((crop_offset - ring) as f32))
                        .w(px((EXPRESSION_CROP_SIZE + ring * 2.0) as f32))
                        .h(px((EXPRESSION_CROP_SIZE + ring * 2.0) as f32))
                        .border(px(ring as f32))
                        .border_color(rgba(OVERLAY_ALPHA)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(crop_offset as f32))
                        .top(px(crop_offset as f32))
                        .w(px(EXPRESSION_CROP_SIZE as f32))
                        .h(px(EXPRESSION_CROP_SIZE as f32))
                        .border(px(CROP_BORDER_WIDTH))
                        .border_color(theme.colors.neutral),
                )
                .when(!creating, |cropper| {
                    cropper
                        .cursor_move()
                        .on_mouse_down(
                            MouseButton::Left,
                            move |event: &MouseDownEvent, _window, cx| {
                                down_state.update(cx, |state, _cx| {
                                    state.drag = Some(DragStart {
                                        pointer: event.position,
                                        crop: state.crop,
                                    });
                                });
                            },
                        )
                        .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                            move_state.update(cx, |state, cx| {
                                if state.drag.is_some() {
                                    state.drag_to(event.position, container, cx);
                                }
                            });
                        })
                        .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
                            up_state.update(cx, |state, _cx| state.drag = None);
                        })
                        .on_mouse_up_out(MouseButton::Left, move |_event, _window, cx| {
                            up_out_state.update(cx, |state, _cx| state.drag = None);
                        })
                        .on_scroll(move |event: &ScrollEvent, _window, cx| {
                            wheel_state.update(cx, |state, cx| state.wheel(event, container, cx));
                        })
                        .on_pinch(move |event: &PinchEvent, _window, cx| {
                            pinch_state.update(cx, |state, cx| state.pinch(event, container, cx));
                        })
                }),
        );

    let rotate_state = state.clone();
    let minus_state = state.clone();
    let slider_state = state.clone();
    let plus_state = state.clone();
    let controls = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(theme_spacing(5.0))
        .mt(theme_spacing(1.25))
        .w(px(container * CONTROLS_WIDTH_FRACTION))
        .child(
            div().flex().flex_row().gap(theme_spacing(0.5)).child(
                IconButton::new(
                    "expression-rotate",
                    Icon::new(IconName::ArrowClockwise),
                    icon_button::default_props(cx),
                )
                .on_click(move |_event, _window, cx| {
                    rotate_state.update(cx, |state, cx| state.rotate(cx));
                }),
            ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .items_center()
                .gap(theme_spacing(3.75))
                .child(
                    IconButton::new(
                        "expression-zoom-out",
                        Icon::new(IconName::MagnifyingGlassMinus),
                        icon_button::default_props(cx),
                    )
                    .on_click(move |_event, _window, cx| {
                        minus_state.update(cx, |state, cx| {
                            if state.zoom > EXPRESSION_MIN_ZOOM {
                                state.set_zoom(state.zoom - EXPRESSION_ZOOM_STEP, container, cx);
                            }
                        });
                    }),
                )
                .child(
                    div().flex_1().child(
                        Slider::new(
                            "expression-zoom",
                            SliderProps {
                                min: EXPRESSION_MIN_ZOOM as f32,
                                max: EXPRESSION_MAX_ZOOM as f32,
                                step: EXPRESSION_ZOOM_STEP as f32,
                                ..SliderProps::default()
                            },
                            zoom as f32,
                        )
                        .on_change(move |value, _window, cx| {
                            slider_state.update(cx, |state, cx| {
                                state.set_zoom(f64::from(value), container, cx)
                            });
                        }),
                    ),
                )
                .child(
                    IconButton::new(
                        "expression-zoom-in",
                        Icon::new(IconName::MagnifyingGlassPlus),
                        icon_button::default_props(cx),
                    )
                    .on_click(move |_event, _window, cx| {
                        plus_state.update(cx, |state, cx| {
                            if state.zoom < EXPRESSION_MAX_ZOOM {
                                state.set_zoom(state.zoom + EXPRESSION_ZOOM_STEP, container, cx);
                            }
                        });
                    }),
                ),
        );

    let clear_input = name_input.clone();
    let clear_button = has_name.then(|| {
        IconButton::new(
            "expression-name-clear",
            Icon::new(IconName::X),
            IconButtonProps {
                variant: Variant::Outlined,
                size: SizeValue::Pixels(CLEAR_ICON_SIZE),
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, window, cx| {
            clear_input.update(cx, |input, cx| input.set_content("", window, cx));
        })
        .into_any_element()
    });
    let finish_state = state.clone();
    let finish_close = on_close.clone();
    let viewport_width = f32::from(window.viewport_size().width);
    let min_width = if breakpoint == Breakpoint::Xs {
        viewport_width * EXTRA_SMALL_WIDTH_FRACTION
    } else {
        MODAL_MIN_WIDTH.resolve(breakpoint)
    };
    let content = paper(
        PaperProps {
            elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .justify_between()
    .gap(theme_spacing(2.5))
    .rounded(px(MODAL_RADIUS))
    .min_w(px(min_width))
    .min_h(px(MODAL_MIN_HEIGHT))
    .w_full()
    .px(theme_spacing(5.0))
    .py(theme_spacing(2.5))
    .child(
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .w_full()
            .items_center()
            .justify_center()
            .child(cropper)
            .child(controls),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(0.75))
                    .child(t("settings:profile.preview"))
                    .child(preview),
            )
            .child(input_with_label(
                InputWithLabelProps {
                    id: "expression-name".into(),
                    label: if sticker {
                        t("settings:expressions.stickerName").into()
                    } else {
                        t("settings:expressions.expressionName").into()
                    },
                    description: None,
                    required: false,
                    api_error: name_error,
                    disabled: false,
                    end_decorator: clear_button,
                },
                &name_input,
                window,
                cx,
            ))
            .child(
                div().flex().flex_row().gap(theme_spacing(1.25)).child(
                    Button::new(
                        "expression-finish",
                        t("common:finish"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            full_width: true,
                            disabled: creating,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| {
                        let rest = rest.clone();
                        let on_done = finish_close.clone();
                        finish_state.update(cx, |state, cx| {
                            state.finish(container, rest, on_done, window, cx);
                        });
                    }),
                ),
            ),
    );
    Modal::new("expression-editor", on_close, content).into_any_element()
}
