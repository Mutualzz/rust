use std::cell::Cell;
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Image, ImageFormat, ImageSource, MouseButton,
    MouseDownEvent, MouseMoveEvent, ObjectFit, PinchEvent, Pixels, Point, ScrollEvent,
    SharedString, div, img, prelude::*, px, rgba,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::avatar::{
    AreaSize, CropPosition, CroppedAreaPixels, MediaSize, ZoomRequest, crop_size,
    cropped_area_pixels, media_size, restrict_position, rotate_image_bytes, rotate_size,
    zoom_at_point,
};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, Slider, SliderProps};
use mutualzz_ui_core::{Size, SizeValue};

use crate::components::icon_button;
use crate::utils::pinch::PinchWheel;

pub const ACCEPTED_EXTENSIONS: [(&str, &str, ImageFormat); 5] = [
    ("png", "image/png", ImageFormat::Png),
    ("gif", "image/gif", ImageFormat::Gif),
    ("webp", "image/webp", ImageFormat::Webp),
    ("jpeg", "image/jpeg", ImageFormat::Jpeg),
    ("jpg", "image/jpeg", ImageFormat::Jpeg),
];
pub const GIF_CONTENT_TYPE: &str = "image/gif";
pub const MIN_ZOOM: f64 = 1.0;
const MAX_ZOOM: f64 = 3.0;
const ZOOM_STEP: f32 = 0.01;
const WHEEL_ZOOM_DIVISOR: f64 = 200.0;
const WHEEL_LINE_HEIGHT: f32 = 40.0;
const ROTATION_STEP: i32 = 90;
const ASPECT: f64 = 1.0;
const CROP_BORDER_WIDTH: f32 = 2.0;
const OVERLAY_ALPHA: u32 = 0x0000_0080;
const DISABLED_OPACITY: f32 = 0.6;

pub struct CropperImage {
    pub bytes: Arc<Vec<u8>>,
    pub filename: String,
    pub content_type: &'static str,
    pub format: ImageFormat,
    natural_width: f64,
    natural_height: f64,
    preview: Arc<Image>,
}

struct DragStart {
    pointer: Point<Pixels>,
    crop: CropPosition,
}

pub struct ImageCropperState {
    pub file: Option<CropperImage>,
    pub crop: CropPosition,
    pub zoom: f64,
    pub rotation: i32,
    drag: Option<DragStart>,
    pinch: PinchWheel,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

pub fn accepted_type(path: &std::path::Path) -> Option<(&'static str, ImageFormat)> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    ACCEPTED_EXTENSIONS
        .iter()
        .find(|(accepted, _, _)| *accepted == extension)
        .map(|(_, content_type, format)| (*content_type, *format))
}

impl ImageCropperState {
    pub fn new() -> Self {
        Self {
            file: None,
            crop: CropPosition::default(),
            zoom: MIN_ZOOM,
            rotation: 0,
            drag: None,
            pinch: PinchWheel::default(),
            bounds: Rc::new(Cell::new(None)),
        }
    }

    fn container(size: f32) -> AreaSize {
        AreaSize {
            width: f64::from(size),
            height: f64::from(size),
        }
    }

    fn media(&self, size: f32) -> Option<MediaSize> {
        let file = self.file.as_ref()?;
        Some(media_size(
            Self::container(size),
            file.natural_width,
            file.natural_height,
        ))
    }

    pub fn cropped_area(&self, size: f32) -> Option<CroppedAreaPixels> {
        let media = self.media(size)?;
        let rotation = f64::from(self.rotation);
        let crop = crop_size(&media, Self::container(size), ASPECT, rotation);
        Some(cropped_area_pixels(
            self.crop, &media, crop, ASPECT, self.zoom, rotation,
        ))
    }

    pub fn is_adjusted(&self) -> bool {
        self.crop.x != 0.0 || self.crop.y != 0.0 || self.zoom != MIN_ZOOM || self.rotation != 0
    }

    pub fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some((content_type, format)) = accepted_type(&path) else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("image")
            .to_owned();
        let task = cx.background_spawn(async move {
            let bytes = std::fs::read(&path).ok()?;
            let (width, height) = image::ImageReader::new(Cursor::new(&bytes))
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()?;
            Some((bytes, width, height))
        });
        cx.spawn(async move |state, cx| {
            let Some((bytes, width, height)) = task.await else {
                return;
            };
            let _ = state.update(cx, |state, cx| {
                state.file = Some(CropperImage {
                    preview: Arc::new(Image::from_bytes(format, bytes.clone())),
                    bytes: Arc::new(bytes),
                    filename,
                    content_type,
                    format,
                    natural_width: f64::from(width),
                    natural_height: f64::from(height),
                });
                state.crop = CropPosition::default();
                state.zoom = MIN_ZOOM;
                state.rotation = 0;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.file = None;
        self.crop = CropPosition::default();
        self.zoom = MIN_ZOOM;
        self.rotation = 0;
        self.drag = None;
        cx.notify();
    }

    fn rotate(&mut self, size: f32, cx: &mut Context<Self>) {
        self.rotation += ROTATION_STEP;
        let rotation = self.rotation;
        if let Some(media) = self.media(size) {
            let crop = crop_size(&media, Self::container(size), ASPECT, f64::from(rotation));
            self.crop = restrict_position(self.crop, &media, crop, self.zoom, f64::from(rotation));
        }
        cx.notify();
        let Some(file) = self.file.as_ref() else {
            return;
        };
        let bytes = file.bytes.clone();
        let format = file.format;
        let task = cx.background_spawn(async move {
            if rotation.rem_euclid(360) == 0 {
                return Some((format, bytes.as_ref().clone()));
            }
            rotate_image_bytes(&bytes, rotation).map(|rotated| (ImageFormat::Png, rotated))
        });
        cx.spawn(async move |state, cx| {
            let Some((format, preview)) = task.await else {
                return;
            };
            let _ = state.update(cx, |state, cx| {
                if state.rotation == rotation
                    && let Some(file) = state.file.as_mut()
                {
                    file.preview = Arc::new(Image::from_bytes(format, preview));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn set_zoom(&mut self, zoom: f64, size: f32, cx: &mut Context<Self>) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if let Some(media) = self.media(size) {
            let rotation = f64::from(self.rotation);
            let crop = crop_size(&media, Self::container(size), ASPECT, rotation);
            self.crop = restrict_position(self.crop, &media, crop, self.zoom, rotation);
        }
        cx.notify();
    }

    fn drag_to(&mut self, pointer: Point<Pixels>, size: f32, cx: &mut Context<Self>) {
        let (Some(drag), Some(media)) = (self.drag.as_ref(), self.media(size)) else {
            return;
        };
        let rotation = f64::from(self.rotation);
        let crop = crop_size(&media, Self::container(size), ASPECT, rotation);
        let requested = CropPosition {
            x: drag.crop.x + f64::from(f32::from(pointer.x - drag.pointer.x)),
            y: drag.crop.y + f64::from(f32::from(pointer.y - drag.pointer.y)),
        };
        self.crop = restrict_position(requested, &media, crop, self.zoom, rotation);
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, size: f32, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE_HEIGHT));
        self.zoom_by(f64::from(f32::from(delta.y)), event.position, size, cx);
    }

    fn pinch(&mut self, event: &PinchEvent, size: f32, cx: &mut Context<Self>) {
        let wheel_pixels = self.pinch.wheel_pixels(event);
        self.zoom_by(wheel_pixels, event.position, size, cx);
    }

    fn zoom_by(
        &mut self,
        wheel_pixels: f64,
        pointer: Point<Pixels>,
        size: f32,
        cx: &mut Context<Self>,
    ) {
        let (Some(media), Some(bounds)) = (self.media(size), self.bounds.get()) else {
            return;
        };
        let rotation = f64::from(self.rotation);
        let container = Self::container(size);
        let crop = crop_size(&media, container, ASPECT, rotation);
        let (position, zoom) = zoom_at_point(
            ZoomRequest {
                crop: self.crop,
                zoom: self.zoom,
                new_zoom: self.zoom + wheel_pixels / WHEEL_ZOOM_DIVISOR,
                point: CropPosition {
                    x: f64::from(f32::from(pointer.x - bounds.left())),
                    y: f64::from(f32::from(pointer.y - bounds.top())),
                },
                container,
                min_zoom: MIN_ZOOM,
                max_zoom: MAX_ZOOM,
            },
            &media,
            crop,
            rotation,
        );
        self.crop = position;
        self.zoom = zoom;
        cx.notify();
    }
}

impl Default for ImageCropperState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CropShape {
    Round,
    Rect,
}

pub struct ImageCropperProps {
    pub id: SharedString,
    pub size: f32,
    pub shape: CropShape,
    pub disabled: bool,
    pub zoom_label: bool,
    pub container_radius: Option<f32>,
    pub slider_size: Size,
    pub rotate_icon_size: Option<f32>,
}

pub fn image_cropper(
    state: &Entity<ImageCropperState>,
    props: &ImageCropperProps,
    cx: &App,
) -> Option<AnyElement> {
    let theme = cx.theme().clone();
    let snapshot = state.read(cx);
    let file = snapshot.file.as_ref()?;
    let size = props.size;
    let disabled = props.disabled;
    let media = snapshot.media(size)?;
    let rotation = f64::from(snapshot.rotation);
    let crop = crop_size(&media, ImageCropperState::container(size), ASPECT, rotation);
    let shown = rotate_size(media.width, media.height, rotation);
    let image_width = shown.width * snapshot.zoom;
    let image_height = shown.height * snapshot.zoom;
    let left = f64::from(size) / 2.0 + snapshot.crop.x - image_width / 2.0;
    let top = f64::from(size) / 2.0 + snapshot.crop.y - image_height / 2.0;
    let ring = f64::from(size) * 2.0;
    let round = props.shape == CropShape::Round;
    let bounds_cell = snapshot.bounds.clone();
    let down_state = state.clone();
    let move_state = state.clone();
    let up_state = state.clone();
    let up_out_state = state.clone();
    let wheel_state = state.clone();
    let pinch_state = state.clone();
    Some(
        div()
            .on_children_prepainted(move |bounds, _window, _cx| {
                bounds_cell.set(bounds.first().copied());
            })
            .child(
                div()
                    .id(props.id.clone())
                    .relative()
                    .flex()
                    .flex_none()
                    .size(px(size))
                    .overflow_hidden()
                    .when_some(props.container_radius, |cropper, radius| {
                        cropper.rounded(px(radius))
                    })
                    .bg(theme.colors.surface.solid())
                    .when(disabled, |cropper| cropper.opacity(DISABLED_OPACITY))
                    .when(!disabled, |cropper| {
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
                                        state.drag_to(event.position, size, cx);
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
                                wheel_state.update(cx, |state, cx| state.wheel(event, size, cx));
                            })
                            .on_pinch(move |event: &PinchEvent, _window, cx| {
                                pinch_state.update(cx, |state, cx| state.pinch(event, size, cx));
                            })
                    })
                    .child(
                        img(ImageSource::Image(file.preview.clone()))
                            .absolute()
                            .left(px(left as f32))
                            .top(px(top as f32))
                            .w(px(image_width as f32))
                            .h(px(image_height as f32))
                            .object_fit(ObjectFit::Fill),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(((f64::from(size) - crop.width) / 2.0 - ring) as f32))
                            .top(px(((f64::from(size) - crop.height) / 2.0 - ring) as f32))
                            .w(px((crop.width + ring * 2.0) as f32))
                            .h(px((crop.height + ring * 2.0) as f32))
                            .when(round, |overlay| overlay.rounded_full())
                            .border(px(ring as f32))
                            .border_color(rgba(OVERLAY_ALPHA)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(((f64::from(size) - crop.width) / 2.0) as f32))
                            .top(px(((f64::from(size) - crop.height) / 2.0) as f32))
                            .w(px(crop.width as f32))
                            .h(px(crop.height as f32))
                            .when(round, |frame| frame.rounded_full())
                            .border(px(CROP_BORDER_WIDTH))
                            .border_color(theme.colors.neutral),
                    ),
            )
            .into_any_element(),
    )
}

pub fn zoom_slider(
    state: &Entity<ImageCropperState>,
    props: &ImageCropperProps,
    cx: &App,
) -> AnyElement {
    let zoom = state.read(cx).zoom;
    let size = props.size;
    let slider_state = state.clone();
    Slider::new(
        SharedString::from(format!("{}-zoom", props.id)),
        SliderProps {
            min: MIN_ZOOM as f32,
            max: MAX_ZOOM as f32,
            step: ZOOM_STEP,
            size: SizeValue::Size(props.slider_size),
            disabled: props.disabled,
            value_label_display: if props.zoom_label {
                mutualzz_ui::SliderValueLabelDisplay::Auto
            } else {
                mutualzz_ui::SliderValueLabelDisplay::Off
            },
            ..SliderProps::default()
        },
        zoom as f32,
    )
    .value_label_format(|value| SharedString::from(format!("{value:.2}x")))
    .on_change(move |value, _window, cx| {
        slider_state.update(cx, |state, cx| state.set_zoom(f64::from(value), size, cx));
    })
    .into_any_element()
}

pub fn magnifier() -> AnyElement {
    Icon::new(IconName::MagnifyingGlass).into_any_element()
}

pub fn sized_magnifier(size: f32) -> AnyElement {
    Icon::new(IconName::MagnifyingGlass)
        .size(px(size))
        .into_any_element()
}

pub fn rotate_button(
    state: &Entity<ImageCropperState>,
    props: &ImageCropperProps,
    cx: &App,
) -> AnyElement {
    let size = props.size;
    let rotate_state = state.clone();
    IconButton::new(
        SharedString::from(format!("{}-rotate", props.id)),
        Icon::new(IconName::ArrowClockwise),
        IconButtonProps {
            size: props
                .rotate_icon_size
                .map_or(SizeValue::Size(Size::Sm), SizeValue::Pixels),
            disabled: props.disabled,
            ..icon_button::default_props(cx)
        },
    )
    .aria_label(t("settings:profile.avatar.upload.rotate"))
    .on_click(move |_event, _window, cx| {
        rotate_state.update(cx, |state, cx| state.rotate(size, cx));
    })
    .into_any_element()
}
