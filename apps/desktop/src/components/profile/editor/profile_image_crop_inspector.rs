use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Entity, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, SharedString, Window, div, prelude::*, px,
};
use mutualzz_client::profile::image::{PROFILE_IMAGE_MAX_ZOOM, ProfileImageCrop};
use mutualzz_i18n::t;
use mutualzz_protocol::ProfileBlockContent;
use mutualzz_ui::{ActiveTheme, Slider, SliderProps, SliderValueLabelDisplay};
use mutualzz_ui_core::theme_spacing;

use crate::components::profile::blocks::media::{ProfileMedia, profile_media_image};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

const PREVIEW_MAX_HEIGHT: f32 = 200.0;
const PREVIEW_RADIUS: f32 = 8.0;
const NEUTRAL_SOFT_ALPHA: u8 = 10;
const MEDIA_ID: &str = "inspector-image-crop-media";
const MIN_OVERFLOW: f32 = 0.5;

#[derive(Debug, Clone, Copy)]
pub struct ImageCropPan {
    start: Point<Pixels>,
    origin_focus_x: f32,
    origin_focus_y: f32,
    overflow_x: f32,
    overflow_y: f32,
}

fn clamp_percent(value: f32) -> f64 {
    (f64::from(value.clamp(0.0, 100.0)) * 10.0).round() / 10.0
}

pub fn set_image_src(content: &mut ProfileBlockContent, next_src: String) {
    if let ProfileBlockContent::Image {
        src,
        focus_x,
        focus_y,
        zoom,
        ..
    } = content
    {
        if *src != next_src {
            *focus_x = None;
            *focus_y = None;
            *zoom = None;
        }
        *src = next_src;
    }
}

fn update_crop(
    state: &Entity<ProfileEditorState>,
    cx: &mut App,
    change: impl FnOnce(&mut Option<f64>, &mut Option<f64>, &mut Option<f64>),
) {
    state.update(cx, |state, cx| {
        state.update_selected_block(cx, |block| {
            if let ProfileBlockContent::Image {
                focus_x,
                focus_y,
                zoom,
                ..
            } = &mut block.content
            {
                change(focus_x, focus_y, zoom);
            }
        });
    });
}

fn pan_move(state: &Entity<ProfileEditorState>, position: Point<Pixels>, cx: &mut App) {
    let Some(pan) = state.read(cx).image_crop_pan else {
        return;
    };
    let next_x = (pan.overflow_x > MIN_OVERFLOW).then(|| {
        clamp_percent(
            pan.origin_focus_x - f32::from(position.x - pan.start.x) / pan.overflow_x * 100.0,
        )
    });
    let next_y = (pan.overflow_y > MIN_OVERFLOW).then(|| {
        clamp_percent(
            pan.origin_focus_y - f32::from(position.y - pan.start.y) / pan.overflow_y * 100.0,
        )
    });
    if next_x.is_none() && next_y.is_none() {
        return;
    }
    update_crop(state, cx, |focus_x, focus_y, _zoom| {
        if let Some(next_x) = next_x {
            *focus_x = Some(next_x);
        }
        if let Some(next_y) = next_y {
            *focus_y = Some(next_y);
        }
    });
}

fn end_pan(state: &Entity<ProfileEditorState>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.image_crop_pan = None;
        cx.notify();
    });
}

#[derive(IntoElement)]
pub struct ProfileImageCropInspector {
    state: Entity<ProfileEditorState>,
    media_url: SharedString,
    crop: ProfileImageCrop,
    aspect_ratio: f32,
}

impl ProfileImageCropInspector {
    pub fn new(
        state: &Entity<ProfileEditorState>,
        media_url: impl Into<SharedString>,
        crop: ProfileImageCrop,
        block_size: (f64, f64),
    ) -> Self {
        let (width, height) = block_size;
        Self {
            state: state.clone(),
            media_url: media_url.into(),
            crop,
            aspect_ratio: if height > 0.0 {
                (width / height) as f32
            } else {
                1.0
            },
        }
    }
}

impl RenderOnce for ProfileImageCropInspector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let crop = self.crop;
        let natural = profile_media_image(MEDIA_ID, &self.media_url, window, cx).map(|image| {
            let size = image.size(0);
            (size.width.0 as f32, size.height.0 as f32)
        });
        let preview_bounds = window
            .use_keyed_state("inspector-image-crop-bounds", cx, |_window, _cx| {
                Rc::new(Cell::new(None::<Bounds<Pixels>>))
            })
            .read(cx)
            .clone();
        let panning = self.state.read(cx).image_crop_pan.is_some();
        let neutral_soft =
            mutualzz_ui_core::with_alpha(cx.theme().colors.neutral, NEUTRAL_SOFT_ALPHA);

        let reset_state = self.state.clone();
        let on_reset: Option<InspectorAction> = (!crop.is_default()).then(|| {
            Rc::new(move |_window: &mut Window, cx: &mut App| {
                update_crop(&reset_state, cx, |focus_x, focus_y, zoom| {
                    *focus_x = None;
                    *focus_y = None;
                    *zoom = None;
                });
            }) as InspectorAction
        });

        let down_state = self.state.clone();
        let measured_bounds = preview_bounds.clone();
        let move_state = self.state.clone();
        let up_state = self.state.clone();
        let preview = div()
            .id("inspector-image-crop-preview")
            .relative()
            .w_full()
            .max_w(px(PREVIEW_MAX_HEIGHT * self.aspect_ratio))
            .aspect_ratio(self.aspect_ratio)
            .mx_auto()
            .overflow_hidden()
            .rounded(px(PREVIEW_RADIUS))
            .bg(neutral_soft)
            .cursor(if panning {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .child(
                ProfileMedia::new(MEDIA_ID, self.media_url.clone())
                    .crop(crop, px(PREVIEW_RADIUS))
                    .rounded(px(PREVIEW_RADIUS))
                    .size_full(),
            )
            .child(
                gpui::canvas(
                    move |bounds, _window, _cx| measured_bounds.set(Some(bounds)),
                    |_bounds, (), _window, _cx| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                let (Some(bounds), Some((natural_width, natural_height))) =
                    (preview_bounds.get(), natural)
                else {
                    return;
                };
                if natural_width <= 0.0 || natural_height <= 0.0 {
                    return;
                }
                let box_width = f32::from(bounds.size.width);
                let box_height = f32::from(bounds.size.height);
                let cover_scale = (box_width / natural_width).max(box_height / natural_height);
                down_state.update(cx, |state, cx| {
                    state.image_crop_pan = Some(ImageCropPan {
                        start: event.position,
                        origin_focus_x: crop.focus_x,
                        origin_focus_y: crop.focus_y,
                        overflow_x: natural_width * cover_scale * crop.zoom - box_width,
                        overflow_y: natural_height * cover_scale * crop.zoom - box_height,
                    });
                    cx.notify();
                });
                cx.stop_propagation();
            })
            .when(panning, |preview| {
                preview.child(
                    gpui::canvas(
                        |_bounds, _window, _cx| {},
                        move |_bounds, (), window, _cx| {
                            let move_state = move_state.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, _window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    pan_move(&move_state, event.position, cx);
                                },
                            );
                            let up_state = up_state.clone();
                            window.on_mouse_event(
                                move |_event: &MouseUpEvent, phase, _window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    end_pan(&up_state, cx);
                                },
                            );
                        },
                    )
                    .absolute()
                    .size_0(),
                )
            });

        let zoom_state = self.state.clone();
        let zoom_field = profile_inspector_field(
            InspectorField::new(
                "inspector-image-zoom",
                t("settings:profile.inspector.crop.zoom"),
            )
            .value(format!("{}%", (crop.zoom * 100.0).round())),
            Some(
                Slider::new(
                    "inspector-image-zoom-slider",
                    SliderProps {
                        min: 1.0,
                        max: PROFILE_IMAGE_MAX_ZOOM,
                        step: 0.05,
                        value_label_display: SliderValueLabelDisplay::Auto,
                        ..SliderProps::default()
                    },
                    crop.zoom,
                )
                .value_label_format(|value| format!("{}%", (value * 100.0).round()).into())
                .on_change(move |value, _window, cx| {
                    let next = (value != 1.0).then_some(f64::from(value));
                    update_crop(&zoom_state, cx, |_focus_x, _focus_y, zoom| *zoom = next);
                })
                .into_any_element(),
            ),
            cx,
        );

        profile_inspector_field(
            InspectorField::new(
                "inspector-image-crop",
                t("settings:profile.inspector.crop.title"),
            )
            .hint(t("settings:profile.inspector.crop.hint"))
            .on_reset(on_reset),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(preview)
                    .child(zoom_field)
                    .into_any_element(),
            ),
            cx,
        )
    }
}
