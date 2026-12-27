use mutualzz_i18n::t;
use std::time::Duration;

use gpui::{
    AnyElement, App, BoxShadow, Context, Entity, FontWeight, Hsla, ObjectFit, SharedString, Task,
    Window, div, hsla, img, linear_color_stop, linear_gradient, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::profile::music::{
    MusicBlockDisplay, MusicBlockFields, MusicPlaybackMode, PREVIEW_FALLBACK_SECONDS,
    download_audio, format_time, music_block_display, volume_to_gain,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Slider, SliderProps, StyledTypography,
    resolve_slider_dimensions,
};
use mutualzz_ui_core::{Color, SizeValue, TypographyLevel, Variant, dynamic_elevation};

use super::{BlockContext, BlockFrame, element_key};
use crate::components::paper::{self, paper};
use crate::components::profile::shared::apple_music_attribution::apple_music_attribution;
use crate::components::profile::shared::profile_music_audio::{LoadedAudio, ProfileMusicAudio};
use crate::stores::profile_music_store;

const TICK_INTERVAL: Duration = Duration::from_millis(250);
const PAPER_ELEVATION: i8 = 1;
const PAPER_ELEVATION_EMBOSSED: i8 = 5;
const ARTWORK_SIZE: f32 = 52.0;
const ARTWORK_RADIUS: f32 = 12.0;
const ARTWORK_ICON_SIZE: f32 = 22.0;
const BACKDROP_OPACITY: f32 = 0.25;
const BACKDROP_OVERSCAN: f32 = 0.04;
const BUTTON_FONT_SIZE: f32 = 12.0;
const SEEK_STEP: f32 = 0.25;
const PANEL_RADIUS: f32 = 10.0;
const MUSIC_BASE_WIDTH: f32 = 260.0;
const MUSIC_MIN_SCALE: f32 = 0.3;
const MUSIC_MAX_SCALE: f32 = 3.0;
const MUSIC_SCALE_STEP: f32 = 0.02;
const UNKNOWN_DURATION: &str = "\u{2014}:\u{2014}\u{2014}";
const PREVIEW_DURATION_LABEL: &str = "0:30";

fn white(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

fn black(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 0.0, alpha)
}

pub struct MusicFields<'a> {
    pub title: Option<&'a str>,
    pub artists: Option<&'a str>,
    pub image: Option<&'a str>,
    pub preview_url: Option<&'a str>,
    pub track_url: Option<&'a str>,
    pub track: Option<&'a serde_json::Value>,
    pub youtube_url: Option<&'a str>,
    pub audio_hash: Option<&'a str>,
}

struct MusicBlockState {
    reset_key: String,
    audio_url: Option<String>,
    audio: ProfileMusicAudio,
    duration: Option<f64>,
    current_time: f64,
    playing: bool,
    ended: bool,
    seeking: bool,
    pending_seek: Option<f64>,
    youtube_active: bool,
    busy: bool,
    tick: Option<Task<()>>,
}

impl MusicBlockState {
    fn new(reset_key: String, audio_url: Option<String>) -> Self {
        Self {
            reset_key,
            audio_url,
            audio: ProfileMusicAudio::default(),
            duration: None,
            current_time: 0.0,
            playing: false,
            ended: false,
            seeking: false,
            pending_seek: None,
            youtube_active: false,
            busy: false,
            tick: None,
        }
    }

    fn reset(&mut self, reset_key: String, audio_url: Option<String>) {
        *self = Self::new(reset_key, audio_url);
    }

    fn start_tick(&mut self, cx: &mut Context<Self>) {
        self.tick = Some(cx.spawn(async move |state, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                let keep_going = state
                    .update(cx, |state, cx| {
                        let keep_going = state.poll();
                        cx.notify();
                        keep_going
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn poll(&mut self) -> bool {
        if !self.seeking
            && let Some(position) = self.audio.position()
        {
            self.current_time = position;
        }
        if self.audio.has_live_player() {
            return true;
        }
        self.playing = false;
        self.ended = true;
        self.current_time = self.duration.unwrap_or(self.current_time);
        false
    }

    fn fail(&mut self, has_youtube: bool, cx: &mut Context<Self>) {
        self.playing = false;
        if has_youtube {
            self.youtube_active = true;
        } else {
            crate::components::toast::show_error(t("settings:profile.music.couldNotPlay"), cx);
        }
    }

    fn begin_playback(&mut self, has_youtube: bool, cx: &mut Context<Self>) {
        let from = if self.ended { 0.0 } else { self.current_time };
        self.ended = false;
        let gain = volume_to_gain(profile_music_store::volume(cx));
        match self.audio.start(from, gain) {
            Ok(duration) => {
                if duration.is_some() {
                    self.duration = duration;
                }
                self.current_time = from;
                self.playing = true;
                self.start_tick(cx);
            }
            Err(error) => {
                eprintln!("failed to play profile music: {error:#}");
                self.fail(has_youtube, cx);
            }
        }
    }

    fn toggle(&mut self, display: &MusicBlockDisplay, rest: &RestClient, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match display.playback_mode(self.audio_url.as_deref()) {
            None => return,
            Some(MusicPlaybackMode::Youtube) => {
                self.youtube_active = !self.youtube_active;
                cx.notify();
                return;
            }
            Some(MusicPlaybackMode::Audio) => {}
        }
        if self.playing {
            self.audio.pause();
            self.playing = false;
            self.tick = None;
            cx.notify();
            return;
        }
        let has_youtube = display.youtube_video_id.is_some();
        if self.audio.has_live_player() && !self.ended {
            self.audio.resume();
            self.playing = true;
            self.start_tick(cx);
            cx.notify();
            return;
        }
        let track = display.track.clone().filter(|_| !display.is_full_song());
        let fallback_url = self.audio_url.clone();
        let loaded_url = self.audio.loaded_url().map(str::to_owned);
        let rest = rest.clone();
        self.busy = true;
        let fetch = Tokio::spawn(cx, async move {
            let next_url = match track {
                Some(track) => rest
                    .profile_music_preview(&track.source, &track.id)
                    .await
                    .ok()
                    .or(fallback_url),
                None => fallback_url,
            };
            let download = match &next_url {
                Some(url) if loaded_url.as_deref() != Some(url.as_str()) => {
                    Some(download_audio(url).await)
                }
                _ => None,
            };
            (next_url, download)
        });
        cx.spawn(async move |state, cx| {
            let Ok((next_url, download)) = fetch.await else {
                return;
            };
            let _ = state.update(cx, |state, cx| {
                state.busy = false;
                let Some(url) = next_url else {
                    state.fail(has_youtube, cx);
                    cx.notify();
                    return;
                };
                state.audio_url = Some(url.clone());
                match download {
                    Some(Ok(bytes)) => {
                        state.audio.set_loaded(LoadedAudio::new(url, bytes));
                        state.duration = None;
                        state.current_time = 0.0;
                        state.ended = false;
                        state.begin_playback(has_youtube, cx);
                    }
                    Some(Err(error)) => {
                        eprintln!("failed to download profile music: {error:#}");
                        state.fail(has_youtube, cx);
                    }
                    None => state.begin_playback(has_youtube, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn scrub(&mut self, seconds: f64) {
        self.seeking = true;
        self.pending_seek = Some(seconds);
        self.current_time = seconds;
    }

    fn commit_scrub(&mut self) {
        if let Some(seconds) = self.pending_seek.take() {
            self.audio.seek(seconds);
            self.current_time = seconds;
            self.ended = false;
        }
        self.seeking = false;
    }
}

fn slider_frame(scale: super::BlockScale) -> gpui::Div {
    let dimensions = resolve_slider_dimensions(SliderProps::default().size);
    div()
        .w_full()
        .min_w_0()
        .px(scale.spacing(1.25))
        .py(px((dimensions.thumb - dimensions.track) / 2.0))
        .overflow_hidden()
}

fn times_text(text: String, scale: super::BlockScale) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_size(scale.font_xs())
        .text_color(white(0.65))
        .child(text)
}

#[derive(Default)]
struct MusicFit {
    fit: f32,
    frame_size: std::cell::Cell<Option<gpui::Size<gpui::Pixels>>>,
}

fn fit_scale(
    frame_size: gpui::Size<gpui::Pixels>,
    content_height: f32,
    base_scale: f32,
    current_fit: f32,
) -> Option<f32> {
    let unit_scale = base_scale * current_fit;
    if content_height <= 0.0 || unit_scale <= 0.0 || base_scale <= 0.0 {
        return None;
    }
    let width_units = f32::from(frame_size.width) / base_scale;
    let height_units = f32::from(frame_size.height) / base_scale;
    let content_units = content_height / unit_scale;
    Some(
        (width_units / MUSIC_BASE_WIDTH)
            .min(height_units / content_units)
            .clamp(MUSIC_MIN_SCALE, MUSIC_MAX_SCALE),
    )
}

pub fn music_block(
    fields: MusicFields,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let base_scale = frame.scale.0;
    let fit_state: Entity<MusicFit> =
        window.use_keyed_state(element_key(context, "music-fit"), cx, |_window, _cx| {
            MusicFit {
                fit: 1.0,
                ..MusicFit::default()
            }
        });
    let fit = fit_state.read(cx).fit;
    let scale = super::BlockScale(base_scale * fit);
    let owner_id = context.owner_id.to_owned();
    let display = music_block_display(
        MusicBlockFields {
            title: fields.title,
            artists: fields.artists,
            image: fields.image,
            preview_url: fields.preview_url,
            track_url: fields.track_url,
            track: fields.track,
            youtube_url: fields.youtube_url,
            audio_hash: fields.audio_hash,
        },
        |hash| context.rest.profile_music_audio_url(&owner_id, hash),
    );
    let reset_key = format!(
        "{}|{}|{}|{}",
        display.initial_audio_url.as_deref().unwrap_or_default(),
        display.youtube_video_id.as_deref().unwrap_or_default(),
        display
            .track
            .as_ref()
            .map(|track| track.id.as_str())
            .unwrap_or_default(),
        display
            .track
            .as_ref()
            .map(|track| track.source.as_str())
            .unwrap_or_default(),
    );
    let initial_url = display.initial_audio_url.clone();
    let state: Entity<MusicBlockState> = {
        let reset_key = reset_key.clone();
        window.use_keyed_state(element_key(context, "music-state"), cx, |_window, _cx| {
            MusicBlockState::new(reset_key, initial_url)
        })
    };
    if state.read(cx).reset_key != reset_key {
        let initial_url = display.initial_audio_url.clone();
        state.update(cx, |state, _cx| state.reset(reset_key, initial_url));
    }
    let (audio_url, playing, youtube_active, duration, current_time) = {
        let snapshot = state.read(cx);
        (
            snapshot.audio_url.clone(),
            snapshot.playing,
            snapshot.youtube_active,
            snapshot.duration,
            snapshot.current_time,
        )
    };
    let playback_mode = display.playback_mode(audio_url.as_deref());
    let is_playing = match playback_mode {
        Some(MusicPlaybackMode::Youtube) => youtube_active,
        _ => playing,
    };
    if playback_mode == Some(MusicPlaybackMode::Youtube)
        && youtube_active
        && let Some(video_id) = display.youtube_video_id.as_deref()
    {
        crate::stores::web_embed_store::place_hidden(
            &element_key(context, "music-youtube"),
            &format!("https://www.youtube.com/embed/{video_id}?autoplay=1"),
            cx,
        );
    }
    let source_badge = display.source_badge(audio_url.as_deref());
    let volume = profile_music_store::volume(cx);
    let theme = cx.theme().clone();
    let image = display.image.clone();
    let backdrop = image
        .as_deref()
        .and_then(|url| crate::stores::blurred_image_store::get(url, cx));
    let fill = super::background_fill(background_color, cx);
    let elevation = if image.is_some() {
        0
    } else {
        paper::embossed(PAPER_ELEVATION_EMBOSSED, PAPER_ELEVATION)
    };
    let artwork_fallback = dynamic_elevation(
        theme.colors.surface.solid(),
        paper::embossed(PAPER_ELEVATION_EMBOSSED, PAPER_ELEVATION),
    );
    let artwork = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(scale.px(ARTWORK_SIZE))
        .rounded(scale.px(ARTWORK_RADIUS))
        .overflow_hidden()
        .border_1()
        .border_color(white(0.14))
        .shadow(vec![BoxShadow {
            color: black(0.35),
            offset: point(px(0.0), scale.px(10.0)),
            blur_radius: scale.px(22.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .when(image.is_none(), |artwork| artwork.bg(artwork_fallback))
        .child(match &image {
            Some(url) => img(url.clone())
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => Icon::new(IconName::MusicNotes)
                .size(scale.px(ARTWORK_ICON_SIZE))
                .color(white(0.85))
                .into_any_element(),
        });
    let details = div()
        .flex()
        .flex_col()
        .gap(scale.spacing(0.25))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_size(scale.font_sm())
                .font_weight(FontWeight::BOLD)
                .text_color(theme.typography.colors.primary)
                .overflow_hidden()
                .text_ellipsis()
                .line_clamp(2)
                .child(display.title.clone()),
        )
        .children(display.artists.clone().map(|artists| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_size(scale.font_xs())
                .text_color(theme.typography.colors.accent)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(artists)
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(scale.spacing(0.75))
                .min_w_0()
                .children(source_badge.map(|badge| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_size(scale.font_xs())
                        .text_color(theme.typography.colors.muted)
                        .child(badge)
                }))
                .when(display.from_itunes(), |row| {
                    row.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_size(scale.font_xs())
                            .text_color(theme.typography.colors.muted)
                            .child(t("settings:profile.music.courtesyOfItunes")),
                    )
                }),
        );
    let scrubber = (playback_mode == Some(MusicPlaybackMode::Audio)).then(|| {
        let seek_max = duration.unwrap_or(if display.is_full_song() {
            0.0
        } else {
            PREVIEW_FALLBACK_SECONDS
        });
        let seek_value = duration.map_or(current_time, |duration| current_time.min(duration));
        let scrub_state = state.clone();
        let commit_state = state.clone();
        let volume_state = state.clone();
        let duration_label = match duration {
            Some(duration) => format_time(duration),
            None if display.is_full_song() => UNKNOWN_DURATION.to_owned(),
            None => PREVIEW_DURATION_LABEL.to_owned(),
        };
        div()
            .flex()
            .flex_col()
            .gap(scale.spacing(0.5))
            .min_w_0()
            .w_full()
            .child(
                slider_frame(scale).child(
                    Slider::new(
                        element_key(context, "music-seek"),
                        SliderProps {
                            min: 0.0,
                            max: seek_max.max(0.0) as f32,
                            step: SEEK_STEP,
                            ..SliderProps::default()
                        },
                        seek_value as f32,
                    )
                    .on_change(move |value, _window, cx| {
                        scrub_state.update(cx, |state, cx| {
                            state.scrub(f64::from(value));
                            cx.notify();
                        });
                    })
                    .on_change_committed(move |_value, _window, cx| {
                        commit_state.update(cx, |state, cx| {
                            state.commit_scrub();
                            cx.notify();
                        });
                    }),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(times_text(format_time(current_time), scale))
                    .child(times_text(duration_label, scale)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(scale.spacing(0.35))
                    .p(scale.spacing(1.0))
                    .rounded(scale.px(PANEL_RADIUS))
                    .bg(white(0.04))
                    .border_1()
                    .border_color(white(0.08))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(times_text(t("common:media.volume").to_owned(), scale))
                            .child(times_text(format!("{volume}%"), scale)),
                    )
                    .child(
                        slider_frame(scale).child(
                            Slider::new(
                                element_key(context, "music-volume"),
                                SliderProps {
                                    min: 0.0,
                                    max: 100.0,
                                    ..SliderProps::default()
                                },
                                f32::from(volume),
                            )
                            .on_change(move |value, _window, cx| {
                                let next = profile_music_store::set_volume(value, cx);
                                volume_state.update(cx, |state, cx| {
                                    state.audio.set_gain(volume_to_gain(next));
                                    cx.notify();
                                });
                            }),
                        ),
                    ),
            )
    });
    let button_size = SizeValue::Pixels(BUTTON_FONT_SIZE * scale.0);
    let toggle_state = state.clone();
    let toggle_rest = context.rest.clone();
    let toggle_display = display.clone();
    let play_button = playback_mode.map(|_| {
        Button::new(
            element_key(context, "music-toggle"),
            if is_playing {
                t("common:media.pause")
            } else {
                t("common:media.play")
            },
            ButtonProps {
                color: Color::Primary.into(),
                size: button_size,
                ..crate::components::button::default_props()
            },
        )
        .start_decorator(Icon::new(if is_playing {
            IconName::Pause
        } else {
            IconName::Play
        }))
        .on_click(move |_event, _window, cx| {
            toggle_state.update(cx, |state, cx| {
                state.toggle(&toggle_display, &toggle_rest, cx);
            });
        })
    });
    let attribution = display.from_itunes().then(|| {
        apple_music_attribution(
            element_key(context, "music-apple-badge"),
            display.open_url.clone(),
            true,
            false,
            cx,
        )
    });
    let open_button = display
        .open_url
        .clone()
        .filter(|_url| !display.from_itunes())
        .map(|url| {
            Button::new(
                element_key(context, "music-open"),
                t("common:open"),
                ButtonProps {
                    color: Color::Neutral.into(),
                    variant: Variant::Plain,
                    size: button_size,
                    ..crate::components::button::default_props()
                },
            )
            .start_decorator(Icon::new(IconName::ArrowSquareOut))
            .on_click(move |_event, _window, cx| cx.open_url(&url))
        });
    let surface = super::without_outline(
        paper(
            mutualzz_ui::PaperProps {
                elevation,
                ..paper::default_props()
            },
            cx,
        ),
        frame,
    );
    let surface = if frame.glass {
        surface.bg(gpui::transparent_black()).shadow(Vec::new())
    } else {
        surface
    };
    super::with_glass_blur(surface, frame)
        .relative()
        .flex_col()
        .size_full()
        .min_w_0()
        .max_w_full()
        .rounded(frame.radius())
        .overflow_hidden()
        .children(fill.map(|fill| super::background_fill_layer(fill, frame)))
        .children(backdrop.map(|backdrop| {
            div()
                .absolute()
                .top(gpui::relative(-BACKDROP_OVERSCAN))
                .left(gpui::relative(-BACKDROP_OVERSCAN))
                .size(gpui::relative(1.0 + BACKDROP_OVERSCAN * 2.0))
                .flex()
                .opacity(BACKDROP_OPACITY)
                .child(img(backdrop).size_full().object_fit(ObjectFit::Cover))
        }))
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.0,
            linear_color_stop(black(0.15), 0.0),
            linear_color_stop(black(0.45), 1.0),
        )))
        .child({
            let frame_fit = fit_state.clone();
            let content_fit = fit_state.clone();
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .justify_center()
                .overflow_hidden()
                .child(
                    gpui::canvas(
                        move |bounds, _window, cx| {
                            frame_fit.read(cx).frame_size.set(Some(bounds.size));
                        },
                        |_bounds, (), _window, _cx| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{}-music-content", context.key)))
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(scale.spacing(2.5))
                        .p(scale.spacing(1.25))
                        .min_w_0()
                        .max_w_full()
                        .flex_none()
                        .child(
                            gpui::canvas(
                                move |bounds, window, cx| {
                                    let (current_fit, frame_size) = {
                                        let state = content_fit.read(cx);
                                        (state.fit, state.frame_size.get())
                                    };
                                    let Some(frame_size) = frame_size else {
                                        return;
                                    };
                                    let Some(next_fit) = fit_scale(
                                        frame_size,
                                        f32::from(bounds.size.height),
                                        base_scale,
                                        current_fit,
                                    ) else {
                                        return;
                                    };
                                    if (next_fit - current_fit).abs() > MUSIC_SCALE_STEP {
                                        content_fit.update(cx, |state, _cx| state.fit = next_fit);
                                        window.refresh();
                                    }
                                },
                                |_bounds, (), _window, _cx| {},
                            )
                            .absolute()
                            .size_full(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(scale.spacing(1.25))
                                .min_w_0()
                                .child(artwork)
                                .child(details),
                        )
                        .children(scrubber)
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(scale.spacing(0.75))
                                .children(play_button)
                                .children(open_button)
                                .children(attribution.map(|badge| div().ml_auto().child(badge))),
                        ),
                )
        })
        .into_any_element()
}
