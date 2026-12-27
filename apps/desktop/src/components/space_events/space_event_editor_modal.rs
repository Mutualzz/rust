use std::rc::Rc;

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::datetime_local::iso_string;
use mutualzz_client::space_events::{
    REPEAT_KINDS, RepeatKind, SPACE_EVENT_DESCRIPTION_MAX_LENGTH, SPACE_EVENT_ENTITY_EXTERNAL,
    SPACE_EVENT_ENTITY_VOICE, SPACE_EVENT_LOCATION_MAX_LENGTH, SPACE_EVENT_NAME_MAX_LENGTH,
    SPACE_EVENT_STATUS_ACTIVE, SPACE_EVENT_STATUS_SCHEDULED, SpaceEvent, SpaceEventBody,
    build_recurrence, can_place_external_event, event_voice_channels, repeat_kind_of, repeat_label,
};
use mutualzz_client::{ClientState, RestClient, format_rest_error};
use mutualzz_i18n::t;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DateTimeInputState, Input, InputProps, InputState,
    InputStateEvent, PaperProps, Select, SelectOption, SelectProps, StyledTypography, Textarea,
    TextareaProps,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant, theme_spacing,
};

use super::space_event_card::{SpaceEventCardProps, event_channel_name, space_event_card};
use crate::components::button;
use crate::components::channel::channel_icon::channel_icon;
use crate::components::channel::channel_name::{channel_name_option_content, channel_name_plain};
use crate::components::paper::{self, paper};
use crate::components::radio_card::{RadioCardProps, radio_card};
use crate::components::space::space_banner::url_resource;
use crate::components::space_settings::onboarding::onboarding_answer_modal::modal_field;
use crate::components::space_settings::profile::space_image_field::{
    ImageDraft, SpaceImageFieldProps, read_image_file, space_image_field,
};
use crate::components::toast;
use crate::stores::space_event_queries;

const MODAL_WIDTH: f32 = 520.0;
const MODAL_VIEWPORT_FRACTION: f32 = 0.9;
const MODAL_HEIGHT_FRACTION: f32 = 0.85;
const MODAL_RADIUS: f32 = 12.0;
const COVER_HEIGHT: f32 = 160.0;
const DESCRIPTION_ROWS: usize = 4;
const STEP_COUNT: u8 = 3;
const NO_CHANNEL: &str = "__none__";
const HOUR_SECONDS: i64 = 60 * 60;

pub enum SpaceEventEditorEvent {
    Close,
}

pub struct SpaceEventEditorModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    event: Option<SpaceEvent>,
    step: u8,
    entity_type: u8,
    channel_id: Option<String>,
    location: Entity<InputState>,
    name: Entity<InputState>,
    description: Entity<InputState>,
    starts_at: Entity<DateTimeInputState>,
    ends_at: Entity<DateTimeInputState>,
    initial_start: Option<NaiveDateTime>,
    initial_repeat: RepeatKind,
    repeat: RepeatKind,
    cover: ImageDraft,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SpaceEventEditorEvent> for SpaceEventEditorModal {}

fn minute_now() -> NaiveDateTime {
    let now = Local::now().naive_local();
    now.with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now)
}

fn next_full_hour() -> NaiveDateTime {
    let now = Utc::now().timestamp();
    let next = (now / HOUR_SECONDS + 1) * HOUR_SECONDS;
    DateTime::from_timestamp(next, 0)
        .map(|time| time.with_timezone(&Local).naive_local())
        .unwrap_or_else(minute_now)
}

fn local_naive(iso: &str) -> Option<NaiveDateTime> {
    mutualzz_client::space_events::parse_time(iso)
        .map(|time| time.with_timezone(&Local).naive_local())
}

fn as_local(value: NaiveDateTime) -> Option<DateTime<Local>> {
    Local.from_local_datetime(&value).earliest()
}

fn text_input(
    max_length: usize,
    placeholder: Option<String>,
    rows: Option<usize>,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let input = cx.new(|cx| {
        let state = InputState::new(cx).with_max_length(max_length);
        let state = match rows {
            Some(rows) => state.with_multiline(rows, None),
            None => state,
        };
        match placeholder {
            Some(placeholder) => state.with_placeholder(placeholder),
            None => state,
        }
    });
    let value = value.to_owned();
    input.update(cx, |input, cx| input.set_content(value, window, cx));
    input
}

impl SpaceEventEditorModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        event: Option<SpaceEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let is_editing = event.is_some();
        let is_live = event
            .as_ref()
            .is_some_and(|event| event.status == SPACE_EVENT_STATUS_ACTIVE);
        let (first_voice_channel, has_voice_channels) = {
            let state = client_state.read(cx);
            let channels = event_voice_channels(state, &space_id);
            (
                channels.first().map(|channel| channel.id.clone()),
                !channels.is_empty(),
            )
        };
        let entity_type = event.as_ref().map_or(
            if has_voice_channels {
                SPACE_EVENT_ENTITY_VOICE
            } else {
                SPACE_EVENT_ENTITY_EXTERNAL
            },
            |event| event.entity_type,
        );
        let channel_id = event
            .as_ref()
            .map_or(first_voice_channel, |event| event.channel_id.clone());
        let location = text_input(
            SPACE_EVENT_LOCATION_MAX_LENGTH,
            Some(t("space:events.editor.locationPlaceholder")),
            None,
            event
                .as_ref()
                .and_then(|event| event.location.as_deref())
                .unwrap_or_default(),
            window,
            cx,
        );
        let name = text_input(
            SPACE_EVENT_NAME_MAX_LENGTH,
            Some(t("space:events.editor.namePlaceholder")),
            None,
            event.as_ref().map_or("", |event| event.name.as_str()),
            window,
            cx,
        );
        let description = text_input(
            SPACE_EVENT_DESCRIPTION_MAX_LENGTH,
            Some(t("space:events.editor.descriptionPlaceholder")),
            Some(DESCRIPTION_ROWS),
            event
                .as_ref()
                .and_then(|event| event.description.as_deref())
                .unwrap_or_default(),
            window,
            cx,
        );
        let initial_start = event.as_ref().map_or(Some(next_full_hour()), |event| {
            local_naive(&event.starts_at)
        });
        let initial_end = event
            .as_ref()
            .and_then(|event| event.ends_at.as_deref())
            .and_then(local_naive);
        let starts_at = cx.new(|cx| {
            let mut input = DateTimeInputState::new("space-event-start", cx)
                .with_min((!is_live).then(minute_now));
            input.set_value(initial_start, cx);
            input
        });
        let ends_at = cx.new(|cx| {
            let mut input = DateTimeInputState::new("space-event-end", cx)
                .with_min(initial_start.or_else(|| Some(minute_now())));
            input.set_value(initial_end, cx);
            input
        });
        let initial_repeat =
            repeat_kind_of(event.as_ref().and_then(|event| event.recurrence.as_ref()));
        let mut subscriptions: Vec<Subscription> = [&location, &name, &description]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_modal, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        subscriptions.push(cx.observe(&starts_at, |modal, starts_at, cx| {
            let start = starts_at.read(cx).value();
            modal.ends_at.update(cx, |ends_at, cx| {
                ends_at.set_min(start.or_else(|| Some(minute_now())), cx)
            });
            cx.notify();
        }));
        subscriptions.push(cx.observe(&ends_at, |_modal, _ends_at, cx| cx.notify()));
        Self {
            rest,
            client_state,
            space_id,
            event,
            step: if is_editing { 1 } else { 0 },
            entity_type,
            channel_id,
            location,
            name,
            description,
            starts_at,
            ends_at,
            initial_start,
            initial_repeat,
            repeat: initial_repeat,
            cover: ImageDraft::default(),
            pending: false,
            _subscriptions: subscriptions,
        }
    }

    fn is_live(&self) -> bool {
        self.event
            .as_ref()
            .is_some_and(|event| event.status == SPACE_EVENT_STATUS_ACTIVE)
    }

    fn is_voice(&self) -> bool {
        self.entity_type == SPACE_EVENT_ENTITY_VOICE
    }

    fn start_value(&self, cx: &App) -> Option<NaiveDateTime> {
        self.starts_at.read(cx).value()
    }

    fn end_value(&self, cx: &App) -> Option<NaiveDateTime> {
        self.ends_at.read(cx).value()
    }

    fn start_changed(&self, cx: &App) -> bool {
        self.start_value(cx) != self.initial_start
    }

    fn location_issue(&self, cx: &App) -> bool {
        if self.is_voice() {
            let state = self.client_state.read(cx);
            let channels = event_voice_channels(state, &self.space_id);
            self.channel_id
                .as_deref()
                .is_none_or(|channel_id| !channels.iter().any(|channel| channel.id == channel_id))
        } else {
            self.location.read(cx).text().trim().is_empty()
        }
    }

    fn details_issue(&self, cx: &App) -> Option<String> {
        if self.name.read(cx).text().trim().is_empty() {
            return Some(t("space:events.editor.nameRequired"));
        }
        let Some(start) = self.start_value(cx) else {
            return Some(t("space:events.editor.startRequired"));
        };
        if !self.is_live()
            && (self.start_changed(cx) || self.event.is_none())
            && as_local(start).is_none_or(|start| start <= Local::now())
        {
            return Some(t("space:events.editor.startInPast"));
        }
        let end = self.end_value(cx);
        if !self.is_voice() && end.is_none() {
            return Some(t("space:events.editor.endRequired"));
        }
        if !self.ends_at.read(cx).is_empty() && end.is_none() {
            return Some(t("space:events.editor.endRequired"));
        }
        if end.is_some_and(|end| end <= start) {
            return Some(t("space:events.editor.endBeforeStart"));
        }
        None
    }

    fn current_cover_url(&self) -> Option<String> {
        self.event
            .as_ref()
            .and_then(|event| event.image.as_deref())
            .and_then(|hash| self.rest.space_event_cover_url(&self.space_id, hash))
    }

    fn preview_event(&self, cx: &App) -> SpaceEvent {
        let start = self.start_value(cx).and_then(as_local);
        let end = self.end_value(cx).and_then(as_local);
        let name = self.name.read(cx).text().trim().to_owned();
        let description = self.description.read(cx).text().trim().to_owned();
        let is_voice = self.is_voice();
        SpaceEvent {
            id: self
                .event
                .as_ref()
                .map_or_else(|| "preview".to_owned(), |event| event.id.clone()),
            space_id: self.space_id.clone(),
            creator_id: self
                .event
                .as_ref()
                .and_then(|event| event.creator_id.clone())
                .or_else(|| {
                    self.client_state
                        .read(cx)
                        .current_user
                        .as_ref()
                        .map(|user| user.id.clone())
                }),
            name: if name.is_empty() {
                t("space:events.editor.namePlaceholder")
            } else {
                name
            },
            description: (!description.is_empty()).then_some(description),
            starts_at: iso_string(start.unwrap_or_else(Local::now).with_timezone(&Utc)),
            ends_at: end.map(|end| iso_string(end.with_timezone(&Utc))),
            entity_type: self.entity_type,
            channel_id: if is_voice {
                self.channel_id.clone()
            } else {
                None
            },
            location: (!is_voice).then(|| self.location.read(cx).text().trim().to_owned()),
            image: None,
            status: self
                .event
                .as_ref()
                .map_or(SPACE_EVENT_STATUS_SCHEDULED, |event| event.status),
            recurrence: start.and_then(|start| build_recurrence(self.repeat, &start)),
            interested_count: self
                .event
                .as_ref()
                .map_or(0, |event| event.interested_count),
            created_at: self
                .event
                .as_ref()
                .map_or_else(|| iso_string(Utc::now()), |event| event.created_at.clone()),
            interested: false,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let Some(start) = self.start_value(cx).and_then(as_local) else {
            return;
        };
        let is_editing = self.event.is_some();
        let is_voice = self.is_voice();
        let sends_schedule =
            !is_editing || self.start_changed(cx) || self.repeat != self.initial_repeat;
        let description = self.description.read(cx).text().trim().to_owned();
        let mut body = SpaceEventBody {
            name: self.name.read(cx).text().trim().to_owned(),
            description: (!description.is_empty()).then_some(description),
            ends_at: self
                .end_value(cx)
                .and_then(as_local)
                .map(|end| iso_string(end.with_timezone(&Utc))),
            location: (!is_voice).then(|| self.location.read(cx).text().trim().to_owned()),
            ..SpaceEventBody::default()
        };
        if !self.is_live() {
            body.entity_type = Some(self.entity_type);
            body.channel_id = Some(if is_voice {
                self.channel_id.clone()
            } else {
                None
            });
            if sends_schedule {
                body.starts_at = Some(iso_string(start.with_timezone(&Utc)));
                body.recurrence = Some(build_recurrence(self.repeat, &start));
            }
        }
        if self.cover.remove {
            body.image = Some(());
        }
        let cover = match self.cover.path.as_deref().map(read_image_file) {
            Some(Ok(file)) => Some(file),
            Some(Err(error)) => {
                toast::show_error(
                    format_rest_error(&error, &t("space:events.editor.saveFailed")),
                    cx,
                );
                return;
            }
            None => None,
        };
        self.pending = true;
        cx.notify();
        let event_id = self.event.as_ref().map(|event| event.id.clone());
        let save = space_event_queries::save_event(
            &self.rest,
            &self.space_id,
            event_id.as_deref(),
            body,
            cover,
            cx,
        );
        cx.spawn(async move |modal, cx| {
            let result = save.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(_event) => {
                        toast::show_success(
                            if is_editing {
                                t("space:events.editor.saved")
                            } else {
                                t("space:events.editor.created")
                            },
                            cx,
                        );
                        cx.emit(SpaceEventEditorEvent::Close);
                    }
                    Err(error) => {
                        toast::show_error(
                            format_rest_error(&error, &t("space:events.editor.saveFailed")),
                            cx,
                        );
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn location_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let is_live = self.is_live();
        let is_voice = self.is_voice();
        let (channels, can_external) = {
            let state = self.client_state.read(cx);
            (
                event_voice_channels(state, &self.space_id)
                    .into_iter()
                    .map(|channel| (channel.id.clone(), channel.name.clone().unwrap_or_default()))
                    .collect::<Vec<_>>(),
                can_place_external_event(state, &self.space_id),
            )
        };
        let voice_modal = cx.weak_entity();
        let external_modal = cx.weak_entity();
        let cards = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(radio_card(
                "space-event-type-voice",
                RadioCardProps {
                    selected: is_voice,
                    disabled: is_live || channels.is_empty(),
                    icon: channel_icon(ChannelType::Voice),
                    title: t("space:events.editor.voiceChannel"),
                    description: Some(t("space:events.editor.voiceDescription")),
                },
                move |_window, cx| {
                    let _ = voice_modal.update(cx, |modal, cx| {
                        modal.entity_type = SPACE_EVENT_ENTITY_VOICE;
                        cx.notify();
                    });
                },
                cx,
            ))
            .child(radio_card(
                "space-event-type-external",
                RadioCardProps {
                    selected: !is_voice,
                    disabled: is_live || !can_external,
                    icon: Some(Icon::new(IconName::MapPin).weight(Weight::Fill)),
                    title: t("space:events.editor.somewhereElse"),
                    description: Some(t("space:events.editor.somewhereElseDescription")),
                },
                move |_window, cx| {
                    let _ = external_modal.update(cx, |modal, cx| {
                        modal.entity_type = SPACE_EVENT_ENTITY_EXTERNAL;
                        cx.notify();
                    });
                },
                cx,
            ))
            .into_any_element();
        let field = if is_voice {
            let label = t("space:events.editor.channel");
            let mut options = vec![SelectOption {
                value: NO_CHANNEL.into(),
                label: t("space:events.editor.pickChannel").into(),
                variant: None,
                content: None,
            }];
            options.extend(channels.into_iter().map(|(channel_id, name)| SelectOption {
                content: Some(channel_name_option_content(
                    format!("space-event-channel-option-{channel_id}"),
                    name.clone(),
                    false,
                )),
                value: channel_id.into(),
                label: channel_name_plain(&name).into(),
                variant: None,
            }));
            let modal = cx.weak_entity();
            modal_field(
                label.clone(),
                None,
                Select::new(
                    "space-event-channel",
                    SelectProps {
                        color: Color::Neutral.into(),
                        disabled: is_live,
                        ..SelectProps::default()
                    },
                    options,
                    Some(SharedString::from(
                        self.channel_id
                            .clone()
                            .unwrap_or_else(|| NO_CHANNEL.to_owned()),
                    )),
                )
                .aria_label(label)
                .on_change(move |selected, _window, cx| {
                    let channel_id =
                        (selected.as_ref() != NO_CHANNEL).then(|| selected.to_string());
                    let _ = modal.update(cx, |modal, cx| {
                        modal.channel_id = channel_id;
                        cx.notify();
                    });
                })
                .into_any_element(),
                cx,
            )
        } else {
            modal_field(
                t("space:events.editor.location"),
                None,
                Input::new(
                    "space-event-location",
                    &self.location,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                cx,
            )
        };
        vec![cards, field]
    }

    fn details_step(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let is_live = self.is_live();
        let muted = cx.theme().typography.colors.muted;
        let start = self.start_value(cx).and_then(as_local);
        let repeat_label_text = t("space:events.editor.repeat");
        let repeat_options: Vec<SelectOption> = REPEAT_KINDS
            .into_iter()
            .map(|kind| SelectOption {
                value: kind.value().into(),
                label: repeat_label(
                    start
                        .and_then(|start| build_recurrence(kind, &start))
                        .as_ref(),
                )
                .into(),
                variant: None,
                content: None,
            })
            .collect();
        let repeat_modal = cx.weak_entity();
        let repeat_select = Select::new(
            "space-event-repeat",
            SelectProps {
                color: Color::Neutral.into(),
                disabled: is_live || start.is_none(),
                ..SelectProps::default()
            },
            repeat_options,
            Some(self.repeat.value().into()),
        )
        .aria_label(repeat_label_text.clone())
        .on_change(move |selected, _window, cx| {
            let Some(kind) = RepeatKind::from_value(selected.as_ref()) else {
                return;
            };
            let _ = repeat_modal.update(cx, |modal, cx| {
                modal.repeat = kind;
                cx.notify();
            });
        })
        .into_any_element();
        let cover_modal = cx.weak_entity();
        let cover = space_image_field(
            SpaceImageFieldProps {
                id_prefix: "space-event-cover".into(),
                current_url: self.current_cover_url(),
                draft: self.cover.clone(),
                disabled: false,
                width: None,
                height: COVER_HEIGHT,
                fallback_color: None,
                on_change: Rc::new(move |draft, cx| {
                    let _ = cover_modal.update(cx, |modal, cx| {
                        modal.cover = draft;
                        cx.notify();
                    });
                }),
            },
            cx,
        );
        let end_hint = self.is_voice().then(|| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("space:events.editor.endOptional"))
        });
        let mut fields = vec![
            modal_field(
                t("space:events.editor.name"),
                None,
                Input::new(
                    "space-event-name",
                    &self.name,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                cx,
            ),
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(modal_field(
                            t("space:events.editor.start"),
                            None,
                            Input::date_time(
                                "space-event-start-field",
                                &self.starts_at,
                                InputProps {
                                    full_width: true,
                                    disabled: is_live,
                                    ..InputProps::default()
                                },
                            )
                            .into_any_element(),
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(modal_field(
                            t("space:events.editor.end"),
                            None,
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(1.0))
                                .child(Input::date_time(
                                    "space-event-end-field",
                                    &self.ends_at,
                                    InputProps {
                                        full_width: true,
                                        ..InputProps::default()
                                    },
                                ))
                                .children(end_hint)
                                .into_any_element(),
                            cx,
                        )),
                )
                .into_any_element(),
            modal_field(repeat_label_text, None, repeat_select, cx),
            modal_field(
                t("space:events.editor.description"),
                None,
                Textarea::new(
                    "space-event-description",
                    &self.description,
                    TextareaProps::default(),
                )
                .into_any_element(),
                cx,
            ),
            modal_field(
                t("space:events.editor.cover"),
                Some(t("space:events.editor.coverHint")),
                cover,
                cx,
            ),
        ];
        if let Some(issue) = self.details_issue(cx) {
            fields.push(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(issue)
                    .into_any_element(),
            );
        }
        fields
    }

    fn review_step(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let event = self.preview_event(cx);
        let channel_name = event
            .channel_id
            .as_deref()
            .and_then(|channel_id| {
                self.client_state
                    .read(cx)
                    .channels
                    .get(channel_id)
                    .and_then(|channel| channel.name.clone())
            })
            .map(|name| event_channel_name("space-event-preview-channel", &name, window, cx));
        let cover = self
            .cover
            .preview(self.current_cover_url().as_deref().map(url_resource));
        vec![space_event_card(
            SpaceEventCardProps {
                id: "space-event-preview".into(),
                event,
                channel_name,
                cover,
                full_description: true,
                show_interested: self.event.is_some(),
                actions: Vec::new(),
                on_open: None,
            },
            cx,
        )]
    }
}

impl Render for SpaceEventEditorModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_colors = cx.theme().typography.colors;
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) * MODAL_VIEWPORT_FRACTION).min(MODAL_WIDTH);
        let max_height = f32::from(viewport.height) * MODAL_HEIGHT_FRACTION;
        let is_editing = self.event.is_some();
        let (title, body) = match self.step {
            0 => (
                t("space:events.editor.whereTitle"),
                t("space:events.editor.whereBody"),
            ),
            1 => (
                t("space:events.editor.infoTitle"),
                t("space:events.editor.infoBody"),
            ),
            _ => (
                t("space:events.editor.reviewTitle"),
                t("space:events.editor.reviewBody"),
            ),
        };
        let location_issue = self.location_issue(cx);
        let details_issue = self.details_issue(cx).is_some();
        let can_go_next = if self.step == 0 {
            !location_issue
        } else {
            !details_issue
        };
        let fields = match self.step {
            0 => self.location_step(cx),
            1 => self.details_step(cx),
            _ => self.review_step(window, cx),
        };
        let step_label = format!(
            "{} · {}",
            if is_editing {
                t("space:events.edit")
            } else {
                t("space:events.create")
            },
            mutualzz_i18n::t_args(
                "space:events.editor.stepCount",
                &[("step", &(self.step + 1)), ("total", &STEP_COUNT)],
            )
        );
        let back = (self.step > 0).then(|| {
            Button::new(
                "space-event-editor-back",
                t("common:back"),
                ButtonProps {
                    color: Color::Neutral.into(),
                    variant: Variant::Plain,
                    disabled: self.pending,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(|modal, _click, _window, cx| {
                modal.step = modal.step.saturating_sub(1);
                cx.notify();
            }))
        });
        let primary = if self.step + 1 < STEP_COUNT {
            Button::new(
                "space-event-editor-next",
                t("space:events.editor.next"),
                ButtonProps {
                    color: Color::Primary.into(),
                    disabled: !can_go_next,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(|modal, _click, _window, cx| {
                modal.step += 1;
                cx.notify();
            }))
        } else {
            Button::new(
                "space-event-editor-save",
                if is_editing {
                    t("space:events.editor.save")
                } else {
                    t("space:events.create")
                },
                ButtonProps {
                    color: Color::Primary.into(),
                    loading: self.pending,
                    disabled: details_issue || location_issue,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(|modal, _click, _window, cx| modal.submit(cx)))
        };
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(4.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .max_h(px(max_height))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_colors.muted)
                        .child(step_label),
                )
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.secondary)
                        .child(body),
                ),
        )
        .child(
            div()
                .id("space-event-editor-body")
                .flex()
                .flex_col()
                .gap(theme_spacing(3.0))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(fields),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .children(back)
                .child(div().flex_1())
                .child(
                    Button::new(
                        "space-event-editor-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            disabled: self.pending,
                            ..button::default_props()
                        },
                    )
                    .on_click(cx.listener(|_modal, _click, _window, cx| {
                        cx.emit(SpaceEventEditorEvent::Close)
                    })),
                )
                .child(primary),
        )
    }
}
