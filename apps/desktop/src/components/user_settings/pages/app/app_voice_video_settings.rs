use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Window, div, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::{VoiceInputMode, format_key_code};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, PaperProps, PaperVariant, Radio, RadioProps,
    StyledTypography, radio_group,
};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::user_settings::settings_field::{
    SliderFieldProps, settings_section, settings_select_field, settings_select_field_owned,
    settings_slider_field, settings_toggle_row,
};
use crate::stores::account_settings_store::{LocalAccountSettings, MAX_VOICE_VOLUME};
use mutualzz_voice::DeviceOption;
use mutualzz_voice::mic_test::{MicTestLevel, smooth_level};
use mutualzz_voice::noise::NoiseQuality;

const SLIDER_COMMIT_DEBOUNCE: Duration = Duration::from_millis(300);
const MAX_SENSITIVITY: f32 = 100.0;
const QUALITY_WARNING_RADIUS: f32 = 10.0;
const QUALITY_WARNING_ICON_SIZE: f32 = 20.0;
const QUALITY_STANDARD: &str = "standard";
const QUALITY_HIGH: &str = "high";

pub enum VoiceVideoAction {
    SetMicrophoneVolume(f32),
    SetSpeakerVolume(f32),
    SetSoundboardVolume(f32),
    SetInputMode(VoiceInputMode),
    SetSensitivityAuto(bool),
    SetSensitivity(f32),
    SetInputDevice(String),
    SetOutputDevice(String),
    StartMicTest,
    StopMicTest,
    SetNoiseSuppression(bool),
    SetNoiseSuppressionQuality(NoiseQuality),
    StartCameraTest,
    StopCameraTest,
    SetCameraDevice(String),
    RecordPushToTalkKey,
}

pub type VoiceVideoHandler = Rc<dyn Fn(VoiceVideoAction, &mut App)>;

pub struct PageGuard {
    _on_drop: tokio::sync::oneshot::Sender<()>,
}

impl PageGuard {
    pub fn new(on_drop: tokio::sync::oneshot::Sender<()>) -> Self {
        Self { _on_drop: on_drop }
    }
}

#[derive(Clone)]
pub struct MicTestView {
    pub level: MicTestLevel,
    pub guard: Option<std::sync::Arc<PageGuard>>,
}

#[derive(Clone)]
pub struct CameraTestView {
    pub feed: Option<mutualzz_voice::video::VideoFeed>,
    pub guard: Option<std::sync::Arc<PageGuard>>,
}

#[derive(Clone)]
pub struct VoiceVideoValues {
    pub mic_test: Option<MicTestView>,
    pub camera_test: Option<CameraTestView>,
    pub noise_suppression_pending: bool,
    pub deep_filter_fallback_reason: Option<String>,
    pub cameras: Vec<DeviceOption>,
    pub current_camera_device_id: Option<String>,
    pub inputs: Vec<DeviceOption>,
    pub outputs: Vec<DeviceOption>,
    pub current_input_device_id: Option<String>,
    pub current_output_device_id: Option<String>,
    pub settings: LocalAccountSettings,
    pub has_active_voice_target: bool,
    pub can_use_vad: bool,
    pub effective_input_mode: VoiceInputMode,
    pub recording_push_to_talk_key: bool,
    pub soundboard_volume: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VoiceVideoSection {
    Voice,
    Camera,
}

pub struct VoiceVideoProps {
    pub section: VoiceVideoSection,
    pub values: VoiceVideoValues,
    pub on_action: VoiceVideoHandler,
}

fn device_select(
    id: &'static str,
    title: String,
    options: &[DeviceOption],
    current: Option<&str>,
    unknown_label: &str,
    on_change: impl Fn(String, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    let value = current
        .filter(|current| options.iter().any(|option| option.id == *current))
        .unwrap_or_default()
        .to_owned();
    let options = options
        .iter()
        .map(|option| {
            let label = if option.label.is_empty() {
                unknown_label.to_owned()
            } else {
                option.label.clone()
            };
            (option.id.clone(), label.into())
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(settings_select_field_owned(
            id,
            &title,
            None,
            value,
            options,
            move |value, _window, cx| on_change(value.to_string(), cx),
            cx,
        ))
}

fn format_percent(value: f32) -> String {
    format!("{}%", value.round() as i64)
}

fn format_plain(value: f32) -> String {
    format!("{}", value.round() as i64)
}

fn volume_slider(
    id: &'static str,
    title: String,
    value: u32,
    max: u32,
    on_change: impl Fn(f32, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(settings_slider_field(
            id,
            SliderFieldProps {
                title: title.into(),
                description: None,
                value: value as f32,
                min: 0.0,
                max: max as f32,
                step: 1.0,
                format_value: format_percent,
                commit_debounce: SLIDER_COMMIT_DEBOUNCE,
                on_change: Rc::new(on_change),
            },
            window,
            cx,
        ))
}

pub fn app_voice_video_settings(
    props: VoiceVideoProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let VoiceVideoProps {
        section,
        values,
        on_action,
    } = props;
    match section {
        VoiceVideoSection::Voice => voice_section(values, on_action, window, cx),
        VoiceVideoSection::Camera => {
            let camera = CameraSectionData {
                test: values.camera_test,
                cameras: values.cameras,
                current: values.current_camera_device_id,
            };
            let row = camera_section(camera, on_action, window, cx).into_any_element();
            settings_section("", vec![row], cx).into_any_element()
        }
    }
}

fn voice_section(
    values: VoiceVideoValues,
    on_action: VoiceVideoHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let settings = values.settings;
    let muted = cx.theme().typography.colors.muted;
    let shown_mode = if values.has_active_voice_target {
        values.effective_input_mode
    } else {
        settings.voice_input_mode
    };
    let vad_locked = values.has_active_voice_target && !values.can_use_vad;

    let input_device_action = on_action.clone();
    let output_device_action = on_action.clone();
    let device_row = div()
        .flex()
        .flex_row()
        .gap(theme_spacing(7.5))
        .child(device_select(
            "voice-input-device",
            t("settings:voice.microphone"),
            &values.inputs,
            values.current_input_device_id.as_deref(),
            &t("settings:voice.unknownMicrophone"),
            move |device_id, cx| {
                input_device_action(VoiceVideoAction::SetInputDevice(device_id), cx)
            },
            cx,
        ))
        .child(device_select(
            "voice-output-device",
            t("settings:voice.speaker"),
            &values.outputs,
            values.current_output_device_id.as_deref(),
            &t("settings:voice.unknownSpeaker"),
            move |device_id, cx| {
                output_device_action(VoiceVideoAction::SetOutputDevice(device_id), cx)
            },
            cx,
        ));

    let microphone_action = on_action.clone();
    let speaker_action = on_action.clone();
    let soundboard_action = on_action.clone();
    let volume_row = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(7.5))
                .child(volume_slider(
                    "voice-microphone-volume",
                    t("settings:voice.microphoneVolume"),
                    settings.microphone_volume,
                    MAX_VOICE_VOLUME,
                    move |value, cx| {
                        microphone_action(VoiceVideoAction::SetMicrophoneVolume(value), cx)
                    },
                    window,
                    cx,
                ))
                .child(volume_slider(
                    "voice-speaker-volume",
                    t("settings:voice.speakerVolume"),
                    settings.speaker_volume,
                    MAX_VOICE_VOLUME,
                    move |value, cx| speaker_action(VoiceVideoAction::SetSpeakerVolume(value), cx),
                    window,
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(7.5))
                .child(volume_slider(
                    "voice-soundboard-volume",
                    t("settings:voice.soundboardVolume"),
                    values.soundboard_volume,
                    mutualzz_client::soundboard::MAX_SOUNDBOARD_VOLUME,
                    move |value, cx| {
                        soundboard_action(VoiceVideoAction::SetSoundboardVolume(value), cx)
                    },
                    window,
                    cx,
                ))
                .child(div().flex().flex_col().flex_1().min_w_0()),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("settings:voice.perUserVolumeDescription")),
        );

    let neutral_radio = |checked: bool, disabled: bool| RadioProps {
        color: ColorValue::Theme(Color::Neutral),
        checked,
        disabled,
        ..RadioProps::default()
    };
    let voice_activity_action = on_action.clone();
    let push_to_talk_action = on_action.clone();
    let input_mode_row = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:voice.inputMode")),
        )
        .child(radio_group(
            false,
            false,
            vec![
                Radio::new(
                    "voice-input-mode-voice-activity",
                    neutral_radio(shown_mode == VoiceInputMode::VoiceActivity, vad_locked),
                )
                .label(t("settings:voice.voiceActivity"))
                .on_select(move |_window, cx| {
                    voice_activity_action(
                        VoiceVideoAction::SetInputMode(VoiceInputMode::VoiceActivity),
                        cx,
                    )
                })
                .into_any_element(),
                Radio::new(
                    "voice-input-mode-push-to-talk",
                    neutral_radio(shown_mode == VoiceInputMode::PushToTalk, false),
                )
                .label(t("settings:voice.pushToTalk"))
                .on_select(move |_window, cx| {
                    push_to_talk_action(
                        VoiceVideoAction::SetInputMode(VoiceInputMode::PushToTalk),
                        cx,
                    )
                })
                .into_any_element(),
            ],
        ))
        .when(vad_locked, |row| {
            row.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:voice.vadPermissionRequired")),
            )
        });

    let key_label = format_key_code(&settings.push_to_talk_key);
    let record_action = on_action.clone();
    let shortcut_row = (shown_mode == VoiceInputMode::PushToTalk).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:voice.shortcut")),
            )
            .child(
                div().flex().child(
                    Button::new(
                        "voice-push-to-talk-key",
                        if values.recording_push_to_talk_key {
                            t("settings:voice.pressAKey")
                        } else {
                            t_args("settings:voice.editKeybind", &[("key", &key_label)])
                        },
                        ButtonProps {
                            variant: Variant::Soft,
                            color: ButtonColor::from(Color::Neutral),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        record_action(VoiceVideoAction::RecordPushToTalkKey, cx)
                    }),
                ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t_args("settings:voice.currentKey", &[("key", &key_label)])),
            )
            .into_any_element()
    });

    let auto_action = on_action.clone();
    let sensitivity_action = on_action.clone();
    let sensitivity_row = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(settings_toggle_row(
            "voice-auto-sensitivity",
            &t("settings:voice.autoSensitivity"),
            Some(&t("settings:voice.autoSensitivityDescription")),
            settings.voice_input_sensitivity_auto,
            move |checked, _window, cx| {
                auto_action(VoiceVideoAction::SetSensitivityAuto(checked), cx)
            },
            cx,
        ))
        .when(!settings.voice_input_sensitivity_auto, |row| {
            row.child(settings_slider_field(
                "voice-input-sensitivity",
                SliderFieldProps {
                    title: t("settings:voice.inputSensitivity").into(),
                    description: None,
                    value: settings.voice_input_sensitivity,
                    min: 0.0,
                    max: MAX_SENSITIVITY,
                    step: 1.0,
                    format_value: format_plain,
                    commit_debounce: SLIDER_COMMIT_DEBOUNCE,
                    on_change: Rc::new(move |value, cx| {
                        sensitivity_action(VoiceVideoAction::SetSensitivity(value), cx)
                    }),
                },
                window,
                cx,
            ))
        });

    let mut rows = vec![
        device_row.into_any_element(),
        volume_row.into_any_element(),
        noise_row(
            settings.noise_suppression,
            values.noise_suppression_pending,
            on_action.clone(),
            cx,
        )
        .into_any_element(),
    ];
    if settings.noise_suppression {
        rows.push(
            noise_quality_row(
                settings.noise_suppression_quality,
                values.deep_filter_fallback_reason.is_some(),
                on_action.clone(),
                cx,
            )
            .into_any_element(),
        );
    }
    rows.push(
        mic_test_row(values.mic_test.clone(), on_action.clone(), window, cx).into_any_element(),
    );
    rows.push(input_mode_row.into_any_element());
    rows.extend(shortcut_row);
    rows.push(sensitivity_row.into_any_element());

    settings_section("", rows, cx).into_any_element()
}

const MIC_TEST_BUTTON_MIN_WIDTH: f32 = 88.0;
const METER_HEIGHT: f32 = 10.0;
const METER_TRACK_ALPHA: f32 = 0.2;
const METER_SOLID_FRACTION: f32 = 0.65;
const METER_VISIBLE_FLOOR: f32 = 0.001;

#[derive(Default)]
struct MicTestMeterState {
    smoothed: f32,
    guard: Option<std::sync::Arc<PageGuard>>,
}

fn mic_test_row(
    mic_test: Option<MicTestView>,
    on_action: VoiceVideoHandler,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let theme = cx.theme().clone();
    let muted = theme.typography.colors.muted;
    let testing = mic_test.is_some();
    let level = match mic_test {
        Some(view) => {
            let meter = window.use_keyed_state("voice-mic-test-meter", cx, |_window, _cx| {
                MicTestMeterState::default()
            });
            let target = view.level.get();
            let smoothed = meter.update(cx, |meter, _cx| {
                if let Some(guard) = view.guard {
                    meter.guard = Some(guard);
                }
                meter.smoothed = smooth_level(meter.smoothed, target);
                meter.smoothed
            });
            window.request_animation_frame();
            smoothed
        }
        None => 0.0,
    };
    let success = theme.colors.success;
    let warning = theme.colors.warning;
    let fill = (level > METER_VISIBLE_FLOOR).then(|| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .h_full()
            .w(relative(level))
            .rounded_full()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .h_full()
                    .w(relative(1.0 / level))
                    .child(div().h_full().w(relative(METER_SOLID_FRACTION)).bg(success))
                    .child(div().h_full().flex_1().bg(linear_gradient(
                        90.0,
                        linear_color_stop(success, 0.0),
                        linear_color_stop(warning, 1.0),
                    ))),
            )
    });
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .w_full()
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:voice.micTest")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .w_full()
                .child(
                    div()
                        .flex_none()
                        .min_w(px(MIC_TEST_BUTTON_MIN_WIDTH))
                        .child(
                            Button::new(
                                "voice-mic-test",
                                if testing {
                                    t("settings:voice.micTestStop")
                                } else {
                                    t("settings:voice.micTestStart")
                                },
                                ButtonProps {
                                    variant: Variant::Soft,
                                    color: ButtonColor::from(Color::Neutral),
                                    ..button::default_props()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                on_action(
                                    if testing {
                                        VoiceVideoAction::StopMicTest
                                    } else {
                                        VoiceVideoAction::StartMicTest
                                    },
                                    cx,
                                )
                            }),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h(px(METER_HEIGHT))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(muted.opacity(METER_TRACK_ALPHA))
                        .children(fill),
                ),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(if testing {
                    t("settings:voice.micTestListeningHint")
                } else {
                    t("settings:voice.micTestHint")
                }),
        )
}

const CAMERA_PREVIEW_MAX_WIDTH: f32 = 560.0;
const CAMERA_PREVIEW_HEIGHT: f32 = 315.0;
const CAMERA_STOP_INSET: f32 = 10.0;

struct CameraSectionData {
    test: Option<CameraTestView>,
    cameras: Vec<DeviceOption>,
    current: Option<String>,
}

#[derive(Default)]
struct CameraTestGuardSlot(Option<std::sync::Arc<PageGuard>>);

fn camera_section(
    camera: CameraSectionData,
    on_action: VoiceVideoHandler,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let preview = crate::components::paper::paper(
        mutualzz_ui::PaperProps {
            elevation: 5,
            ..crate::components::paper::default_props()
        },
        cx,
    )
    .relative()
    .flex()
    .items_center()
    .justify_center()
    .w_full()
    .max_w(px(CAMERA_PREVIEW_MAX_WIDTH))
    .h(px(CAMERA_PREVIEW_HEIGHT))
    .overflow_hidden()
    .bg(gpui::black());
    let content: gpui::AnyElement = match camera.test {
        Some(test) => {
            let slot = window.use_keyed_state("voice-camera-test-guard", cx, |_window, _cx| {
                CameraTestGuardSlot::default()
            });
            if let Some(guard) = test.guard {
                slot.update(cx, |slot, _cx| slot.0 = Some(guard));
            }
            let stop_action = on_action.clone();
            div()
                .size_full()
                .child(crate::components::voice::video_view::video_view(
                    crate::components::voice::video_view::VideoViewProps {
                        id: "voice-camera-test-video".into(),
                        feed: test.feed,
                        object_fit: gpui::ObjectFit::Cover,
                        mirrored: false,
                        tagged_orientation: None,
                        mobile_client: false,
                        radius: px(0.0),
                    },
                    window,
                    cx,
                ))
                .child(
                    div()
                        .absolute()
                        .top(px(CAMERA_STOP_INSET))
                        .right(px(CAMERA_STOP_INSET))
                        .child(
                            mutualzz_ui::Tooltip::new(
                                "voice-camera-stop-tooltip",
                                crate::components::tooltip::props(t("settings:voice.stopTesting")),
                            )
                            .child(
                                mutualzz_ui::IconButton::new(
                                    "voice-camera-stop",
                                    gpui_phosphor::Icon::new(gpui_phosphor::IconName::X),
                                    mutualzz_ui::IconButtonProps {
                                        color: ButtonColor::from(Color::Danger),
                                        variant: Variant::Plain,
                                        size: mutualzz_ui_core::SizeValue::Size(
                                            mutualzz_ui_core::Size::Sm,
                                        ),
                                        ..mutualzz_ui::IconButtonProps::default()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        stop_action(VoiceVideoAction::StopCameraTest, cx)
                                    },
                                ),
                            ),
                        ),
                )
                .into_any_element()
        }
        None => {
            let start_action = on_action.clone();
            let select_action = on_action;
            let has_cameras = !camera.cameras.is_empty();
            let value = camera
                .current
                .filter(|current| camera.cameras.iter().any(|option| option.id == *current));
            let unknown = t("settings:voice.unknownCamera");
            let options = camera
                .cameras
                .iter()
                .map(|option| mutualzz_ui::SelectOption {
                    value: option.id.clone().into(),
                    label: if option.label.is_empty() {
                        unknown.clone().into()
                    } else {
                        option.label.clone().into()
                    },
                    variant: None,
                    content: None,
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .child(
                    Button::new(
                        "voice-camera-test",
                        t("settings:voice.testCamera"),
                        ButtonProps {
                            color: ButtonColor::from(Color::Neutral),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        start_action(VoiceVideoAction::StartCameraTest, cx)
                    }),
                )
                .child(
                    mutualzz_ui::Select::new(
                        "voice-camera-select",
                        mutualzz_ui::SelectProps {
                            disabled: !has_cameras,
                            ..mutualzz_ui::SelectProps::default()
                        },
                        options,
                        value.map(Into::into),
                    )
                    .placeholder(if has_cameras {
                        t("settings:voice.selectCamera")
                    } else {
                        t("settings:voice.noCameras")
                    })
                    .on_change(move |value, _window, cx| {
                        select_action(VoiceVideoAction::SetCameraDevice(value.to_string()), cx)
                    }),
                )
                .into_any_element()
        }
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(preview.child(content))
}

fn noise_quality_row(
    quality: NoiseQuality,
    fell_back: bool,
    on_action: VoiceVideoHandler,
    cx: &App,
) -> gpui::Div {
    let value = match quality {
        NoiseQuality::Standard => QUALITY_STANDARD,
        NoiseQuality::High => QUALITY_HIGH,
    };
    let standard_label = t("settings:voice.noiseSuppressionQualityStandard");
    let high_label = t("settings:voice.noiseSuppressionQualityHigh");
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(settings_select_field(
            "voice-noise-suppression-quality",
            &t("settings:voice.noiseSuppressionQuality"),
            Some(&t("settings:voice.noiseSuppressionQualityDescription")),
            value,
            &[
                (QUALITY_STANDARD, standard_label.as_str()),
                (QUALITY_HIGH, high_label.as_str()),
            ],
            move |value, _window, cx| {
                let quality = if value.as_ref() == QUALITY_HIGH {
                    NoiseQuality::High
                } else {
                    NoiseQuality::Standard
                };
                on_action(VoiceVideoAction::SetNoiseSuppressionQuality(quality), cx)
            },
            cx,
        ))
        .when(quality == NoiseQuality::High && fell_back, |row| {
            row.child(
                paper(
                    PaperProps {
                        variant: PaperVariant::Soft,
                        color: ColorValue::Theme(Color::Warning),
                        ..paper::default_props()
                    },
                    cx,
                )
                .rounded(px(QUALITY_WARNING_RADIUS))
                .px(theme_spacing(2.5))
                .py(theme_spacing(2.0))
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(
                    Icon::new(IconName::WarningCircle)
                        .weight(Weight::Fill)
                        .size(px(QUALITY_WARNING_ICON_SIZE)),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(t("settings:voice.noiseSuppressionQualityFallback")),
                ),
            )
        })
}

fn noise_row(enabled: bool, pending: bool, on_action: VoiceVideoHandler, cx: &App) -> gpui::Div {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            crate::components::user_settings::settings_field::settings_toggle_row_with(
                "voice-noise-suppression",
                crate::components::user_settings::settings_field::ToggleRowProps {
                    title: t("settings:voice.noiseSuppression").into(),
                    description: Some(t("settings:voice.noiseSuppressionDescription").into()),
                    checked: enabled,
                    disabled: pending,
                    before_switch: None,
                    description_danger: None,
                },
                move |checked, _window, cx| {
                    on_action(VoiceVideoAction::SetNoiseSuppression(checked), cx)
                },
                cx,
            ),
        )
        .when(pending, |row| {
            row.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:voice.noiseSuppressionApplying")),
            )
        })
}
