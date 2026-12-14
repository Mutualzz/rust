use mutualzz_i18n::t;
use std::rc::Rc;

use chrono::{DateTime, Local, TimeZone, Timelike};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Task, Window, div, prelude::*, px,
};
use mutualzz_client::reminders::{
    MESSAGE_SCHEDULE_PRESETS, is_valid_custom_reminder, resolve_message_schedule_preset,
    schedule_preset_label,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DateTimeInputState, DividerProps, Input, InputProps, Modal,
    ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant, theme_spacing,
};

use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 400.0;
const MODAL_VIEWPORT_MARGIN: f32 = 32.0;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const ROW_GAP: f32 = 3.0;
const ROW_PADDING_BLOCK: f32 = 2.5;
const ROW_PADDING_INLINE: f32 = 3.0;
const ROW_RADIUS: f32 = 8.0;
const DISABLED_OPACITY: f32 = 0.5;
const DIVIDER_OPACITY: f32 = 0.5;
const DEFAULT_HOURS_AHEAD: i64 = 1;

pub type PickTimeConfirm = Rc<dyn Fn(DateTime<Local>, &mut App) -> Task<bool>>;

pub struct PickTimeModalProps {
    pub id: SharedString,
    pub title: SharedString,
    pub confirm_label: SharedString,
    pub initial: Option<DateTime<Local>>,
    pub show_presets: bool,
    pub on_confirm: PickTimeConfirm,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct PickTimeState {
    input: Entity<DateTimeInputState>,
    saving: bool,
}

impl PickTimeState {
    fn confirm(
        &mut self,
        time: DateTime<Local>,
        on_confirm: PickTimeConfirm,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        self.saving = true;
        cx.notify();
        let request = on_confirm(time, cx);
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

pub fn pick_time_modal(props: PickTimeModalProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let initial = props
        .initial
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
        PickTimeState {
            input,
            saving: false,
        }
    });
    let snapshot = state.read(cx);
    let input = snapshot.input.clone();
    let saving = snapshot.saving;
    let now = Local::now();
    let selected = input
        .read(cx)
        .value()
        .and_then(|value| Local.from_local_datetime(&value).earliest());
    let is_valid = selected.is_some_and(|time| is_valid_custom_reminder(time, now));
    let muted = cx.theme().typography.colors.muted;
    let surface = cx.theme().colors.surface.solid();
    let viewport_width = f32::from(window.viewport_size().width);

    let presets = props.show_presets.then(|| {
        let rows: Vec<AnyElement> = MESSAGE_SCHEDULE_PRESETS
            .iter()
            .enumerate()
            .map(|(index, preset)| {
                let time = resolve_message_schedule_preset(*preset, now);
                let preset = *preset;
                let state = state.clone();
                let on_confirm = props.on_confirm.clone();
                let on_done = props.on_done.clone();
                div()
                    .id(("pick-time-preset", index))
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        std::time::Duration::from_millis(120),
                        gpui::css_ease,
                    )
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(ROW_GAP))
                    .w_full()
                    .py(theme_spacing(ROW_PADDING_BLOCK))
                    .px(theme_spacing(ROW_PADDING_INLINE))
                    .rounded(px(ROW_RADIUS))
                    .when(saving, |row| row.opacity(DISABLED_OPACITY))
                    .when(!saving, |row| {
                        row.cursor_pointer()
                            .hover(move |style| style.bg(surface))
                            .on_click(move |_event, _window, cx| {
                                let time = resolve_message_schedule_preset(preset, Local::now());
                                let on_confirm = on_confirm.clone();
                                let on_done = on_done.clone();
                                state.update(cx, |state, cx| {
                                    state.confirm(time, on_confirm, on_done, cx)
                                });
                            })
                    })
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .child(schedule_preset_label(preset, time)),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(mutualzz_client::date_format::format_date(
                                "ddd, MMM D",
                                &time,
                            )),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .children(rows),
            )
            .child(mutualzz_ui::divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY))
    });

    let cancel = props.on_close.clone();
    let confirm_state = state.clone();
    let confirm_handler = props.on_confirm.clone();
    let confirm_done = props.on_done.clone();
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
        .p(theme_spacing(4.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(MODAL_WIDTH.min(viewport_width - MODAL_VIEWPORT_MARGIN)))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(props.title.clone()),
        )
        .children(presets)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .text_color(muted)
                        .child(t("chat:scheduledMessages.pickDateTime")),
                )
                .child(Input::date_time(
                    SharedString::from(format!("{}-field", props.id)),
                    &input,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                ))
                .when(!is_valid && selected.is_some(), |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t("chat:reminders.customInvalid")),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(theme_spacing(1.0))
                .child(
                    Button::new(
                        SharedString::from(format!("{}-cancel", props.id)),
                        t("common:cancel"),
                        ButtonProps {
                            variant: Variant::Plain,
                            color: Color::Neutral.into(),
                            disabled: saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("{}-confirm", props.id)),
                        props.confirm_label.clone(),
                        ButtonProps {
                            variant: Variant::Solid,
                            color: Color::Primary.into(),
                            disabled: !is_valid || saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let Some(time) = selected else {
                            return;
                        };
                        let on_confirm = confirm_handler.clone();
                        let on_done = confirm_done.clone();
                        confirm_state
                            .update(cx, |state, cx| state.confirm(time, on_confirm, on_done, cx));
                    }),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
