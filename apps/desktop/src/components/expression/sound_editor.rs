use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FontWeight, SharedString, Subscription, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::expressions::{file_stem_name, sanitize_sticker_name};
use mutualzz_client::forums::ForumReactionValue;
use mutualzz_client::sound_editing::{
    POSITION_STEP_MS, SOUND_MAX_BYTES, SOUND_MAX_DURATION_MS, SoundTrim, TRIM_STEP_MS,
    WAVEFORM_BARS, WAVEFORM_MAX_BYTES, ZOOM_VIEW_MS, format_seconds, waveform_peaks,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{EXPRESSION_TYPE_SOUND, Expression};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, InputState, Modal,
    ModalCloseHandler, PaperProps, Slider, SliderProps, SliderValueLabelDisplay, StyledTypography,
    Tooltip,
};
use mutualzz_ui_core::{
    Breakpoint, Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant,
    breakpoint_for_width, theme_spacing,
};

use super::editor_form::{FieldErrors, PendingFile, danger_text, name_input};
use crate::components::forum::forum_emoji_picker::{ForumEmojiPickerProps, forum_emoji_picker};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::paper::{self, paper};
use crate::components::{button, icon_button, tooltip};
use crate::routes::authenticated::with_sound_bytes;
use crate::stores::sound_store::{
    SoundboardPlayback, decode_sound, play_preview, play_preview_clip, previewing_sound,
    set_preview_volume, stop_preview,
};

const MODAL_RADIUS: f32 = 8.0;
const MODAL_WIDTH: f32 = 560.0;
const SMALL_WIDTH_FRACTION: f32 = 0.9;
const WAVEFORM_HEIGHT: f32 = 72.0;
const OVERVIEW_HEIGHT: f32 = 32.0;
const UNSELECTED_BAR_OPACITY: f32 = 0.35;

#[derive(Clone)]
pub enum SoundEditorTarget {
    New {
        file: PendingFile,
        space_id: Option<String>,
    },
    Existing(Expression),
}

impl SoundEditorTarget {
    fn key(&self) -> String {
        match self {
            Self::New { file, .. } => file.id.clone(),
            Self::Existing(sound) => sound.id.clone(),
        }
    }
}

pub struct SoundEditorProps {
    pub target: SoundEditorTarget,
    pub rest: RestClient,
    pub client_state: Entity<ClientState>,
    pub on_close: ModalCloseHandler,
}

struct SoundEditorState {
    name: Entity<InputState>,
    volume: f32,
    emoji: Option<ForumReactionValue>,
    bytes: Option<Arc<[u8]>>,
    samples: Option<(Arc<Vec<f32>>, u32)>,
    trim: Option<SoundTrim>,
    overview_peaks: Vec<f32>,
    detail_peaks: Vec<f32>,
    errors: FieldErrors,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl SoundEditorState {
    fn new(target: &SoundEditorTarget, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (initial_name, volume, emoji) = match target {
            SoundEditorTarget::New { file, .. } => {
                (file_stem_name(&file.filename).to_owned(), 1.0, None)
            }
            SoundEditorTarget::Existing(sound) => {
                let emoji = (sound.details.emoji_id.is_some()
                    || sound.details.emoji_name.is_some())
                .then(|| ForumReactionValue {
                    emoji_id: sound.details.emoji_id.clone(),
                    emoji_name: sound.details.emoji_name.clone(),
                });
                (sound.name.clone(), sound.sound_volume(), emoji)
            }
        };
        let (name, name_subscription) = name_input(
            &sanitize_sticker_name(&initial_name),
            EXPRESSION_TYPE_SOUND,
            window,
            cx,
        );
        name.update(cx, |input, cx| {
            input.set_placeholder(
                Some(t("settings:expressions.soundNamePlaceholder").into()),
                cx,
            )
        });
        let playback_subscription =
            cx.observe_global::<SoundboardPlayback>(|_state, cx| cx.notify());
        let release_preview = preview_id(target);
        cx.on_release(move |_state, cx| stop_own_preview(&release_preview, cx))
            .detach();
        let mut state = Self {
            name,
            volume,
            emoji,
            bytes: None,
            samples: None,
            trim: None,
            overview_peaks: Vec::new(),
            detail_peaks: Vec::new(),
            errors: FieldErrors::default(),
            pending: false,
            _subscriptions: vec![name_subscription, playback_subscription],
        };
        if let SoundEditorTarget::New { file, .. } = target
            && file.bytes.len() <= SOUND_MAX_BYTES
        {
            let bytes: Arc<[u8]> = Arc::from(file.bytes.as_slice());
            state.bytes = Some(bytes.clone());
            state.decode(bytes, cx);
        }
        state
    }

    fn decode(&mut self, bytes: Arc<[u8]>, cx: &mut Context<Self>) {
        let keep_samples = bytes.len() <= WAVEFORM_MAX_BYTES;
        let decoding = cx.background_spawn(async move { decode_sound(bytes, keep_samples) });
        cx.spawn(async move |state, cx| {
            let decoded = decoding.await;
            let _ = state.update(cx, |state, cx| {
                match decoded.filter(|decoded| decoded.duration_ms > 0.0) {
                    Some(decoded) => {
                        state.trim = Some(SoundTrim::new(decoded.duration_ms));
                        if !decoded.samples.is_empty() {
                            state.samples = Some((Arc::new(decoded.samples), decoded.sample_rate));
                        }
                        state.refresh_peaks(true);
                    }
                    None => {
                        state.errors.general = Some(t("settings:expressions.soundUnreadable"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_peaks(&mut self, overview: bool) {
        let (Some((samples, sample_rate)), Some(trim)) = (&self.samples, self.trim) else {
            return;
        };
        if overview && trim.is_zoomed() {
            self.overview_peaks =
                waveform_peaks(samples, *sample_rate, 0.0, trim.duration_ms, WAVEFORM_BARS);
        }
        self.detail_peaks = waveform_peaks(
            samples,
            *sample_rate,
            trim.view_min(),
            trim.view_max(),
            WAVEFORM_BARS,
        );
    }
}

fn preview_id(target: &SoundEditorTarget) -> String {
    format!("sound-editor-{}", target.key())
}

fn stop_own_preview(preview: &str, cx: &mut App) {
    if previewing_sound(cx) == Some(preview) {
        stop_preview(cx);
    }
}

fn waveform(
    peaks: Vec<f32>,
    highlight_from: f32,
    highlight_to: f32,
    height: f32,
    cx: &App,
) -> AnyElement {
    let selected_color = cx.theme().colors.primary;
    let muted_color = cx.theme().typography.colors.muted;
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, (), window, _cx| {
            if peaks.is_empty() {
                return;
            }
            let width = f32::from(bounds.size.width);
            let bar_width = width / peaks.len() as f32;
            for (index, peak) in peaks.iter().enumerate() {
                let position = (index as f32 + 0.5) / peaks.len() as f32;
                let selected = position >= highlight_from && position <= highlight_to;
                let bar_height = (peak * (height - 4.0)).max(2.0);
                let color = if selected {
                    selected_color
                } else {
                    muted_color.opacity(UNSELECTED_BAR_OPACITY)
                };
                window.paint_quad(fill(
                    Bounds::new(
                        point(
                            bounds.left() + px(index as f32 * bar_width + 1.0),
                            bounds.top() + px((height - bar_height) / 2.0),
                        ),
                        size(px((bar_width - 2.0).max(1.0)), px(bar_height)),
                    ),
                    color,
                ));
            }
        },
    )
    .w_full()
    .h(px(height))
    .into_any_element()
}

fn toggle_preview(
    state: &Entity<SoundEditorState>,
    target: &SoundEditorTarget,
    rest: &RestClient,
    cx: &mut App,
) {
    let preview = preview_id(target);
    if previewing_sound(cx) == Some(preview.as_str()) {
        stop_preview(cx);
        return;
    }
    let snapshot = state.read(cx);
    let volume = snapshot.volume;
    match target {
        SoundEditorTarget::Existing(sound) => {
            let url = rest.sound_url(&sound.id, &sound.asset_hash);
            let editor = state.downgrade();
            with_sound_bytes(url, cx, move |bytes, cx| {
                if editor.upgrade().is_some() {
                    play_preview(preview, bytes, volume, cx);
                }
            });
        }
        SoundEditorTarget::New { .. } => {
            let (Some(bytes), Some(trim)) = (snapshot.bytes.clone(), snapshot.trim) else {
                return;
            };
            let clip = (
                Duration::from_secs_f32(trim.start / 1000.0),
                Duration::from_secs_f32(trim.selected_ms() / 1000.0),
            );
            play_preview_clip(preview, bytes, volume, Some(clip), cx);
        }
    }
}

fn save(
    state: &Entity<SoundEditorState>,
    target: &SoundEditorTarget,
    rest: &RestClient,
    on_close: &ModalCloseHandler,
    window: &mut Window,
    cx: &mut App,
) {
    let snapshot = state.read(cx);
    if snapshot.pending {
        return;
    }
    let final_name = sanitize_sticker_name(snapshot.name.read(cx).text());
    if final_name.is_empty() {
        state.update(cx, |state, cx| {
            state.errors = FieldErrors::single("name", t("settings:expressions.nameEmpty"));
            cx.notify();
        });
        return;
    }
    let volume = snapshot.volume;
    let emoji_id = snapshot
        .emoji
        .as_ref()
        .and_then(|emoji| emoji.emoji_id.clone());
    let emoji_name = if emoji_id.is_some() {
        None
    } else {
        snapshot
            .emoji
            .as_ref()
            .and_then(|emoji| emoji.emoji_name.clone())
    };
    let trim = snapshot.trim;
    state.update(cx, |state, cx| {
        state.pending = true;
        cx.notify();
    });
    let rest = rest.clone();
    let request_target = target.clone();
    let request = Tokio::spawn(cx, async move {
        match request_target {
            SoundEditorTarget::Existing(sound) => {
                rest.update_expression(
                    &sound.id,
                    &serde_json::json!({
                        "name": final_name,
                        "volume": volume,
                        "emojiId": emoji_id,
                        "emojiName": emoji_name,
                    }),
                )
                .await
            }
            SoundEditorTarget::New { file, space_id } => {
                let mut fields = vec![
                    ("name", final_name),
                    ("type", EXPRESSION_TYPE_SOUND.to_string()),
                    ("volume", volume.to_string()),
                ];
                if let Some(space_id) = space_id {
                    fields.push(("spaceId", space_id));
                }
                if let Some(emoji_id) = emoji_id {
                    fields.push(("emojiId", emoji_id));
                }
                if let Some(emoji_name) = emoji_name {
                    fields.push(("emojiName", emoji_name));
                }
                if let Some(trim) = trim.filter(SoundTrim::is_trimmed) {
                    fields.push(("trimStartMs", trim.start.round().to_string()));
                    fields.push(("trimEndMs", trim.end.round().to_string()));
                }
                rest.upload_expression(file.upload(), fields).await
            }
        }
    });
    let state = state.downgrade();
    let on_close = on_close.clone();
    window
        .spawn(cx, async move |cx| {
            let outcome = request.await;
            let _ = cx.update(|window, cx| match outcome {
                Ok(Ok(())) => on_close(window, cx),
                Ok(Err(error)) => {
                    let _ = state.update(cx, |state, cx| {
                        state.pending = false;
                        state.errors = FieldErrors::from_rest(&error);
                        cx.notify();
                    });
                }
                Err(error) => {
                    let _ = state.update(cx, |state, cx| {
                        state.pending = false;
                        state.errors.general = Some(format!("{error:#}"));
                        cx.notify();
                    });
                }
            });
        })
        .detach();
}

fn field_title(text: String) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyMd)
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

fn seconds_label(value: f32) -> SharedString {
    format!("{} s", format_seconds(value)).into()
}

fn trim_section(
    state: &Entity<SoundEditorState>,
    trim: SoundTrim,
    preview: &str,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let muted = cx.theme().typography.colors.muted;
    let view_min = trim.view_min();
    let view_max = trim.view_max();
    let view_span = (view_max - view_min).max(1.0);
    let overview = trim.is_zoomed().then(|| {
        let position_state = state.downgrade();
        let position_preview = preview.to_owned();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .when(!snapshot.overview_peaks.is_empty(), |column| {
                column.child(waveform(
                    snapshot.overview_peaks.clone(),
                    trim.start / trim.duration_ms,
                    trim.end / trim.duration_ms,
                    OVERVIEW_HEIGHT,
                    cx,
                ))
            })
            .child(
                Slider::new(
                    "sound-editor-position",
                    SliderProps {
                        min: 0.0,
                        max: trim.duration_ms - ZOOM_VIEW_MS,
                        step: POSITION_STEP_MS,
                        value_label_display: SliderValueLabelDisplay::Auto,
                        ..SliderProps::default()
                    },
                    trim.view_start,
                )
                .value_label_format(seconds_label)
                .on_change(move |value, _window, cx| {
                    stop_own_preview(&position_preview, cx);
                    let _ = position_state.update(cx, |state, cx| {
                        if let Some(trim) = state.trim.as_mut()
                            && trim.move_view(value)
                        {
                            state.refresh_peaks(false);
                            cx.notify();
                        }
                    });
                }),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:expressions.trimPositionHint")),
            )
    });
    let trim_state = state.downgrade();
    let trim_preview = preview.to_owned();
    let hint = if trim.exceeds_max() {
        format!(
            "{} ",
            t_args(
                "settings:expressions.trimHint",
                &[("seconds", &(SOUND_MAX_DURATION_MS / 1000.0).to_string())],
            )
        )
    } else {
        " ".to_owned()
    };
    let selection = t_args(
        "settings:expressions.trimSelection",
        &[
            ("start", &format_seconds(trim.start)),
            ("end", &format_seconds(trim.end)),
            ("length", &format_seconds(trim.selected_ms())),
        ],
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .children(overview)
        .when(!snapshot.detail_peaks.is_empty(), |column| {
            column.child(waveform(
                snapshot.detail_peaks.clone(),
                (trim.start - view_min) / view_span,
                (trim.end - view_min) / view_span,
                WAVEFORM_HEIGHT,
                cx,
            ))
        })
        .child(
            Slider::range(
                "sound-editor-trim",
                SliderProps {
                    min: view_min,
                    max: view_max,
                    step: TRIM_STEP_MS,
                    value_label_display: SliderValueLabelDisplay::Auto,
                    ..SliderProps::default()
                },
                [trim.start, trim.end],
            )
            .value_label_format(seconds_label)
            .on_range_change(move |values, _window, cx| {
                let _ = trim_state.update(cx, |state, cx| {
                    if let Some(trim) = state.trim.as_mut()
                        && trim.change(values)
                    {
                        cx.notify();
                    }
                });
                stop_own_preview(&trim_preview, cx);
            }),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(format!("{hint}{selection}")),
        )
        .into_any_element()
}

pub fn sound_editor(props: SoundEditorProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let SoundEditorProps {
        target,
        rest,
        client_state,
        on_close,
    } = props;
    let key = SharedString::from(format!("sound-editor-{}", target.key()));
    let init_target = target.clone();
    let state = window.use_keyed_state(key, cx, move |window, cx| {
        SoundEditorState::new(&init_target, window, cx)
    });
    let preview = preview_id(&target);
    let close_preview = preview.clone();
    let close_handler = on_close.clone();
    let close: ModalCloseHandler = Rc::new(move |window, cx| {
        stop_own_preview(&close_preview, cx);
        close_handler(window, cx);
    });

    let snapshot = state.read(cx);
    let existing = matches!(target, SoundEditorTarget::Existing(_));
    let too_large = match &target {
        SoundEditorTarget::New { file, .. } => file.bytes.len() > SOUND_MAX_BYTES,
        SoundEditorTarget::Existing(_) => false,
    };
    let decoded = snapshot.trim.is_some();
    let can_preview = existing || decoded;
    let ready = existing || (decoded && !too_large);
    let pending = snapshot.pending;
    let errors = snapshot.errors.clone();
    let name = snapshot.name.clone();
    let volume = snapshot.volume;
    let emoji = snapshot.emoji.clone();
    let trim = snapshot.trim;
    let playing = previewing_sound(cx) == Some(preview.as_str());
    let muted = cx.theme().typography.colors.muted;
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let width = if breakpoint < Breakpoint::Md {
        window.viewport_size().width * SMALL_WIDTH_FRACTION
    } else {
        px(MODAL_WIDTH)
    };

    let trim_element = (!existing)
        .then_some(trim)
        .flatten()
        .map(|trim| trim_section(&state, trim, &preview, cx));

    let preview_label = if playing {
        t("settings:expressions.stopPreview")
    } else {
        t("settings:expressions.playPreview")
    };
    let toggle_state = state.clone();
    let toggle_target = target.clone();
    let toggle_rest = rest.clone();
    let preview_button = Tooltip::new(
        "sound-editor-preview-tooltip",
        tooltip::props(preview_label.clone()),
    )
    .child(
        IconButton::new(
            "sound-editor-preview",
            Icon::new(if playing {
                IconName::Stop
            } else {
                IconName::Play
            })
            .weight(Weight::Fill),
            IconButtonProps {
                disabled: !can_preview,
                ..icon_button::default_props(cx)
            },
        )
        .aria_label(preview_label)
        .on_click(move |_event, _window, cx| {
            toggle_preview(&toggle_state, &toggle_target, &toggle_rest, cx)
        }),
    );
    let volume_state = state.downgrade();
    let volume_preview = preview.clone();
    let volume_row = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(field_title(t("settings:expressions.soundVolume")))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(3.0))
                .child(preview_button)
                .child(
                    div().flex_1().min_w_0().child(
                        Slider::new(
                            "sound-editor-volume",
                            SliderProps {
                                min: 0.0,
                                max: 1.0,
                                step: 0.01,
                                value_label_display: SliderValueLabelDisplay::Auto,
                                ..SliderProps::default()
                            },
                            volume,
                        )
                        .value_label_format(|value| format!("{}%", (value * 100.0).round()).into())
                        .on_change(move |value, _window, cx| {
                            let _ = volume_state.update(cx, |state, cx| {
                                state.volume = value;
                                cx.notify();
                            });
                            if previewing_sound(cx) == Some(volume_preview.as_str()) {
                                set_preview_volume(value, cx);
                            }
                        }),
                    ),
                ),
        );

    let emoji_state = state.downgrade();
    let emoji_picker = forum_emoji_picker(
        ForumEmojiPickerProps {
            id: "sound-editor-emoji".into(),
            value: emoji,
            label: t("settings:expressions.soundEmoji"),
            custom_emoji_filter: Rc::new(|_expression, _state| true),
            client_state,
            rest: rest.clone(),
            on_change: Rc::new(move |value, _window, cx| {
                let _ = emoji_state.update(cx, |state, cx| {
                    state.emoji = Some(value);
                    cx.notify();
                });
            }),
        },
        window,
        cx,
    );
    let emoji_error = errors
        .field("emojiId")
        .or_else(|| errors.field("emojiName"));
    let emoji_row = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(field_title(t("settings:expressions.soundEmoji")))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(emoji_picker)
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:expressions.soundEmojiHint")),
                ),
        )
        .children(emoji_error.map(|error| danger_text(error, cx)));

    let cancel_close = close.clone();
    let save_state = state.clone();
    let save_target = target.clone();
    let save_rest = rest.clone();
    let save_close = close.clone();
    let content = paper(
        PaperProps {
            elevation: paper::embossed(5, 1),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded(px(MODAL_RADIUS))
    .px(theme_spacing(5.0))
    .py(theme_spacing(4.0))
    .gap(theme_spacing(3.0))
    .w(width)
    .child(
        div()
            .typography(TypographyLevel::H5)
            .font_weight(FontWeight::BOLD)
            .child(if existing {
                t("settings:expressions.editSoundTitle")
            } else {
                t("settings:expressions.uploadSoundTitle")
            }),
    )
    .children(trim_element)
    .child(input_with_label(
        InputWithLabelProps {
            id: "sound-name".into(),
            label: t("settings:expressions.soundName").into(),
            description: None,
            required: false,
            api_error: errors.field("name").map(Into::into),
            disabled: false,
            end_decorator: None,
        },
        &name,
        window,
        cx,
    ))
    .child(volume_row)
    .child(emoji_row)
    .when(!existing, |content| {
        content.child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("settings:expressions.soundFormats")),
        )
    })
    .children(if too_large {
        Some(danger_text(t("settings:expressions.soundTooLarge"), cx))
    } else {
        errors.general.clone().map(|error| danger_text(error, cx))
    })
    .child(
        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(theme_spacing(2.0))
            .child(
                Button::new(
                    "sound-editor-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        variant: Variant::Plain,
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| cancel_close(window, cx)),
            )
            .child(
                Button::new(
                    "sound-editor-save",
                    if pending {
                        t("settings:expressions.saving")
                    } else if existing {
                        t("settings:expressions.save")
                    } else {
                        t("settings:expressions.upload")
                    },
                    ButtonProps {
                        color: Color::Primary.into(),
                        disabled: pending || !ready,
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    save(
                        &save_state,
                        &save_target,
                        &save_rest,
                        &save_close,
                        window,
                        cx,
                    )
                }),
            ),
    );
    Modal::new("sound-editor", close, content).into_any_element()
}
