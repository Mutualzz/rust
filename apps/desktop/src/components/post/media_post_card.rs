use mutualzz_i18n::{t, t_args};
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ObjectFit, Pixels, SharedString, Window, anchored, canvas, deferred,
    div, img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_protocol::Attachment;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, PaperProps, Slider, SliderOrientation, SliderProps,
    StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Size, SizeValue, TypographyLevel, Variant, resolve_shape_value, theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::components::message::nsfw_media_blur::{
    NsfwBlurProps, nsfw_blur_revealed, nsfw_media_blur,
};
use crate::components::post::post_card::{
    PostCardProps, card_paper, post_feed_actions, post_feed_header, post_hashtags, post_markdown,
    post_stickers,
};
use crate::components::tooltip;
use crate::stores::web_embed_store::{self, EmbedCutout, WebEmbedPlacement};

const MEDIA_RADIUS: f32 = 10.0;
const MEDIA_ASPECT_RATIO: f32 = 4.0 / 5.0;
const DOT_SIZE: f32 = 8.0;
const DOTS_BOTTOM: f32 = 10.0;
const DOTS_BACKGROUND_ALPHA: u8 = 80;
const PILL_RADIUS: f32 = 999.0;
const VOLUME_OFFSET: f32 = 10.0;
const VOLUME_POPOVER_GAP: f32 = 10.0;
const VOLUME_POPOVER_RADIUS: f32 = 4.0;
const VOLUME_SLIDER_HEIGHT: f32 = 80.0;
const VOLUME_PRIORITY: usize = 2;
const VOLUME_STEP: f32 = 0.01;
const SLIDE_STEP_DISTANCE: f32 = 50.0;
const VIDEO_PAGE_TEMPLATE: &str = r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:transparent}video{width:100%;height:100%;object-fit:cover;cursor:pointer;display:block}#paused{position:absolute;inset:0;display:none;align-items:center;justify-content:center;background-color:rgba(0,0,0,0.25);pointer-events:none}</style></head><body><video id="video" loop playsinline muted></video><div id="paused"><svg xmlns="http://www.w3.org/2000/svg" width="56" height="56" viewBox="0 0 256 256" fill="#fff"><path d="M240,128a15.74,15.74,0,0,1-7.6,13.51L88.32,229.65a16,16,0,0,1-16.2.3A15.86,15.86,0,0,1,64,216.13V39.87a15.86,15.86,0,0,1,8.12-13.82,16,16,0,0,1,16.2.3L232.4,114.49A15.74,15.74,0,0,1,240,128Z"/></svg></div><script>const video=document.getElementById("video");const paused=document.getElementById("paused");video.src=__SOURCE__;let visible=false;let userPaused=false;const render=()=>{if(visible&&!userPaused){video.play().catch(()=>{});}else{video.pause();}paused.style.display=visible&&userPaused?"flex":"none";};window.__mutualzzSetState=(state)=>{if(state.visible&&!visible){userPaused=false;}visible=state.visible;video.volume=state.volume;video.muted=state.volume===0;render();};window.__mutualzzHidden=()=>{visible=false;render();};video.addEventListener("click",()=>{if(!visible){return;}userPaused=!userPaused;render();});</script></body></html>"##;

pub type SelectMedia = Rc<dyn Fn(String, usize, &mut Window, &mut App)>;
pub type SetVolume = Rc<dyn Fn(String, f32, &mut Window, &mut App)>;
pub type ToggleVolume = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type CloseVolume = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct MediaCardState {
    pub active_index: usize,
    pub volume: f32,
    pub volume_open: bool,
    pub volume_trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub wheel_travel: Rc<Cell<f32>>,
}

fn slide_steps(horizontal_delta: f32, travel: &Cell<f32>) -> i32 {
    let mut total = travel.get() + horizontal_delta;
    let mut steps = 0;
    while total <= -SLIDE_STEP_DISTANCE {
        steps += 1;
        total += SLIDE_STEP_DISTANCE;
    }
    while total >= SLIDE_STEP_DISTANCE {
        steps -= 1;
        total -= SLIDE_STEP_DISTANCE;
    }
    travel.set(total);
    steps
}

#[derive(Clone)]
pub struct MediaHandlers {
    pub select: SelectMedia,
    pub set_volume: SetVolume,
    pub toggle_volume: ToggleVolume,
    pub close_volume: CloseVolume,
}

fn is_video(attachment: &Attachment) -> bool {
    attachment.content_type.starts_with("video/")
}

fn video_embed_key(attachment: &Attachment) -> String {
    format!("post-video-{}", attachment.id)
}

fn video_page_html(url: &str) -> String {
    let source = serde_json::to_string(url)
        .unwrap_or_default()
        .replace("</", "<\\/");
    VIDEO_PAGE_TEMPLATE.replace("__SOURCE__", &source)
}

fn video_state_script(visible: bool, volume: f32) -> String {
    format!(
        "window.__mutualzzSetState && window.__mutualzzSetState({{visible:{visible},volume:{volume}}});"
    )
}

fn embed_cutout(key: Option<String>, radius: f32) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, cx| {
            if let Some(key) = &key {
                web_embed_store::cut_out(key, EmbedCutout { bounds, radius }, window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
}

fn video_slide(attachment: &Attachment, volume: f32) -> AnyElement {
    let key = video_embed_key(attachment);
    let html = video_page_html(&attachment.url);
    div()
        .size_full()
        .child(
            canvas(
                |bounds, window, _cx| web_embed_store::prepaint(bounds, window),
                move |bounds, hitbox, window, cx| {
                    let clip = window.content_mask().bounds;
                    let visible = !bounds.intersect(&clip).is_empty();
                    web_embed_store::place_html(
                        &key,
                        html,
                        WebEmbedPlacement {
                            bounds,
                            clip,
                            radius: MEDIA_RADIUS,
                        },
                        &hitbox,
                        window,
                        cx,
                    );
                    web_embed_store::set_control(&key, video_state_script(visible, volume), cx);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn blur_key(attachment: &Attachment) -> String {
    format!("post-media-{}", attachment.id)
}

fn media_covered(attachment: &Attachment, nsfw: bool, window: &mut Window, cx: &mut App) -> bool {
    nsfw && !nsfw_blur_revealed(&blur_key(attachment), window, cx)
}

fn media_slide(
    attachment: &Attachment,
    volume: f32,
    nsfw: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let covered = media_covered(attachment, nsfw, window, cx);
    let slide = if is_video(attachment) && covered {
        div().size_full().into_any_element()
    } else if is_video(attachment) {
        video_slide(attachment, volume)
    } else {
        img(attachment.url.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    };
    if !nsfw {
        return slide;
    }
    nsfw_media_blur(
        NsfwBlurProps {
            border_radius: 0.0,
            fill: true,
            ..NsfwBlurProps::new(blur_key(attachment))
        },
        slide,
        window,
        cx,
    )
}

fn volume_popover(
    post_id: &str,
    volume: f32,
    trigger: Bounds<Pixels>,
    cutout_key: Option<String>,
    handlers: &MediaHandlers,
    cx: &App,
) -> AnyElement {
    let close = handlers.close_volume.clone();
    let set_volume = handlers.set_volume.clone();
    let slider_post_id = post_id.to_owned();
    deferred(
        anchored()
            .attach(trigger, gpui::Anchor::BottomCenter)
            .anchor(gpui::Anchor::TopCenter)
            .offset(point(px(0.0), px(VOLUME_POPOVER_GAP)))
            .snap_to_window()
            .child(
                div()
                    .relative()
                    .on_mouse_down_out(move |event, window, cx| {
                        if !trigger.contains(&event.position) {
                            close(window, cx);
                        }
                    })
                    .child(
                        mutualzz_ui::paper(
                            PaperProps {
                                elevation: 0,
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .rounded(px(VOLUME_POPOVER_RADIUS))
                        .p(theme_spacing(1.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(theme_spacing(0.5))
                                .p(theme_spacing(1.0))
                                .child(
                                    div().h(px(VOLUME_SLIDER_HEIGHT)).child(
                                        Slider::new(
                                            SharedString::from(format!(
                                                "post-volume-slider-{post_id}"
                                            )),
                                            SliderProps {
                                                orientation: SliderOrientation::Vertical,
                                                size: SizeValue::Size(Size::Sm),
                                                min: 0.0,
                                                max: 1.0,
                                                step: VOLUME_STEP,
                                                ..SliderProps::default()
                                            },
                                            volume,
                                        )
                                        .on_change(
                                            move |value, window, cx| {
                                                set_volume(
                                                    slider_post_id.clone(),
                                                    value,
                                                    window,
                                                    cx,
                                                )
                                            },
                                        ),
                                    ),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .child(format!("{}%", (volume * 100.0).round())),
                                ),
                        ),
                    )
                    .child(embed_cutout(cutout_key, VOLUME_POPOVER_RADIUS))
                    .child(mutualzz_ui::occluder()),
            ),
    )
    .with_priority(VOLUME_PRIORITY)
    .into_any_element()
}

fn volume_control(
    post_id: &str,
    state: &MediaCardState,
    cutout_key: Option<String>,
    handlers: &MediaHandlers,
    cx: &App,
) -> AnyElement {
    let props = IconButtonProps {
        size: SizeValue::Size(Size::Sm),
        variant: Variant::Soft,
        ..icon_button::default_props(cx)
    };
    let radius = resolve_shape_value(props.shape);
    let trigger_bounds = state.volume_trigger.clone();
    let open = state.volume_open;
    let toggle = handlers.toggle_volume.clone();
    let toggle_post_id = post_id.to_owned();
    let popover = open
        .then(|| state.volume_trigger.get())
        .flatten()
        .map(|trigger| {
            volume_popover(
                post_id,
                state.volume,
                trigger,
                cutout_key.clone(),
                handlers,
                cx,
            )
        });
    div()
        .absolute()
        .top(px(VOLUME_OFFSET))
        .right(px(VOLUME_OFFSET))
        .child(
            canvas(
                move |bounds, _window, _cx| trigger_bounds.set(Some(bounds)),
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            Tooltip::new(
                SharedString::from(format!("post-volume-tooltip-{post_id}")),
                tooltip::props(t("chat:feed.media.volume")),
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("post-volume-{post_id}")),
                    Icon::new(if state.volume == 0.0 {
                        IconName::SpeakerSlash
                    } else {
                        IconName::SpeakerHigh
                    }),
                    props,
                )
                .on_click(move |_event, window, cx| toggle(toggle_post_id.clone(), window, cx)),
            ),
        )
        .child(embed_cutout(cutout_key, radius))
        .children(popover)
        .into_any_element()
}

pub fn media_post_card(
    props: PostCardProps,
    state: MediaCardState,
    handlers: &MediaHandlers,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let post = props.post;
    let theme = cx.theme();
    let background = theme.colors.background.solid();
    let surface = theme.colors.surface.solid();
    let primary = theme.colors.primary;
    let muted = theme.typography.colors.muted;
    let header = post_feed_header(&props, cx);
    let actions = post_feed_actions(&props, cx);
    let content = post_markdown(post, props.rest, None, window, cx);
    let hashtags = post_hashtags(post, window, cx);
    let media = &post.attachments;
    let active = state.active_index.min(media.len().saturating_sub(1));
    let active_video_key = media
        .get(active)
        .filter(|attachment| is_video(attachment))
        .filter(|attachment| !media_covered(attachment, post.nsfw, window, cx))
        .map(video_embed_key);
    let has_video = media.iter().any(is_video);
    let dots = (media.len() > 1).then(|| {
        div()
            .absolute()
            .bottom(px(DOTS_BOTTOM))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .p(theme_spacing(0.75))
                    .rounded_full()
                    .bg(with_alpha(surface, DOTS_BACKGROUND_ALPHA))
                    .child(embed_cutout(active_video_key.clone(), PILL_RADIUS))
                    .children(media.iter().enumerate().map(|(index, attachment)| {
                        let select = handlers.select.clone();
                        let post_id = post.id.clone();
                        div()
                            .id(SharedString::from(format!(
                                "post-media-dot-{}",
                                attachment.id
                            )))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label(t_args(
                                "chat:feed.media.goToMediaA11y",
                                &[("index", &(index + 1).to_string())],
                            ))
                            .size(px(DOT_SIZE))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(if index == active { primary } else { muted })
                            .on_click(move |_event, window, cx| {
                                select(post_id.clone(), index, window, cx)
                            })
                    })),
            )
    });
    let volume =
        has_video.then(|| volume_control(&post.id, &state, active_video_key.clone(), handlers, cx));
    let wheel_travel = state.wheel_travel.clone();
    let wheel_select = handlers.select.clone();
    let wheel_post_id = post.id.clone();
    let media_count = media.len();
    card_paper(&props, cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(3.0))
                .w_full()
                .child(header)
                .children(content)
                .children(post_stickers(post, props.rest))
                .child(
                    div()
                        .id(SharedString::from(format!("post-media-{}", post.id)))
                        .relative()
                        .flex()
                        .flex_col()
                        .w_full()
                        .aspect_ratio(MEDIA_ASPECT_RATIO)
                        .on_scroll(move |event, window, cx| {
                            let horizontal =
                                f32::from(event.delta.pixel_delta(window.line_height()).x);
                            if horizontal == 0.0 || media_count < 2 {
                                return;
                            }
                            cx.stop_propagation();
                            let steps = slide_steps(horizontal, &wheel_travel);
                            if steps == 0 {
                                return;
                            }
                            let next = (active as i64 + i64::from(steps))
                                .clamp(0, media_count as i64 - 1)
                                as usize;
                            if next != active {
                                wheel_select(wheel_post_id.clone(), next, window, cx);
                            }
                        })
                        .rounded(px(MEDIA_RADIUS))
                        .overflow_hidden()
                        .bg(background)
                        .children(media.get(active).map(|attachment| {
                            media_slide(attachment, state.volume, post.nsfw, window, cx)
                        }))
                        .children(dots)
                        .children(volume),
                )
                .children(hashtags)
                .child(actions),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_travel_steps_one_slide_per_notch() {
        let travel = Cell::new(0.0);
        assert_eq!(slide_steps(-60.0, &travel), 1);
        assert_eq!(travel.get(), -10.0);
        assert_eq!(slide_steps(-20.0, &travel), 0);
        assert_eq!(slide_steps(-25.0, &travel), 1);
        assert_eq!(slide_steps(120.0, &travel), -2);
        assert_eq!(slide_steps(15.0, &travel), 0);
    }
}
