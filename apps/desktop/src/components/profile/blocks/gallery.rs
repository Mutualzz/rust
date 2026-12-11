use mutualzz_i18n::t;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Entity, Hsla, ObjectFit, SharedString, Task,
    Window, div, ease_in_out, hsla, prelude::*, rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::profile::image::resolve_profile_image_block_url;
use mutualzz_protocol::ProfileGalleryImage;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::{SizeValue, TypographyLevel, Variant, parse_css_color};

use super::media::ProfileMedia;
use super::{BlockContext, BlockFrame, BlockScale, element_key, full_block};
use crate::components::icon_button;

const SLIDESHOW_INTERVAL: Duration = Duration::from_millis(4000);
const SLIDESHOW_FADE: Duration = Duration::from_millis(600);
const DEFAULT_BACKGROUND: u32 = 0x00000026;
const GAP: f32 = 1.0;
const DOT_SIZE: f32 = 8.0;
const DOT_GAP: f32 = 1.5;
const DOT_BOTTOM: f32 = 2.0;
const INACTIVE_DOT_OPACITY: f32 = 0.45;
const ARROW_INSET: f32 = 2.0;
const ARROW_ICON_SIZE: f32 = 16.0;
const EMPTY_ICON_SIZE: f32 = 28.0;
const EMPTY_ICON_OPACITY: f32 = 0.5;
const EMPTY_GAP: f32 = 1.5;
const THUMBNAIL_RADIUS: f32 = 4.0;
const INACTIVE_THUMBNAIL_OPACITY: f32 = 0.6;
const FEATURED_MAIN_FLEX: f32 = 3.0;

struct GalleryState {
    active_index: usize,
    previous_index: Option<usize>,
    transition: u64,
    paused: bool,
    slideshow: Option<(usize, Task<()>)>,
}

impl GalleryState {
    fn new() -> Self {
        Self {
            active_index: 0,
            previous_index: None,
            transition: 0,
            paused: false,
            slideshow: None,
        }
    }

    fn go_to(&mut self, index: usize, image_count: usize) {
        if image_count == 0 {
            return;
        }
        let next = index % image_count;
        let current = self.active_index.min(image_count - 1);
        if next == current {
            return;
        }
        self.previous_index = Some(current);
        self.active_index = next;
        self.transition += 1;
    }

    fn sync_slideshow(&mut self, auto_advance: bool, image_count: usize, cx: &mut Context<Self>) {
        let running_for = self.slideshow.as_ref().map(|(count, _task)| *count);
        if !auto_advance {
            self.slideshow = None;
            return;
        }
        if running_for == Some(image_count) {
            return;
        }
        let task = cx.spawn(async move |state, cx| {
            loop {
                cx.background_executor().timer(SLIDESHOW_INTERVAL).await;
                let updated = state.update(cx, |state, cx| {
                    let next = state.active_index.min(image_count - 1) + 1;
                    state.go_to(next, image_count);
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        });
        self.slideshow = Some((image_count, task));
    }
}

fn white(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

fn media(key: &SharedString, slot: &str, url: &str) -> ProfileMedia {
    ProfileMedia::new(
        SharedString::from(format!("{key}-media-{slot}")),
        url.to_owned(),
    )
    .object_fit(ObjectFit::Cover)
}

fn filling_media(key: &SharedString, slot: &str, url: &str) -> gpui::Div {
    div()
        .flex()
        .size_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .child(media(key, slot, url).size_full())
}

fn dots(
    state: &Entity<GalleryState>,
    count: usize,
    active: usize,
    key: &SharedString,
    scale: BlockScale,
) -> gpui::Div {
    div()
        .absolute()
        .bottom(scale.spacing(DOT_BOTTOM))
        .left_0()
        .right_0()
        .flex()
        .flex_row()
        .justify_center()
        .gap(scale.spacing(DOT_GAP))
        .children((0..count).map(|index| {
            let state = state.clone();
            div()
                .id(SharedString::from(format!("{key}-dot-{index}")))
                .size(scale.px(DOT_SIZE))
                .rounded_full()
                .cursor_pointer()
                .bg(white(1.0))
                .opacity(if index == active {
                    1.0
                } else {
                    INACTIVE_DOT_OPACITY
                })
                .on_click(move |_event, _window, cx| {
                    state.update(cx, |state, cx| {
                        state.go_to(index, count);
                        cx.notify();
                    });
                })
        }))
}

fn arrow(
    state: &Entity<GalleryState>,
    count: usize,
    active: usize,
    forward: bool,
    key: &SharedString,
    scale: BlockScale,
    cx: &App,
) -> gpui::Div {
    let state = state.clone();
    let button = IconButton::new(
        SharedString::from(format!(
            "{key}-{}",
            if forward { "next" } else { "previous" }
        )),
        Icon::new(if forward {
            IconName::CaretRight
        } else {
            IconName::CaretLeft
        })
        .weight(Weight::Bold),
        IconButtonProps {
            size: SizeValue::Pixels(ARROW_ICON_SIZE * scale.0),
            variant: Variant::Soft,
            padding: scale.px(4.0),
            ..icon_button::default_props(cx)
        },
    )
    .aria_label(t(if forward {
        "settings:profile.gallery.next"
    } else {
        "settings:profile.gallery.previous"
    }))
    .on_click(move |_event, _window, cx| {
        let target = if forward {
            active + 1
        } else {
            active + count - 1
        };
        state.update(cx, |state, cx| {
            state.go_to(target, count);
            cx.notify();
        });
    });
    let edge = div().absolute().top_0().bottom_0().flex().items_center();
    if forward {
        edge.right(scale.spacing(ARROW_INSET)).child(button)
    } else {
        edge.left(scale.spacing(ARROW_INSET)).child(button)
    }
}

pub fn gallery_block(
    images: &[ProfileGalleryImage],
    layout: Option<&str>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let key = element_key(context, "gallery");
    let layout = layout.unwrap_or("grid");
    let urls: Vec<String> = images
        .iter()
        .filter_map(|image| {
            resolve_profile_image_block_url(&image.src, |hash, animated| {
                context
                    .rest
                    .profile_block_image_url(context.owner_id, hash, animated)
            })
        })
        .collect();
    let count = urls.len();
    let state = window.use_keyed_state(key.clone(), cx, |_window, _cx| GalleryState::new());
    let auto_advance = layout == "slideshow"
        && count > 1
        && !state.read(cx).paused
        && !mutualzz_ui::reduced_motion();
    state.update(cx, |state, cx| {
        state.sync_slideshow(auto_advance, count, cx)
    });
    let (active, previous, transition) = {
        let snapshot = state.read(cx);
        (
            if count > 0 {
                snapshot.active_index.min(count - 1)
            } else {
                0
            },
            snapshot.previous_index.filter(|index| *index < count),
            snapshot.transition,
        )
    };
    let background = background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color)
        .unwrap_or_else(|| rgba(DEFAULT_BACKGROUND).into());
    let container = full_block()
        .rounded(frame.radius())
        .overflow_hidden()
        .bg(background);
    if count == 0 {
        return container
            .flex_col()
            .items_center()
            .justify_center()
            .gap(scale.spacing(EMPTY_GAP))
            .child(
                div()
                    .opacity(EMPTY_ICON_OPACITY)
                    .child(Icon::new(IconName::Images).size(scale.px(EMPTY_ICON_SIZE))),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_size(scale.font_xs())
                    .text_color(cx.theme().typography.colors.muted)
                    .text_center()
                    .child(t("settings:profile.gallery.empty")),
            )
            .into_any_element();
    }
    let gap = scale.spacing(GAP);
    match layout {
        "carousel" => container
            .child(filling_media(
                &key,
                &format!("slide-{active}"),
                &urls[active],
            ))
            .when(count > 1, |container| {
                container
                    .child(arrow(&state, count, active, false, &key, scale, cx))
                    .child(arrow(&state, count, active, true, &key, scale, cx))
                    .child(dots(&state, count, active, &key, scale))
            })
            .into_any_element(),
        "slideshow" => {
            let hover_state = state.clone();
            container
                .id(SharedString::from(format!("{key}-slideshow")))
                .on_hover(move |hovered, _window, cx| {
                    hover_state.update(cx, |state, cx| {
                        state.paused = *hovered;
                        cx.notify();
                    });
                })
                .children(previous.filter(|index| *index != active).map(|index| {
                    div()
                        .absolute()
                        .inset_0()
                        .child(filling_media(&key, &format!("slide-{index}"), &urls[index]))
                        .with_animation(
                            SharedString::from(format!("{key}-fade-out-{transition}")),
                            Animation::new(SLIDESHOW_FADE).with_easing(ease_in_out),
                            |layer, delta| layer.opacity(1.0 - delta),
                        )
                        .into_any_element()
                }))
                .child(if transition == 0 {
                    div()
                        .absolute()
                        .inset_0()
                        .child(filling_media(
                            &key,
                            &format!("slide-{active}"),
                            &urls[active],
                        ))
                        .into_any_element()
                } else {
                    div()
                        .absolute()
                        .inset_0()
                        .child(filling_media(
                            &key,
                            &format!("slide-{active}"),
                            &urls[active],
                        ))
                        .with_animation(
                            SharedString::from(format!("{key}-fade-in-{transition}")),
                            Animation::new(SLIDESHOW_FADE).with_easing(ease_in_out),
                            |layer, delta| layer.opacity(delta),
                        )
                        .into_any_element()
                })
                .when(count > 1, |container| {
                    container.child(dots(&state, count, active, &key, scale))
                })
                .into_any_element()
        }
        "featured" => container
            .flex_row()
            .gap(gap)
            .child(
                div()
                    .flex()
                    .flex_grow(FEATURED_MAIN_FLEX)
                    .flex_basis(gpui::relative(0.0))
                    .min_w_0()
                    .h_full()
                    .child(filling_media(
                        &key,
                        &format!("slide-{active}"),
                        &urls[active],
                    )),
            )
            .when(count > 1, |container| {
                container.child(
                    div()
                        .id(SharedString::from(format!("{key}-thumbnails")))
                        .flex()
                        .flex_col()
                        .gap(gap)
                        .flex_basis(gpui::relative(0.0))
                        .flex_grow(1.0)
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .children(urls.iter().enumerate().map(|(index, url)| {
                            let state = state.clone();
                            div()
                                .id(SharedString::from(format!("{key}-thumbnail-{index}")))
                                .flex()
                                .flex_none()
                                .w_full()
                                .aspect_ratio(1.0)
                                .overflow_hidden()
                                .rounded(scale.px(THUMBNAIL_RADIUS))
                                .cursor_pointer()
                                .opacity(if index == active {
                                    1.0
                                } else {
                                    INACTIVE_THUMBNAIL_OPACITY
                                })
                                .child(media(&key, &format!("thumbnail-{index}"), url).size_full())
                                .on_click(move |_event, _window, cx| {
                                    state.update(cx, |state, cx| {
                                        state.go_to(index, count);
                                        cx.notify();
                                    });
                                })
                        })),
                )
            })
            .into_any_element(),
        "masonry" => {
            let columns = if count <= 2 { count } else { 3 };
            let per_column = count.div_ceil(columns);
            container
                .child(
                    div()
                        .id(SharedString::from(format!("{key}-masonry")))
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(gap)
                        .size_full()
                        .overflow_y_scroll()
                        .children(urls.chunks(per_column).enumerate().map(
                            |(column_index, column)| {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .children(column.iter().enumerate().map(|(row_index, url)| {
                                        let index = column_index * per_column + row_index;
                                        div().w_full().mb(gap).child(
                                            media(&key, &format!("masonry-{index}"), url).w_full(),
                                        )
                                    }))
                            },
                        )),
                )
                .into_any_element()
        }
        "filmstrip" => container
            .child(
                div()
                    .id(SharedString::from(format!("{key}-filmstrip")))
                    .flex()
                    .flex_row()
                    .gap(gap)
                    .size_full()
                    .overflow_x_scroll()
                    .children(urls.iter().enumerate().map(|(index, url)| {
                        div()
                            .flex_none()
                            .h_full()
                            .child(media(&key, &format!("filmstrip-{index}"), url).h_full())
                    })),
            )
            .into_any_element(),
        _ => {
            let columns = match count {
                0..=1 => 1,
                2..=4 => 2,
                5..=6 => 3,
                _ => 4,
            };
            let rows = count.div_ceil(columns);
            container
                .flex_col()
                .gap(gap)
                .children((0..rows).map(|row| {
                    div()
                        .flex()
                        .flex_row()
                        .gap(gap)
                        .flex_1()
                        .min_h_0()
                        .children((0..columns).map(|column| {
                            let index = row * columns + column;
                            div().flex().flex_1().min_w_0().min_h_0().children(
                                urls.get(index)
                                    .map(|url| filling_media(&key, &format!("grid-{index}"), url)),
                            )
                        }))
                }))
                .into_any_element()
        }
    }
}
