use mutualzz_i18n::t;
use std::rc::Rc;

use chrono::{DateTime, Local, TimeZone, Timelike};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Task, Window, div, prelude::*, px,
};
use mutualzz_client::reminders::is_valid_custom_reminder;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DateTimeInputState, Input, InputProps, Modal,
    ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant, theme_spacing,
};

use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 360.0;
const MODAL_VIEWPORT_MARGIN: f32 = 32.0;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const INPUT_PADDING_Y: f32 = 8.0;
const INPUT_PADDING_X: f32 = 10.0;
const INPUT_RADIUS: f32 = 6.0;
const DEFAULT_HOURS_AHEAD: i64 = 1;

pub type SaveReminder = Rc<dyn Fn(DateTime<Local>, &mut App) -> Task<bool>>;

pub struct CustomReminderProps {
    pub id: SharedString,
    pub existing: Option<DateTime<Local>>,
    pub on_save: SaveReminder,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct CustomReminderState {
    input: Entity<DateTimeInputState>,
    saving: bool,
}

impl CustomReminderState {
    fn save(
        &mut self,
        time: DateTime<Local>,
        on_save: SaveReminder,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        self.saving = true;
        cx.notify();
        let request = on_save(time, cx);
        cx.spawn(async move |state, cx| {
            let succeeded = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                cx.notify();
                if succeeded {
                    on_done(cx);
                }
            });
        })
        .detach();
    }
}

fn minute_now() -> chrono::NaiveDateTime {
    let now = Local::now().naive_local();
    now.with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now)
}

pub fn custom_reminder_modal(
    props: CustomReminderProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let initial = props
        .existing
        .unwrap_or_else(|| Local::now() + chrono::Duration::hours(DEFAULT_HOURS_AHEAD));
    let input_id = SharedString::from(format!("{}-input", props.id));
    let state = window.use_keyed_state(props.id.clone(), cx, move |_window, cx| {
        let input = cx.new(|cx| {
            let mut input = DateTimeInputState::new(input_id, cx).with_min(Some(minute_now()));
            input.set_value(
                Some(
                    initial
                        .naive_local()
                        .with_second(0)
                        .unwrap_or(initial.naive_local()),
                ),
                cx,
            );
            input
        });
        cx.observe(&input, |_state, _input, cx| cx.notify())
            .detach();
        CustomReminderState {
            input,
            saving: false,
        }
    });
    let snapshot = state.read(cx);
    let input = snapshot.input.clone();
    let saving = snapshot.saving;
    let selected = input
        .read(cx)
        .value()
        .and_then(|value| Local.from_local_datetime(&value).earliest());
    let is_valid = selected.is_some_and(|time| is_valid_custom_reminder(time, Local::now()));
    let muted = cx.theme().typography.colors.muted;
    let surface = cx.theme().colors.surface.solid();
    let viewport_width = f32::from(window.viewport_size().width);
    let cancel = props.on_close.clone();
    let on_save = props.on_save.clone();
    let on_done = props.on_done.clone();
    Modal::new(
        props.id.clone(),
        props.on_close.clone(),
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(MODAL_WIDTH.min(viewport_width - MODAL_VIEWPORT_MARGIN)))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(t("chat:reminders.customTitle")),
        )
        .child(
            div()
                .py(px(INPUT_PADDING_Y))
                .px(px(INPUT_PADDING_X))
                .rounded(px(INPUT_RADIUS))
                .border_1()
                .border_color(surface)
                .child(Input::date_time(
                    SharedString::from(format!("{}-field", props.id)),
                    &input,
                    InputProps {
                        variant: Variant::Plain,
                        full_width: true,
                        ..InputProps::default()
                    },
                )),
        )
        .when(!is_valid && selected.is_some(), |card| {
            card.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("chat:reminders.customInvalid")),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        SharedString::from(format!("{}-cancel", props.id)),
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("{}-save", props.id)),
                        t("chat:reminders.set"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            expand: true,
                            disabled: !is_valid || saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let Some(time) = selected else {
                            return;
                        };
                        let on_save = on_save.clone();
                        let on_done = on_done.clone();
                        state.update(cx, |state, cx| state.save(time, on_save, on_done, cx));
                    }),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
