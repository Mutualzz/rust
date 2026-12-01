use chrono::{Local, TimeZone, Timelike};
use gpui::{Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::{ParsedTimestamp, TimestampStyle, is_line_inside_code_block};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DateTimeInputState, IconButton, Input, InputProps,
    InputState, Popover, PopoverAlign, PopoverPlacement, PopoverProps, StyledTypography, Tooltip,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use crate::components::markdown::timestamp::timestamp_pill;
use crate::components::{icon_button, paper, tooltip};

const CONTENT_WIDTH: f32 = 320.0;
const CONTENT_PADDING: f32 = 12.0;
const TRIGGER_RADIUS: f32 = 8.0;
const POPOVER_ELEVATION: i8 = 1;
const POPOVER_ELEVATION_EMBOSSED: i8 = 5;
const EMPTY_PREVIEW: &str = "—";

const FORMATS: [(TimestampStyle, &str); 4] = [
    (
        TimestampStyle::LongDateTime,
        "chat:composer.timestamp.dateTime",
    ),
    (TimestampStyle::ShortTime, "chat:composer.timestamp.time"),
    (TimestampStyle::LongDate, "chat:composer.timestamp.date"),
    (
        TimestampStyle::Relative,
        "chat:composer.timestamp.countdown",
    ),
];

pub struct TimestampPicker {
    id: SharedString,
    input: Entity<InputState>,
    date: Entity<DateTimeInputState>,
    style: TimestampStyle,
    is_open: bool,
    _date_subscription: Subscription,
}

impl TimestampPicker {
    pub fn new(
        id: impl Into<SharedString>,
        input: Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = id.into();
        let date_id = SharedString::from(format!("{id}-date"));
        let date = cx.new(|cx| DateTimeInputState::new(date_id, cx));
        let date_subscription = cx.observe(&date, |_picker, _date, cx| cx.notify());
        Self {
            id,
            input,
            date,
            style: TimestampStyle::LongDateTime,
            is_open: false,
            _date_subscription: date_subscription,
        }
    }

    fn set_open(&mut self, is_open: bool, cx: &mut Context<Self>) {
        if !is_open && self.date.read(cx).is_picker_open() {
            return;
        }
        if is_open && !self.is_open {
            let now = Local::now().naive_local();
            self.style = TimestampStyle::LongDateTime;
            self.date.update(cx, |date, cx| {
                date.set_value(Some(now.with_second(0).unwrap_or(now)), cx)
            });
        }
        self.is_open = is_open;
        cx.notify();
    }

    fn timestamp(&self, cx: &Context<Self>) -> Option<ParsedTimestamp> {
        let value = self.date.read(cx).value()?;
        let seconds = Local.from_local_datetime(&value).earliest()?.timestamp();
        Some(ParsedTimestamp {
            seconds,
            style: self.style,
        })
    }

    fn insert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(timestamp) = self.timestamp(cx) else {
            return;
        };
        self.is_open = false;
        let raw = timestamp.raw();
        self.input.update(cx, |input, cx| {
            let is_code = is_line_inside_code_block(input.text(), input.selected_range().start);
            let inserted = if is_code { raw } else { format!("{raw} ") };
            input.insert_text(&inserted, window, cx);
        });
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }
}

impl Render for TimestampPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = cx.weak_entity();
        let timestamp = self.timestamp(cx);
        let muted = cx.theme().typography.colors.muted;

        let content = self.is_open.then(|| {
            let formats = FORMATS.map(|(style, label_key)| {
                let selected = self.style == style;
                Button::new(
                    SharedString::from(format!("{}-format-{}", self.id, style.letter())),
                    t(label_key),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: if selected {
                            Variant::Solid
                        } else {
                            Variant::Soft
                        },
                        color: if selected {
                            Color::Primary.into()
                        } else {
                            Color::Neutral.into()
                        },
                        selected,
                        ..ButtonProps::default()
                    },
                )
                .on_click(cx.listener(move |picker, _event, _window, cx| {
                    picker.style = style;
                    cx.notify();
                }))
            });
            let preview = match timestamp {
                Some(timestamp) => timestamp_pill(
                    SharedString::from(format!("{}-preview", self.id)),
                    timestamp,
                    true,
                    window,
                    cx,
                ),
                None => div().child(EMPTY_PREVIEW).into_any_element(),
            };
            div()
                .flex()
                .flex_col()
                .w(px(CONTENT_WIDTH))
                .gap(theme_spacing(2.0))
                .child(Input::date_time(
                    SharedString::from(format!("{}-field", self.id)),
                    &self.date,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(theme_spacing(0.75))
                        .children(formats),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .text_color(muted)
                                .child(t("chat:composer.timestamp.showsAs")),
                        )
                        .child(
                            div()
                                .flex()
                                .typography(TypographyLevel::BodySm)
                                .child(preview),
                        ),
                )
                .child(
                    div().flex().flex_row().justify_end().child(
                        Button::new(
                            SharedString::from(format!("{}-insert", self.id)),
                            t("chat:composer.timestamp.insert"),
                            ButtonProps {
                                disabled: timestamp.is_none(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(
                            cx.listener(|picker, _event, window, cx| picker.insert(window, cx)),
                        ),
                    ),
                )
        });

        Popover::new(
            SharedString::from(format!("{}-popover", self.id)),
            PopoverProps {
                color: ColorValue::Theme(Color::Neutral),
                placement: Some(PopoverPlacement::Top),
                align: PopoverAlign::End,
                elevation: paper::embossed(POPOVER_ELEVATION_EMBOSSED, POPOVER_ELEVATION),
                padding: px(CONTENT_PADDING),
                ..PopoverProps::default()
            },
        )
        .trigger(
            Tooltip::new(
                SharedString::from(format!("{}-tooltip", self.id)),
                TooltipProps {
                    placement: TooltipPlacement::Top,
                    ..tooltip::props(t("chat:composer.timestampPicker"))
                },
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("{}-trigger", self.id)),
                    Icon::new(IconName::Clock).weight(Weight::Fill),
                    icon_button::default_props(cx),
                )
                .aria_label(t("chat:composer.openTimestampPicker")),
            ),
        )
        .keyboard_trigger(px(TRIGGER_RADIUS))
        .open(self.is_open)
        .on_open_change(move |is_open, _window, cx| {
            let _ = picker.update(cx, |picker, cx| picker.set_open(is_open, cx));
        })
        .children(content)
    }
}
