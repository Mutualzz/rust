use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, Entity, FontWeight, Hsla, ObjectFit, Pixels,
    SharedString, Window, anchored, canvas, deferred, div, hsla, img, point, prelude::*, px, rgb,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::Attachment;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, Modal, ModalCloseHandler, PaperProps, Slider,
    SliderOrientation, SliderProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{ColorValue, Size, SizeValue, ThemeColors, TypographyLevel, theme_spacing};
use serde::Deserialize;

use crate::components::icon_button;
use crate::components::message::message_embed_spoiler::{EmbedSpoiler, message_embed_spoiler};
use crate::components::message::nsfw_media_blur::{
    NsfwBlurProps, nsfw_blur_revealed, nsfw_media_blur,
};
use crate::components::paper::{self, paper};
use crate::components::tooltip;
use crate::stores::web_embed_store::{self, WebEmbedPlacement};

const IMAGE_MAX_WIDTH: f32 = 400.0;
const IMAGE_MAX_HEIGHT: f32 = 300.0;
const IMAGE_RADIUS: f32 = 6.0;
const CARD_MAX_WIDTH: f32 = 360.0;
const CARD_RADIUS: f32 = 8.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const TYPE_ICON_BOX: f32 = 36.0;
const TYPE_ICON_SIZE: f32 = 18.0;
const TYPE_BACKGROUND_ALPHA: f32 = 80.0 / 255.0;
const CHECKING_ICON_SIZE: f32 = 12.0;
const VIEWER_WIDTH_RATIO: f32 = 0.9;
const VIEWER_HEIGHT_RATIO: f32 = 0.8;
const VIEWER_RADIUS: f32 = 8.0;
const VIEWER_SHADOW_OFFSET_Y: f32 = 8.0;
const VIEWER_SHADOW_BLUR: f32 = 48.0;
const VIEWER_SHADOW_ALPHA: f32 = 0.7;
const KILOBYTE: f64 = 1024.0;
const SECONDS_PER_MINUTE: u64 = 60;
const DEFAULT_MEDIA_VOLUME: f32 = 0.1;
const MEDIA_SEEK_STEP: f32 = 0.01;
const VOLUME_STEP: f32 = 0.01;
const VOLUME_SLIDER_HEIGHT: f32 = 80.0;
const VOLUME_POPOVER_GAP: f32 = 10.0;
const VOLUME_POPOVER_RADIUS: f32 = 4.0;
const VOLUME_POPOVER_PRIORITY: usize = 2;
const AUDIO_WIDTH: f32 = 350.0;
const VIDEO_MAX_WIDTH: f32 = 400.0;
const VIDEO_MAX_HEIGHT: f32 = 260.0;
const VIDEO_DEFAULT_WIDTH: f32 = 300.0;
const VIDEO_DEFAULT_HEIGHT: f32 = 150.0;
const VIDEO_RADIUS: f32 = 8.0;
const VIDEO_CONTROLS_ALPHA: f32 = 0.75;
const VIDEO_CONTROLS_PADDING_TOP: f32 = 1.0;
const VIDEO_CONTROLS_PADDING_X: f32 = 2.0;
const VIDEO_CONTROLS_PADDING_BOTTOM: f32 = 1.5;
const VIDEO_TIME_COLOR: u32 = 0xaaaaaa;
const VIDEO_TIME_SIZE: f32 = 11.0;
const DURATION_PROBE_KEY: &str = "attachment-media-duration-probe";
const DURATION_PROBE_PAGE: &str = r##"<!doctype html><html><head><meta charset="utf-8"></head><body><script>const seen=new Set();window.__mutualzzSetState=(state)=>{for(const url of state.urls){if(seen.has(url)){continue;}seen.add(url);const audio=new Audio();audio.preload="metadata";const report=(duration)=>{if(window.ipc){window.ipc.postMessage(JSON.stringify({url,duration}));}audio.removeAttribute("src");audio.load();};audio.addEventListener("loadedmetadata",()=>report(isFinite(audio.duration)?audio.duration:0));audio.addEventListener("error",()=>report(0));audio.src=url;}};</script></body></html>"##;
const MEDIA_PAGE_TEMPLATE: &str = r##"<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:#000}video{width:100%;height:100%;display:block;cursor:pointer;object-fit:contain}</style></head><body><__TAG__ id="media" preload="metadata" playsinline></__TAG__><script>const media=document.getElementById("media");media.volume=0.1;media.src=__SOURCE__;let seekSeq=0;const send=(event)=>{if(!window.ipc){return;}window.ipc.postMessage(JSON.stringify({event,currentTime:media.currentTime,duration:isFinite(media.duration)?media.duration:0,width:media.videoWidth||0,height:media.videoHeight||0}));};media.addEventListener("timeupdate",()=>send("time"));media.addEventListener("loadedmetadata",()=>send("meta"));media.addEventListener("durationchange",()=>send("meta"));media.addEventListener("play",()=>send("play"));media.addEventListener("pause",()=>send("pause"));media.addEventListener("ended",()=>send("ended"));media.addEventListener("click",()=>send("toggle"));window.__mutualzzSetState=(state)=>{media.volume=state.volume;if(state.seekSeq!==seekSeq){seekSeq=state.seekSeq;media.currentTime=state.seekTo;}if(state.playing&&media.paused){media.play().catch(()=>send("pause"));}else if(!state.playing&&!media.paused){media.pause();}};window.__mutualzzHidden=()=>{media.pause();};</script></body></html>"##;

pub type AttachmentAction = Rc<dyn Fn(&Attachment, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct AttachmentHandlers {
    pub on_reveal: AttachmentAction,
    pub on_open_image: AttachmentAction,
}

pub fn format_bytes(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes < KILOBYTE {
        return format!("{bytes} B");
    }
    if bytes < KILOBYTE * KILOBYTE {
        return format!("{:.1} KB", bytes / KILOBYTE);
    }
    format!("{:.1} MB", bytes / (KILOBYTE * KILOBYTE))
}

fn type_color(content_type: &str, colors: &ThemeColors) -> Hsla {
    if content_type.starts_with("audio/") {
        colors.warning
    } else if content_type.contains("pdf") {
        colors.danger
    } else {
        colors.info
    }
}

pub(crate) fn fit_within(
    width: Option<u32>,
    height: Option<u32>,
    max_width: f32,
    max_height: f32,
) -> (f32, f32) {
    match (width, height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => {
            let width = width as f32;
            let height = height as f32;
            let scale = (max_width / width).min(max_height / height).min(1.0);
            (width * scale, height * scale)
        }
        _ => (max_width, max_height),
    }
}

fn download_button(id: SharedString, url: String, cx: &App) -> impl IntoElement {
    IconButton::new(
        id,
        Icon::new(IconName::DownloadSimple),
        IconButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..icon_button::default_props(cx)
        },
    )
    .on_click(move |_event, _window, cx| {
        cx.stop_propagation();
        cx.open_url(&url);
    })
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() {
        return "0:00".to_owned();
    }
    let whole = seconds.max(0.0).floor() as u64;
    format!(
        "{}:{:02}",
        whole / SECONDS_PER_MINUTE,
        whole % SECONDS_PER_MINUTE
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaReport {
    event: String,
    #[serde(default)]
    current_time: f64,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    width: f32,
    #[serde(default)]
    height: f32,
}

#[derive(Default)]
struct MediaDurations {
    pending: Vec<String>,
    known: std::collections::HashMap<String, f64>,
}

impl gpui::Global for MediaDurations {}

#[derive(Deserialize)]
struct DurationReport {
    url: String,
    duration: f64,
}

impl MediaDurations {
    fn request(&mut self, url: &str) -> Option<f64> {
        if let Some(duration) = self.known.get(url) {
            return Some(*duration);
        }
        if !self.pending.iter().any(|pending| pending == url) {
            self.pending.push(url.to_owned());
        }
        None
    }

    fn receive(&mut self, body: &str) {
        let Ok(report) = serde_json::from_str::<DurationReport>(body) else {
            return;
        };
        self.pending.retain(|pending| pending != &report.url);
        self.known.insert(report.url, report.duration);
    }

    fn control_script(&self) -> String {
        let urls = serde_json::to_string(&self.pending).unwrap_or_else(|_| "[]".to_owned());
        format!("window.__mutualzzSetState && window.__mutualzzSetState({{urls:{urls}}});")
    }
}

fn preloaded_duration(url: &str, cx: &mut App) -> Option<f64> {
    let reports = web_embed_store::take_messages(DURATION_PROBE_KEY, cx);
    let durations = cx.default_global::<MediaDurations>();
    for report in &reports {
        durations.receive(report);
    }
    let duration = durations.request(url);
    if !durations.pending.is_empty() {
        let control = durations.control_script();
        web_embed_store::place_hidden_html(DURATION_PROBE_KEY, DURATION_PROBE_PAGE.to_owned(), cx);
        web_embed_store::set_control(DURATION_PROBE_KEY, control, cx);
    }
    duration
}

struct MediaPlayerState {
    playing: bool,
    current_time: f64,
    duration: f64,
    volume: f32,
    seek_preview: Option<f64>,
    seek_sequence: u64,
    seek_target: f64,
    video_size: Option<(f32, f32)>,
    activated: bool,
    volume_open: bool,
    volume_trigger: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Default for MediaPlayerState {
    fn default() -> Self {
        Self {
            playing: false,
            current_time: 0.0,
            duration: 0.0,
            volume: DEFAULT_MEDIA_VOLUME,
            seek_preview: None,
            seek_sequence: 0,
            seek_target: 0.0,
            video_size: None,
            activated: false,
            volume_open: false,
            volume_trigger: Rc::new(Cell::new(None)),
        }
    }
}

impl MediaPlayerState {
    fn apply_report(&mut self, body: &str) {
        let Ok(report) = serde_json::from_str::<MediaReport>(body) else {
            return;
        };
        match report.event.as_str() {
            "time" => {
                if self.seek_preview.is_none() {
                    self.current_time = report.current_time;
                }
            }
            "meta" => {
                self.duration = report.duration;
                if report.width > 0.0 && report.height > 0.0 {
                    self.video_size = Some((report.width, report.height));
                }
            }
            "play" => self.playing = true,
            "pause" => self.playing = false,
            "ended" => {
                self.playing = false;
                self.current_time = 0.0;
            }
            "toggle" => self.playing = !self.playing,
            _ => {}
        }
    }

    fn toggle_play(&mut self) {
        self.activated = true;
        self.playing = !self.playing;
    }

    fn preview_seek(&mut self, seconds: f64) {
        self.seek_preview = Some(seconds);
    }

    fn commit_seek(&mut self, seconds: f64) {
        self.seek_sequence += 1;
        self.seek_target = seconds;
        self.current_time = seconds;
        self.seek_preview = None;
    }

    fn shown_time(&self) -> f64 {
        self.seek_preview.unwrap_or(self.current_time)
    }

    fn control_script(&self) -> String {
        format!(
            "window.__mutualzzSetState && window.__mutualzzSetState({{playing:{},volume:{},seekSeq:{},seekTo:{}}});",
            self.playing, self.volume, self.seek_sequence, self.seek_target
        )
    }
}

fn media_embed_key(attachment: &Attachment) -> String {
    format!("attachment-media-{}", attachment.id)
}

fn media_page_html(tag: &str, url: &str) -> String {
    let source = serde_json::to_string(url)
        .unwrap_or_default()
        .replace("</", "<\\/");
    MEDIA_PAGE_TEMPLATE
        .replace("__TAG__", tag)
        .replace("__SOURCE__", &source)
}

fn media_player_state(
    attachment: &Attachment,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MediaPlayerState> {
    let state = window.use_keyed_state(
        SharedString::from(format!("attachment-media-state-{}", attachment.id)),
        cx,
        |_window, _cx| MediaPlayerState::default(),
    );
    let reports = web_embed_store::take_messages(&media_embed_key(attachment), cx);
    if !reports.is_empty() {
        state.update(cx, |state, _cx| {
            for report in &reports {
                state.apply_report(report);
            }
        });
    }
    state
}

fn media_icon_button(
    id: SharedString,
    icon: Icon,
    hint: &str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        tooltip::props(hint),
    )
    .child(
        IconButton::new(
            id,
            icon,
            IconButtonProps {
                size: SizeValue::Size(Size::Sm),
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        }),
    )
    .into_any_element()
}

fn media_play_button(
    attachment: &Attachment,
    state: &Entity<MediaPlayerState>,
    cx: &App,
) -> AnyElement {
    let playing = state.read(cx).playing;
    let toggle_state = state.clone();
    media_icon_button(
        SharedString::from(format!("attachment-media-play-{}", attachment.id)),
        Icon::new(if playing {
            IconName::Pause
        } else {
            IconName::Play
        })
        .weight(Weight::Fill),
        &if playing {
            t("common:media.pause")
        } else {
            t("common:media.play")
        },
        move |_window, cx| {
            toggle_state.update(cx, |state, cx| {
                state.toggle_play();
                cx.notify();
            })
        },
        cx,
    )
}

fn media_seek_slider(
    attachment: &Attachment,
    state: &Entity<MediaPlayerState>,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    let player = state.read(cx);
    let preview_state = state.clone();
    let commit_state = state.clone();
    Slider::new(
        SharedString::from(format!("attachment-media-seek-{}", attachment.id)),
        SliderProps {
            color: ColorValue::Custom(color),
            size: SizeValue::Size(Size::Sm),
            min: 0.0,
            max: if player.duration > 0.0 {
                player.duration as f32
            } else {
                1.0
            },
            step: MEDIA_SEEK_STEP,
            ..SliderProps::default()
        },
        player.shown_time() as f32,
    )
    .on_change(move |value, _window, cx| {
        preview_state.update(cx, |state, cx| {
            state.preview_seek(f64::from(value));
            cx.notify();
        });
    })
    .on_change_committed(move |value, _window, cx| {
        commit_state.update(cx, |state, cx| {
            state.commit_seek(f64::from(value));
            cx.notify();
        });
    })
    .into_any_element()
}

fn volume_popover(
    attachment: &Attachment,
    state: &Entity<MediaPlayerState>,
    trigger: Bounds<Pixels>,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    let volume = state.read(cx).volume;
    let muted = cx.theme().typography.colors.muted;
    let close_state = state.clone();
    let volume_state = state.clone();
    deferred(
        anchored()
            .attach(trigger, gpui::Anchor::TopCenter)
            .anchor(gpui::Anchor::BottomCenter)
            .offset(point(px(0.0), px(-VOLUME_POPOVER_GAP)))
            .snap_to_window()
            .child(
                div()
                    .relative()
                    .on_mouse_down_out(move |event, _window, cx| {
                        if trigger.contains(&event.position) {
                            return;
                        }
                        close_state.update(cx, |state, cx| {
                            state.volume_open = false;
                            cx.notify();
                        });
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
                                .child(
                                    div().h(px(VOLUME_SLIDER_HEIGHT)).child(
                                        Slider::new(
                                            SharedString::from(format!(
                                                "attachment-media-volume-slider-{}",
                                                attachment.id
                                            )),
                                            SliderProps {
                                                color: ColorValue::Custom(color),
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
                                            move |value, _window, cx| {
                                                volume_state.update(cx, |state, cx| {
                                                    state.volume = value;
                                                    cx.notify();
                                                });
                                            },
                                        ),
                                    ),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(format!("{}%", (volume * 100.0).round())),
                                ),
                        ),
                    )
                    .child(mutualzz_ui::occluder()),
            ),
    )
    .with_priority(VOLUME_POPOVER_PRIORITY)
    .into_any_element()
}

fn volume_button(
    attachment: &Attachment,
    state: &Entity<MediaPlayerState>,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    let player = state.read(cx);
    let trigger_bounds = player.volume_trigger.clone();
    let popover = player
        .volume_open
        .then(|| player.volume_trigger.get())
        .flatten()
        .map(|trigger| volume_popover(attachment, state, trigger, color, cx));
    let toggle_state = state.clone();
    div()
        .relative()
        .flex_none()
        .child(
            canvas(
                move |bounds, _window, _cx| trigger_bounds.set(Some(bounds)),
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(media_icon_button(
            SharedString::from(format!("attachment-media-volume-{}", attachment.id)),
            Icon::new(if player.volume == 0.0 {
                IconName::SpeakerSlash
            } else {
                IconName::SpeakerHigh
            })
            .weight(Weight::Fill),
            &t("common:media.volume"),
            move |_window, cx| {
                toggle_state.update(cx, |state, cx| {
                    state.volume_open = !state.volume_open;
                    cx.notify();
                })
            },
            cx,
        ))
        .children(popover)
        .into_any_element()
}

fn media_download_button(attachment: &Attachment, cx: &App) -> AnyElement {
    let url = attachment.download_url().to_owned();
    media_icon_button(
        SharedString::from(format!("attachment-media-download-{}", attachment.id)),
        Icon::new(IconName::DownloadSimple),
        &t("common:media.download"),
        move |_window, cx| cx.open_url(&url),
        cx,
    )
}

fn audio_player(attachment: &Attachment, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = media_player_state(attachment, window, cx);
    let key = media_embed_key(attachment);
    let (activated, control) = {
        let player = state.read(cx);
        (player.activated, player.control_script())
    };
    if activated {
        web_embed_store::place_hidden_html(&key, media_page_html("audio", &attachment.url), cx);
        web_embed_store::set_control(&key, control, cx);
    }
    let preloaded = if state.read(cx).duration <= 0.0 {
        preloaded_duration(&attachment.url, cx)
    } else {
        None
    };
    if let Some(preloaded) = preloaded.filter(|duration| *duration > 0.0) {
        state.update(cx, |state, _cx| state.duration = preloaded);
    }
    let theme = cx.theme();
    let colors = theme.colors;
    let muted = theme.typography.colors.muted;
    let color = type_color(&attachment.content_type, &colors);
    let shown_time = state.read(cx).shown_time();
    let duration = state.read(cx).duration;
    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(2.5))
    .p(theme_spacing(1.25))
    .rounded(px(CARD_RADIUS))
    .w(px(AUDIO_WIDTH))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.25))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(TYPE_ICON_BOX))
                    .rounded(px(CARD_RADIUS))
                    .bg(Hsla {
                        a: TYPE_BACKGROUND_ALPHA,
                        ..color
                    })
                    .child(
                        Icon::new(IconName::Headphones)
                            .weight(Weight::Fill)
                            .size(px(TYPE_ICON_SIZE))
                            .color(color),
                    ),
            )
            .child(
                div().flex().flex_col().flex_1().min_w_0().child(
                    Tooltip::new(
                        SharedString::from(format!("attachment-name-{}", attachment.id)),
                        tooltip::props(attachment.filename.clone()),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(attachment.filename.clone()),
                    ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .child(media_download_button(attachment, cx))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(format_bytes(attachment.size)),
                    ),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.75))
            .child(media_play_button(attachment, &state, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(media_seek_slider(attachment, &state, color, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .whitespace_nowrap()
                    .child(format!(
                        "{} / {}",
                        format_time(shown_time),
                        format_time(duration)
                    )),
            )
            .child(volume_button(attachment, &state, color, cx)),
    )
    .into_any_element()
}

fn video_frame_size(attachment: &Attachment, reported: Option<(f32, f32)>) -> (f32, f32) {
    let stored = match (attachment.width, attachment.height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => {
            Some((width as f32, height as f32))
        }
        _ => None,
    };
    let (video_width, video_height) = reported
        .or(stored)
        .unwrap_or((VIDEO_DEFAULT_WIDTH, VIDEO_DEFAULT_HEIGHT));
    let width = video_width.min(VIDEO_MAX_WIDTH);
    let height = (width * video_height / video_width).min(VIDEO_MAX_HEIGHT);
    (width, height)
}

fn video_player(
    attachment: &Attachment,
    show_video: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = media_player_state(attachment, window, cx);
    let key = media_embed_key(attachment);
    let (video_size, control, shown_time, duration) = {
        let player = state.read(cx);
        (
            player.video_size,
            player.control_script(),
            player.current_time,
            player.duration,
        )
    };
    let (width, height) = video_frame_size(attachment, video_size);
    let primary = cx.theme().colors.primary;
    let html = media_page_html("video", &attachment.url);
    let video_area = div().w(px(width)).h(px(height)).when(show_video, |area| {
        area.child(
            canvas(
                |bounds, window, _cx| web_embed_store::prepaint(bounds, window),
                move |bounds, hitbox, window, cx| {
                    let clip = window.content_mask().bounds;
                    web_embed_store::place_html(
                        &key,
                        html,
                        WebEmbedPlacement {
                            bounds,
                            clip,
                            radius: VIDEO_RADIUS,
                        },
                        &hitbox,
                        window,
                        cx,
                    );
                    web_embed_store::set_control(&key, control, cx);
                },
            )
            .size_full(),
        )
    });
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .rounded(px(VIDEO_RADIUS))
        .overflow_hidden()
        .bg(gpui::black())
        .child(video_area)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.75))
                .bg(hsla(0.0, 0.0, 0.0, VIDEO_CONTROLS_ALPHA))
                .pt(theme_spacing(VIDEO_CONTROLS_PADDING_TOP))
                .px(theme_spacing(VIDEO_CONTROLS_PADDING_X))
                .pb(theme_spacing(VIDEO_CONTROLS_PADDING_BOTTOM))
                .child(media_seek_slider(attachment, &state, primary, cx))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(0.5))
                        .child(media_play_button(attachment, &state, cx))
                        .child(
                            div()
                                .flex_1()
                                .typography(TypographyLevel::BodyXs)
                                .text_size(px(VIDEO_TIME_SIZE))
                                .text_color(rgb(VIDEO_TIME_COLOR))
                                .child(format!(
                                    "{} / {}",
                                    format_time(shown_time),
                                    format_time(duration)
                                )),
                        )
                        .child(volume_button(attachment, &state, primary, cx))
                        .child(media_download_button(attachment, cx)),
                ),
        )
        .into_any_element()
}

fn safety_placeholder(attachment: &Attachment, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let removed = attachment.nsfw_status() == Some("removed");
    let under_review = attachment.nsfw_status() == Some("review");
    let color = if removed {
        theme.colors.danger
    } else {
        theme.colors.neutral
    };
    let muted = theme.typography.colors.muted;
    let title = if removed {
        t("chat:safetyFilter.removed")
    } else if under_review {
        t("chat:safetyFilter.underReview")
    } else {
        t("chat:safetyFilter.checking")
    };
    let subtitle = if under_review {
        t("chat:safetyFilter.underReviewHidden")
    } else {
        attachment.filename.clone()
    };
    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.75))
    .p(theme_spacing(1.25))
    .rounded(px(CARD_RADIUS))
    .max_w(px(CARD_MAX_WIDTH))
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(TYPE_ICON_BOX))
            .rounded(px(CARD_RADIUS))
            .bg(Hsla {
                a: TYPE_BACKGROUND_ALPHA,
                ..color
            })
            .child(
                Icon::new(if removed {
                    IconName::ShieldWarning
                } else {
                    IconName::HourglassMedium
                })
                .weight(Weight::Fill)
                .size(px(TYPE_ICON_SIZE))
                .color(color),
            ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(subtitle),
            ),
    )
    .into_any_element()
}

fn checking_own_notice(cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(0.5))
        .child(
            Icon::new(IconName::HourglassMedium)
                .weight(Weight::Fill)
                .size(px(CHECKING_ICON_SIZE))
                .color(cx.theme().typography.colors.primary),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("chat:safetyFilter.checkingOwn")),
        )
        .into_any_element()
}

pub fn message_attachment(
    attachment: &Attachment,
    revealed: bool,
    nsfw_blur: bool,
    handlers: AttachmentHandlers,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let status = attachment.nsfw_status();
    if status == Some("removed") || (status.is_some() && attachment.url.is_empty()) {
        return safety_placeholder(attachment, cx);
    }
    let nsfw_key = format!("nsfw-{}", attachment.id);
    let review_key = format!("review-{}", attachment.id);
    let nsfw_covered = nsfw_blur && !nsfw_blur_revealed(&nsfw_key, window, cx);
    let review_covered = status == Some("review") && !nsfw_blur_revealed(&review_key, window, cx);
    let content = attachment_content(
        attachment,
        revealed,
        !nsfw_covered && !review_covered,
        handlers,
        window,
        cx,
    );
    let content = match status {
        Some("review") => nsfw_media_blur(
            NsfwBlurProps {
                label: Some(t("chat:safetyFilter.underReview").into()),
                label_color: mutualzz_ui_core::Color::Warning,
                ..NsfwBlurProps::new(review_key)
            },
            content,
            window,
            cx,
        ),
        Some(_) => div()
            .flex()
            .flex_col()
            .items_start()
            .gap(theme_spacing(0.5))
            .child(content)
            .child(checking_own_notice(cx))
            .into_any_element(),
        None => content,
    };
    if !nsfw_blur {
        return content;
    }
    nsfw_media_blur(NsfwBlurProps::new(nsfw_key), content, window, cx)
}

fn attachment_content(
    attachment: &Attachment,
    revealed: bool,
    show_media: bool,
    handlers: AttachmentHandlers,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if attachment.content_type.starts_with("video/") {
        let show_video = (!attachment.spoiler || revealed) && show_media;
        let player = video_player(attachment, show_video, window, cx);
        let reveal_attachment = attachment.clone();
        let on_reveal = handlers.on_reveal.clone();
        return message_embed_spoiler(
            EmbedSpoiler {
                key: &attachment.id,
                spoiler: attachment.spoiler,
                revealed,
                border_radius: VIDEO_RADIUS,
                on_reveal: Rc::new(move |window, cx| on_reveal(&reveal_attachment, window, cx)),
            },
            player,
            window,
            cx,
        );
    }
    if attachment.content_type.starts_with("audio/") {
        return audio_player(attachment, window, cx);
    }
    let theme = cx.theme();
    let colors = theme.colors;
    let muted = theme.typography.colors.muted;

    if attachment.content_type.starts_with("image/") {
        let (width, height) = fit_within(
            attachment.width,
            attachment.height,
            IMAGE_MAX_WIDTH,
            IMAGE_MAX_HEIGHT,
        );
        let open_attachment = attachment.clone();
        let open_image = handlers.on_open_image.clone();
        let image = div()
            .id(SharedString::from(format!(
                "attachment-image-{}",
                attachment.id
            )))
            .flex_none()
            .cursor(CursorStyle::PointingHand)
            .child(
                img(attachment.url.clone())
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(IMAGE_RADIUS))
                    .object_fit(ObjectFit::Contain),
            )
            .on_click(move |_event, window, cx| open_image(&open_attachment, window, cx))
            .into_any_element();
        let reveal_attachment = attachment.clone();
        let on_reveal = handlers.on_reveal.clone();
        return message_embed_spoiler(
            EmbedSpoiler {
                key: &attachment.id,
                spoiler: attachment.spoiler,
                revealed,
                border_radius: IMAGE_RADIUS,
                on_reveal: Rc::new(move |window, cx| on_reveal(&reveal_attachment, window, cx)),
            },
            image,
            window,
            cx,
        );
    }

    let color = type_color(&attachment.content_type, &colors);
    let url = attachment.url.clone();
    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(format!("attachment-{}", attachment.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.75))
    .p(theme_spacing(1.25))
    .rounded(px(CARD_RADIUS))
    .max_w(px(CARD_MAX_WIDTH))
    .cursor_pointer()
    .on_click(move |_event, _window, cx| cx.open_url(&url))
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(TYPE_ICON_BOX))
            .rounded(px(CARD_RADIUS))
            .bg(Hsla {
                a: TYPE_BACKGROUND_ALPHA,
                ..color
            })
            .child(
                Icon::new(IconName::File)
                    .weight(Weight::Fill)
                    .size(px(TYPE_ICON_SIZE))
                    .color(color),
            ),
    )
    .child(
        div().flex().flex_col().flex_1().min_w_0().child(
            Tooltip::new(
                SharedString::from(format!("attachment-name-{}", attachment.id)),
                tooltip::props(attachment.filename.clone()),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(attachment.filename.clone()),
            ),
        ),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .child(download_button(
                SharedString::from(format!("attachment-download-{}", attachment.id)),
                attachment.download_url().to_owned(),
                cx,
            ))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(format_bytes(attachment.size)),
            ),
    )
    .into_any_element()
}

pub fn image_viewer(
    attachment: &Attachment,
    on_close: ModalCloseHandler,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let muted = cx.theme().typography.colors.muted;
    let viewport = window.viewport_size();
    let (width, height) = fit_within(
        attachment.width,
        attachment.height,
        f32::from(viewport.width) * VIEWER_WIDTH_RATIO,
        f32::from(viewport.height) * VIEWER_HEIGHT_RATIO,
    );
    let muted_text = |text: String| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(text)
    };

    Modal::new(
        "image-viewer",
        on_close,
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .rounded(px(VIEWER_RADIUS))
                    .shadow(vec![BoxShadow {
                        color: hsla(0.0, 0.0, 0.0, VIEWER_SHADOW_ALPHA),
                        offset: point(px(0.0), px(VIEWER_SHADOW_OFFSET_Y)),
                        blur_radius: px(VIEWER_SHADOW_BLUR),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .child(
                        img(attachment.url.clone())
                            .w(px(width))
                            .h(px(height))
                            .rounded(px(VIEWER_RADIUS))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(muted_text(attachment.download_name().to_owned()))
                    .child(muted_text("·".to_owned()))
                    .child(muted_text(format_bytes(attachment.download_size())))
                    .child(download_button(
                        SharedString::from("image-viewer-download"),
                        attachment.download_url().to_owned(),
                        cx,
                    )),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_attachment(width: Option<u32>, height: Option<u32>) -> Attachment {
        Attachment {
            id: "1".to_owned(),
            filename: "clip.mp4".to_owned(),
            size: 1,
            content_type: "video/mp4".to_owned(),
            url: "https://cdn.example/clip.mp4".to_owned(),
            width,
            height,
            spoiler: false,
            nsfw: None,
            nsfw_status: None,
            original: None,
        }
    }

    #[test]
    fn downloads_prefer_the_original_file() {
        let mut attachment = video_attachment(None, None);
        assert_eq!(attachment.download_url(), "https://cdn.example/clip.mp4");
        attachment.original = serde_json::from_str(
            r#"{"filename":"photo.jxl","size":9,"contentType":"image/jxl","url":"https://cdn.example/photo.jxl"}"#,
        )
        .unwrap();
        assert_eq!(attachment.download_url(), "https://cdn.example/photo.jxl");
        assert_eq!(attachment.download_name(), "photo.jxl");
        assert_eq!(attachment.download_size(), 9);
    }

    #[test]
    fn duration_probe_requests_each_url_once() {
        let mut durations = MediaDurations::default();
        assert_eq!(durations.request("https://cdn/a.ogg"), None);
        assert_eq!(durations.request("https://cdn/a.ogg"), None);
        assert_eq!(durations.pending.len(), 1);
        assert!(
            durations
                .control_script()
                .contains(r#"urls:["https://cdn/a.ogg"]"#)
        );
        durations.receive(r#"{"url":"https://cdn/a.ogg","duration":12.5}"#);
        assert!(durations.pending.is_empty());
        assert_eq!(durations.request("https://cdn/a.ogg"), Some(12.5));
        durations.receive("garbage");
        assert!(durations.pending.is_empty());
    }

    #[test]
    fn media_time_matches_electron_format() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(9.9), "0:09");
        assert_eq!(format_time(125.4), "2:05");
        assert_eq!(format_time(f64::INFINITY), "0:00");
    }

    #[test]
    fn media_reports_drive_the_player_state() {
        let mut state = MediaPlayerState::default();
        state.apply_report(
            r#"{"event":"meta","currentTime":0,"duration":42.5,"width":1280,"height":720}"#,
        );
        assert_eq!(state.duration, 42.5);
        assert_eq!(state.video_size, Some((1280.0, 720.0)));
        state.apply_report(r#"{"event":"play"}"#);
        assert!(state.playing);
        state.apply_report(r#"{"event":"time","currentTime":3.5}"#);
        assert_eq!(state.current_time, 3.5);
        state.preview_seek(10.0);
        state.apply_report(r#"{"event":"time","currentTime":4.0}"#);
        assert_eq!(state.current_time, 3.5);
        assert_eq!(state.shown_time(), 10.0);
        state.commit_seek(10.0);
        assert_eq!(state.seek_sequence, 1);
        assert!(state.control_script().contains("seekSeq:1,seekTo:10"));
        state.apply_report(r#"{"event":"ended"}"#);
        assert!(!state.playing);
        assert_eq!(state.current_time, 0.0);
        state.apply_report(r#"{"event":"toggle"}"#);
        assert!(state.playing);
        state.apply_report("not json");
        assert!(state.playing);
    }

    #[test]
    fn video_frame_fits_like_the_electron_box() {
        assert_eq!(
            video_frame_size(&video_attachment(None, None), None),
            (300.0, 150.0)
        );
        assert_eq!(
            video_frame_size(&video_attachment(Some(1920), Some(1080)), None),
            (400.0, 225.0)
        );
        assert_eq!(
            video_frame_size(&video_attachment(Some(1080), Some(1920)), None),
            (400.0, 260.0)
        );
        assert_eq!(
            video_frame_size(&video_attachment(None, None), Some((200.0, 100.0))),
            (200.0, 100.0)
        );
    }

    #[test]
    fn bytes_match_electron_format() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn images_shrink_to_fit_but_never_grow() {
        assert_eq!(
            fit_within(Some(800), Some(300), 400.0, 300.0),
            (400.0, 150.0)
        );
        assert_eq!(fit_within(Some(100), Some(50), 400.0, 300.0), (100.0, 50.0));
        assert_eq!(fit_within(None, None, 400.0, 300.0), (400.0, 300.0));
    }
}
