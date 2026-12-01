use gpui::{
    App, Context, Entity, EventEmitter, SharedString, Subscription, Window, div, prelude::*,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Input, InputProps, InputState, InputStateEvent, InputType, Select, SelectOption, SelectProps,
};
use mutualzz_ui_core::{
    Color, ColorValue, Responsive, Size, SizeValue, Variant, breakpoint_for_width, theme_spacing,
};

const MONTHS: [(&str, &str); 12] = [
    ("01", "auth:dob.months.01"),
    ("02", "auth:dob.months.02"),
    ("03", "auth:dob.months.03"),
    ("04", "auth:dob.months.04"),
    ("05", "auth:dob.months.05"),
    ("06", "auth:dob.months.06"),
    ("07", "auth:dob.months.07"),
    ("08", "auth:dob.months.08"),
    ("09", "auth:dob.months.09"),
    ("10", "auth:dob.months.10"),
    ("11", "auth:dob.months.11"),
    ("12", "auth:dob.months.12"),
];

const FIELD_SIZE: Responsive<SizeValue> = Responsive {
    xs: SizeValue::Size(Size::Md),
    sm: Some(SizeValue::Size(Size::Lg)),
    md: None,
    lg: None,
    xl: None,
};

const FIELD_GAP: f32 = 3.0;

pub struct DateOfBirthChanged;

pub struct DateOfBirthSelects {
    id: SharedString,
    day: Entity<InputState>,
    year: Entity<InputState>,
    month: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DateOfBirthChanged> for DateOfBirthSelects {}

impl DateOfBirthSelects {
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let number_input = |placeholder: String, cx: &mut Context<Self>| {
            cx.new(|cx| {
                InputState::new(cx)
                    .with_type(InputType::Number)
                    .with_placeholder(placeholder)
            })
        };
        let day = number_input(t("auth:dob.day"), cx);
        let year = number_input(t("auth:dob.year"), cx);
        let subscriptions = [&day, &year]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_selects, _input, _event: &InputStateEvent, cx| {
                    cx.emit(DateOfBirthChanged);
                    cx.notify();
                })
            })
            .collect();
        Self {
            id: id.into(),
            day,
            year,
            month: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn value(&self, cx: &App) -> String {
        format!(
            "{}-{}-{}",
            self.year.read(cx).text(),
            self.month.as_deref().unwrap_or_default(),
            self.day.read(cx).text()
        )
    }

    pub fn is_complete(&self, cx: &App) -> bool {
        self.value(cx)
            .split('-')
            .all(|date_part| !date_part.is_empty())
    }
}

impl Render for DateOfBirthSelects {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let field_size = FIELD_SIZE.resolve(breakpoint);
        let month_options: Vec<SelectOption> = MONTHS
            .iter()
            .map(|(value, label)| SelectOption {
                value: (*value).into(),
                label: t(label).into(),
                variant: None,
                content: None,
            })
            .collect();
        let selects = cx.weak_entity();
        div()
            .flex()
            .flex_row()
            .w_full()
            .gap(theme_spacing(FIELD_GAP))
            .child(
                Select::new(
                    SharedString::from(format!("{}-month", self.id)),
                    SelectProps {
                        color: ColorValue::Theme(Color::Neutral),
                        variant: Variant::Outlined,
                        size: field_size,
                        ..SelectProps::default()
                    },
                    month_options,
                    self.month.clone(),
                )
                .placeholder(t("auth:dob.selectMonth"))
                .on_change(move |value, _window, cx| {
                    let _ = selects.update(cx, |selects, cx| {
                        selects.month = Some(value);
                        cx.emit(DateOfBirthChanged);
                        cx.notify();
                    });
                }),
            )
            .child(Input::new(
                SharedString::from(format!("{}-day", self.id)),
                &self.day,
                InputProps {
                    full_width: true,
                    size: field_size,
                    ..InputProps::default()
                },
            ))
            .child(Input::new(
                SharedString::from(format!("{}-year", self.id)),
                &self.year,
                InputProps {
                    full_width: true,
                    size: field_size,
                    ..InputProps::default()
                },
            ))
    }
}
