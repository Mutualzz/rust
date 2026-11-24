use mutualzz_i18n::t;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FontWeight, Hsla, ObjectFit, Pixels, Task, Window,
    anchored, deferred, div, hsla, img, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::profile::music::{ProfileMusic, download_audio, format_time, volume_to_gain};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, PaperProps, Slider, SliderProps,
    StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::profile::shared::apple_music_attribution::apple_music_attribution;
use crate::components::profile::shared::profile_music_audio::{LoadedAudio, ProfileMusicAudio};
use crate::stores::{profile_music_store, web_embed_store};

const TICK_INTERVAL: Duration = Duration::from_millis(250);
const PLAYER_WIDTH: f32 = 340.0;
const PLAYER_OFFSET: f32 = 8.0;
const WINDOW_MARGIN: f32 = 8.0;
const PLAYER_RADIUS: f32 = 12.0;
const PLAYER_ELEVATION: u8 = 1;
const PLAYER_ELEVATION_EMBOSSED: u8 = 5;
const ARTWORK_SIZE: f32 = 40.0;
const ARTWORK_RADIUS: f32 = 8.0;
const ARTWORK_ICON_SIZE: f32 = 20.0;
const PANEL_RADIUS: f32 = 10.0;
const SEEK_STEP: f32 = 0.25;

fn white(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

pub struct ProfileMusicPlayer {
    music: ProfileMusic,
    owner_id: String,
    rest: RestClient,
    audio: ProfileMusicAudio,
    playback_url: Option<String>,
    embed_src: Option<String>,
    duration: Option<f64>,
    current_time: f64,
    playing: bool,
    ended: bool,
    seeking: bool,
    pending_seek: Option<f64>,
    busy: bool,
    open: bool,
    trigger_bounds: Option<Bounds<Pixels>>,
    tick: Option<Task<()>>,
}

impl ProfileMusicPlayer {
    pub fn new(
        music: ProfileMusic,
        owner_id: String,
        rest: RestClient,
        auto_play: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let playback_url =
            music.initial_playback_url(|hash| rest.profile_music_audio_url(&owner_id, hash));
        let mut player = Self {
            music,
            owner_id,
            rest,
            audio: ProfileMusicAudio::default(),
            playback_url,
            embed_src: None,
            duration: None,
            current_time: 0.0,
            playing: false,
            ended: false,
            seeking: false,
            pending_seek: None,
            busy: false,
            open: false,
            trigger_bounds: None,
            tick: None,
        };
        if auto_play && !player.is_itunes_track() && player.playable() {
            player.start_playback(true, cx);
        }
        player
    }

    fn is_itunes_track(&self) -> bool {
        self.music.audio_hash.is_none()
            && self
                .music
                .music_track
                .as_ref()
                .is_some_and(|track| track.source == "itunes")
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if !open && self.is_itunes_track() && self.playing {
            self.pause(cx);
        }
        cx.notify();
    }

    fn playable(&self) -> bool {
        self.music
            .can_play(|hash| self.rest.profile_music_audio_url(&self.owner_id, hash))
    }

    fn start_tick(&mut self, cx: &mut Context<Self>) {
        self.tick = Some(cx.spawn(async move |player, cx| {
            loop {
                cx.background_executor().timer(TICK_INTERVAL).await;
                let keep_going = player
                    .update(cx, |player, cx| {
                        let keep_going = player.poll();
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

    fn fall_back_to_embed(&mut self, silent: bool, cx: &mut Context<Self>) {
        match self.music.hidden_embed_url() {
            Some(embed_src) => {
                self.embed_src = Some(embed_src);
                self.playing = true;
            }
            None => {
                if !silent {
                    crate::components::toast::show_error(
                        t("settings:profile.music.couldNotPlay"),
                        cx,
                    );
                }
                self.playing = false;
            }
        }
        cx.notify();
    }

    fn start_playback(&mut self, silent: bool, cx: &mut Context<Self>) {
        if !self.music.has_preview() {
            self.fall_back_to_embed(silent, cx);
            return;
        }
        if self.busy {
            return;
        }
        self.busy = true;
        let rest = self.rest.clone();
        let uploaded_url = self
            .music
            .audio_hash
            .as_deref()
            .map(|hash| rest.profile_music_audio_url(&self.owner_id, hash));
        let track = self.music.music_track.clone();
        let preview_url = self.music.preview_url.clone();
        let loaded_url = self.audio.loaded_url().map(str::to_owned);
        let request = Tokio::spawn(cx, async move {
            let next_url = match (uploaded_url, track) {
                (Some(url), _) => Some(url),
                (None, Some(track)) => rest
                    .profile_music_preview(&track.source, &track.id)
                    .await
                    .ok()
                    .or(preview_url),
                (None, None) => preview_url,
            };
            let download = match &next_url {
                Some(url) if loaded_url.as_deref() != Some(url.as_str()) => {
                    Some(download_audio(url).await)
                }
                _ => None,
            };
            (next_url, download)
        });
        cx.spawn(async move |player, cx| {
            let Ok((next_url, download)) = request.await else {
                return;
            };
            let _ = player.update(cx, |player, cx| {
                player.busy = false;
                let Some(url) = next_url else {
                    player.fall_back_to_embed(silent, cx);
                    return;
                };
                player.playback_url = Some(url.clone());
                match download {
                    Some(Ok(bytes)) => {
                        player.audio.set_loaded(LoadedAudio::new(url, bytes));
                        player.duration = None;
                        player.current_time = 0.0;
                        player.ended = false;
                    }
                    Some(Err(error)) => {
                        eprintln!("failed to download profile music: {error:#}");
                        player.fall_back_to_embed(silent, cx);
                        return;
                    }
                    None => {}
                }
                if player.audio.has_live_player() && !player.ended {
                    player.audio.resume();
                    player.playing = true;
                    player.start_tick(cx);
                    cx.notify();
                    return;
                }
                let from = if player.ended {
                    0.0
                } else {
                    player.current_time
                };
                player.ended = false;
                let gain = volume_to_gain(profile_music_store::volume(cx));
                match player.audio.start(from, gain) {
                    Ok(duration) => {
                        if duration.is_some() {
                            player.duration = duration;
                        }
                        player.current_time = from;
                        player.playing = true;
                        player.start_tick(cx);
                    }
                    Err(error) => {
                        eprintln!("failed to play profile music: {error:#}");
                        player.fall_back_to_embed(silent, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pause(&mut self, cx: &mut Context<Self>) {
        self.audio.pause();
        self.embed_src = None;
        self.playing = false;
        self.tick = None;
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.playing {
            self.pause(cx);
        } else {
            self.start_playback(false, cx);
        }
    }
}

fn time_text(text: String) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(white(0.72))
        .child(text)
}

fn player_card(player: &Entity<ProfileMusicPlayer>, cx: &App) -> AnyElement {
    let snapshot = player.read(cx);
    let theme = cx.theme();
    let music = &snapshot.music;
    let playing = snapshot.playing;
    let playable = snapshot.playable();
    let label = music.label();
    let open_url = music.open_url().map(str::to_owned);
    let from_itunes = music.audio_hash.is_none()
        && music
            .music_track
            .as_ref()
            .is_some_and(|track| track.source == "itunes");
    let attribution_url = open_url.clone();
    let show_scrubber = music.audio_hash.is_some() && snapshot.playback_url.is_some();
    let show_volume = music.has_preview() && snapshot.playback_url.is_some();
    let duration = snapshot.duration;
    let current_time = snapshot.current_time;
    let volume = profile_music_store::volume(cx);
    let toggle_player = player.clone();
    let scrub_player = player.clone();
    let commit_player = player.clone();
    let volume_player = player.clone();
    paper(
        PaperProps {
            elevation: paper::embossed(PLAYER_ELEVATION_EMBOSSED, PLAYER_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .rounded(px(PLAYER_RADIUS))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .p(theme_spacing(1.25))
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
                            .size(px(ARTWORK_SIZE))
                            .rounded(px(ARTWORK_RADIUS))
                            .overflow_hidden()
                            .when(music.image.is_none(), |artwork| artwork.bg(white(0.12)))
                            .child(match music.image.clone() {
                                Some(url) => img(url)
                                    .rounded(px(ARTWORK_RADIUS))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover)
                                    .into_any_element(),
                                None => Icon::new(IconName::MusicNotes)
                                    .size(px(ARTWORK_ICON_SIZE))
                                    .color(white(0.85))
                                    .into_any_element(),
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(theme_spacing(0.25))
                            .child(
                                div()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.typography.colors.primary)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(label),
                            )
                            .children(music.author_name.clone().map(|author| {
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(theme.typography.colors.accent)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(author)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .gap(theme_spacing(0.75))
                            .child(
                                Button::new(
                                    "profile-music-toggle",
                                    if playing {
                                        t("common:media.pause")
                                    } else {
                                        t("common:media.play")
                                    },
                                    ButtonProps {
                                        color: Color::Primary.into(),
                                        size: SizeValue::Size(Size::Sm),
                                        disabled: !playable,
                                        ..crate::components::button::default_props()
                                    },
                                )
                                .start_decorator(Icon::new(if playing {
                                    IconName::Pause
                                } else {
                                    IconName::Play
                                }))
                                .on_click(
                                    move |_event, _window, cx| {
                                        toggle_player.update(cx, |player, cx| player.toggle(cx));
                                    },
                                ),
                            )
                            .children(open_url.filter(|_url| !from_itunes).map(|url| {
                                Button::new(
                                    "profile-music-open",
                                    t("common:open"),
                                    ButtonProps {
                                        color: Color::Neutral.into(),
                                        variant: Variant::Plain,
                                        size: SizeValue::Size(Size::Sm),
                                        ..crate::components::button::default_props()
                                    },
                                )
                                .start_decorator(Icon::new(IconName::ArrowSquareOut))
                                .on_click(move |_event, _window, cx| cx.open_url(&url))
                            })),
                    ),
            )
            .when(from_itunes, |card| {
                card.child(apple_music_attribution(
                    "profile-music-apple-badge",
                    attribution_url,
                    true,
                    true,
                    cx,
                ))
            })
            .when(show_scrubber, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .child(
                            Slider::new(
                                "profile-music-seek",
                                SliderProps {
                                    min: 0.0,
                                    max: duration.unwrap_or(0.0).max(0.0) as f32,
                                    step: SEEK_STEP,
                                    ..SliderProps::default()
                                },
                                duration.map_or(current_time, |duration| current_time.min(duration))
                                    as f32,
                            )
                            .on_change(move |value, _window, cx| {
                                scrub_player.update(cx, |player, cx| {
                                    player.seeking = true;
                                    player.pending_seek = Some(f64::from(value));
                                    player.current_time = f64::from(value);
                                    cx.notify();
                                });
                            })
                            .on_change_committed(
                                move |_value, _window, cx| {
                                    commit_player.update(cx, |player, cx| {
                                        if let Some(seconds) = player.pending_seek.take() {
                                            player.audio.seek(seconds);
                                            player.current_time = seconds;
                                            player.ended = false;
                                        }
                                        player.seeking = false;
                                        cx.notify();
                                    });
                                },
                            ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .child(time_text(format_time(current_time)))
                                .child(time_text(format_time(duration.unwrap_or(0.0)))),
                        ),
                )
            })
            .when(show_volume, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .p(theme_spacing(1.0))
                        .rounded(px(PANEL_RADIUS))
                        .bg(white(0.04))
                        .border_1()
                        .border_color(white(0.08))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(time_text(t("common:media.volume").to_owned()))
                                .child(time_text(format!("{volume}%"))),
                        )
                        .child(
                            Slider::new(
                                "profile-music-volume",
                                SliderProps {
                                    min: 0.0,
                                    max: 100.0,
                                    ..SliderProps::default()
                                },
                                f32::from(volume),
                            )
                            .on_change(move |value, _window, cx| {
                                let next = profile_music_store::set_volume(value, cx);
                                volume_player.update(cx, |player, cx| {
                                    player.audio.set_gain(volume_to_gain(next));
                                    cx.notify();
                                });
                            }),
                        ),
                )
            }),
    )
    .into_any_element()
}

pub fn profile_music_title_bar_button(
    player: &Entity<ProfileMusicPlayer>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let snapshot = player.read(cx);
    let open = snapshot.open;
    let trigger_bounds = snapshot.trigger_bounds;
    if let Some(embed_src) = snapshot.embed_src.clone() {
        web_embed_store::place_hidden("profile-music-title-bar", &embed_src, cx);
    }
    let toggle_player = player.clone();
    let bounds_player = player.clone();
    let close_player = player.clone();
    let viewport_width = f32::from(window.viewport_size().width);
    let popover = open.then_some(trigger_bounds).flatten().map(|bounds| {
        let left = (f32::from(bounds.right()) - PLAYER_WIDTH)
            .max(WINDOW_MARGIN)
            .min((viewport_width - PLAYER_WIDTH - WINDOW_MARGIN).max(WINDOW_MARGIN));
        deferred(
            anchored()
                .position(point(px(left), bounds.bottom() + px(PLAYER_OFFSET)))
                .child(
                    div()
                        .id("profile-music-player")
                        .occlude()
                        .w(px(PLAYER_WIDTH))
                        .on_mouse_down_out(move |_event, _window, cx| {
                            close_player.update(cx, |player, cx| player.set_open(false, cx));
                        })
                        .child(mutualzz_ui::occluder())
                        .child(player_card(player, cx)),
                ),
        )
        .with_priority(2)
    });
    div()
        .relative()
        .child(
            IconButton::new(
                "profile-music-title-bar",
                Icon::new(IconName::MusicNotes).weight(if open {
                    Weight::Fill
                } else {
                    Weight::Regular
                }),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: if open { Variant::Soft } else { Variant::Plain },
                    color: Color::Warning.into(),
                    ..crate::components::icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, _window, cx| {
                toggle_player.update(cx, |player, cx| {
                    let open = !player.open;
                    player.set_open(open, cx);
                });
            }),
        )
        .child(
            gpui::canvas(
                move |bounds, _window, cx| {
                    bounds_player.update(cx, |player, _cx| player.trigger_bounds = Some(bounds));
                },
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .children(popover)
        .into_any_element()
}
