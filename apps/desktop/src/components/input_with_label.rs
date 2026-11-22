use gpui::{AnyElement, App, ElementId, Entity, FontWeight, SharedString, Window, div, prelude::*};
use mutualzz_ui::{ActiveTheme, Input, InputProps, InputState, StyledTypography};
use mutualzz_ui_core::{
    Responsive, Size, SizeValue, TypographyColor, TypographyColorValue, TypographyLevel,
    breakpoint_for_width, theme_spacing,
};

const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.125,
    sm: Some(0.25),
    md: Some(0.5),
    lg: None,
    xl: None,
};
const LABEL_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: None,
    lg: None,
    xl: None,
};
const DESCRIPTION_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodyXs,
    sm: Some(TypographyLevel::BodySm),
    md: None,
    lg: None,
    xl: None,
};
const INPUT_SIZE: Responsive<Size> = Responsive {
    xs: Size::Md,
    sm: Some(Size::Lg),
    md: None,
    lg: None,
    xl: None,
};

pub struct InputWithLabelProps {
    pub id: ElementId,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub required: bool,
    pub api_error: Option<SharedString>,
    pub disabled: bool,
    pub end_decorator: Option<AnyElement>,
}

pub struct LabeledField {
    pub label: SharedString,
    pub description: Option<AnyElement>,
    pub required: bool,
    pub api_error: Option<SharedString>,
}

pub fn input_size(window: &Window) -> Size {
    INPUT_SIZE.resolve(breakpoint_for_width(f32::from(
        window.viewport_size().width,
    )))
}

pub fn labeled_field(
    field: LabeledField,
    control: AnyElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let danger = cx.theme().colors.danger;
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(theme_spacing(FIELD_GAP.resolve(breakpoint)))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .typography(LABEL_LEVEL.resolve(breakpoint))
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{} ", field.label))
                        .when(field.required, |label| {
                            label.child(div().text_color(danger).child("*"))
                        }),
                )
                .children(field.description.map(|description| {
                    div()
                        .typography(DESCRIPTION_LEVEL.resolve(breakpoint))
                        .child(description)
                })),
        )
        .child(control)
        .children(field.api_error.map(|error| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(danger)
                .child(error)
        }))
        .into_any_element()
}

pub fn input_with_label(
    props: InputWithLabelProps,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let control = Input::new(
        props.id,
        state,
        InputProps {
            text_color: TypographyColorValue::Theme(TypographyColor::Primary),
            size: SizeValue::Size(input_size(window)),
            disabled: props.disabled,
            ..InputProps::default()
        },
    )
    .when_some(props.end_decorator, |input, decorator| {
        input.end_decorator(decorator)
    })
    .into_any_element();
    labeled_field(
        LabeledField {
            label: props.label,
            description: props
                .description
                .map(|description| description.into_any_element()),
            required: props.required,
            api_error: props.api_error,
        },
        control,
        window,
        cx,
    )
}
