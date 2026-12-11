use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, FontWeight, Hsla, LetterSpacing, SharedString, Window, canvas,
    div, fill, point, prelude::*, px, size,
};
use mutualzz_ui::{
    ActiveTheme, Select, SelectOption, SelectProps, Slider, SliderProps, StyledTypography, Switch,
    SwitchProps, scoped_theme, with_scoped_theme,
};
use mutualzz_ui_core::{
    Color, ColorValue, Orientation, Size, SizeValue, Theme, TypographyLevel, Variant,
    base_dark_theme, base_light_theme, theme_spacing,
};

pub const PLAYGROUND_VARIANTS: [Variant; 4] = [
    Variant::Solid,
    Variant::Soft,
    Variant::Outlined,
    Variant::Plain,
];

pub const PLAYGROUND_COLORS: [Color; 6] = [
    Color::Primary,
    Color::Neutral,
    Color::Success,
    Color::Danger,
    Color::Warning,
    Color::Info,
];

pub const PLAYGROUND_SIZES: [Size; 3] = [Size::Sm, Size::Md, Size::Lg];

pub const ORIENTATIONS: [Orientation; 2] = [Orientation::Horizontal, Orientation::Vertical];

const DESCRIPTION_MAX_WIDTH: f32 = 640.0;
const FRAME_RADIUS: f32 = 12.0;
const FRAME_BORDER_ALPHA: f32 = 0.1;
const PREVIEW_BASIS: f32 = 360.0;
const PREVIEW_MIN_HEIGHT: f32 = 160.0;
const PREVIEW_PADDING_Y: f32 = 10.0;
const PREVIEW_PADDING_X: f32 = 8.0;
const PREVIEW_GAP: f32 = 4.0;
const DOT_ALPHA: f32 = 0.07;
const DOT_SPACING: f32 = 16.0;
const DOT_RADIUS: f32 = 1.0;
const KNOBS_BASIS: f32 = 240.0;
const KNOBS_MIN_WIDTH: f32 = 200.0;
const KNOBS_PADDING: f32 = 5.0;
const KNOBS_GAP: f32 = 3.5;
const KNOBS_BACKGROUND_ALPHA: f32 = 0.025;
const KNOB_LABEL_SIZE: f32 = 11.0;
const KNOB_LABEL_LETTER_SPACING: f32 = 0.04;

pub trait KnobValue: Copy + PartialEq + 'static {
    fn knob_name(self) -> &'static str;
}

impl KnobValue for Variant {
    fn knob_name(self) -> &'static str {
        match self {
            Variant::Solid => "solid",
            Variant::Soft => "soft",
            Variant::Outlined => "outlined",
            Variant::Plain => "plain",
        }
    }
}

impl KnobValue for Color {
    fn knob_name(self) -> &'static str {
        match self {
            Color::Primary => "primary",
            Color::Neutral => "neutral",
            Color::Success => "success",
            Color::Danger => "danger",
            Color::Warning => "warning",
            Color::Info => "info",
        }
    }
}

impl KnobValue for Size {
    fn knob_name(self) -> &'static str {
        match self {
            Size::Sm => "sm",
            Size::Md => "md",
            Size::Lg => "lg",
        }
    }
}

impl KnobValue for Orientation {
    fn knob_name(self) -> &'static str {
        match self {
            Orientation::Horizontal => "horizontal",
            Orientation::Vertical => "vertical",
        }
    }
}

pub fn capitalize(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

pub fn subtle_text_color(theme: &Theme, alpha: f32) -> Hsla {
    Hsla {
        a: alpha,
        ..theme.typography.colors.primary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewThemeMode {
    App,
    Light,
    Dark,
}

impl KnobValue for PreviewThemeMode {
    fn knob_name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

pub const PREVIEW_THEME_MODES: [PreviewThemeMode; 3] = [
    PreviewThemeMode::App,
    PreviewThemeMode::Light,
    PreviewThemeMode::Dark,
];

fn preview_theme(mode: PreviewThemeMode) -> Option<Theme> {
    match mode {
        PreviewThemeMode::App => None,
        PreviewThemeMode::Light => Some(base_light_theme()),
        PreviewThemeMode::Dark => Some(base_dark_theme()),
    }
}

pub fn docs_page(
    title: &'static str,
    description: &'static str,
    children: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(6.0))
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::H3)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(cx.theme().typography.colors.muted)
                        .max_w(px(DESCRIPTION_MAX_WIDTH))
                        .child(description),
                ),
        )
        .children(children)
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoAlign {
    Center,
    Start,
}

pub struct Demo {
    title: &'static str,
    description: Option<&'static str>,
    align: DemoAlign,
    knobs: Vec<AnyElement>,
}

impl Demo {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            description: None,
            align: DemoAlign::Center,
            knobs: Vec::new(),
        }
    }

    pub fn description(mut self, description: &'static str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn align(mut self, align: DemoAlign) -> Self {
        self.align = align;
        self
    }

    pub fn knobs(mut self, knobs: Vec<AnyElement>) -> Self {
        self.knobs = knobs;
        self
    }

    pub fn render(
        self,
        preview_mode: PreviewThemeMode,
        children: impl FnOnce(&mut Window, &mut App) -> Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let frame_border = subtle_text_color(cx.theme(), FRAME_BORDER_ALPHA);
        let knobs_background = subtle_text_color(cx.theme(), KNOBS_BACKGROUND_ALPHA);
        let muted = cx.theme().typography.colors.muted;
        let align = self.align;
        let scoped = preview_theme(preview_mode);
        let isolated = scoped.is_some();
        let preview = with_scoped_theme(scoped.clone(), cx, |cx| {
            let theme = cx.theme();
            let dot_color = subtle_text_color(theme, DOT_ALPHA);
            let isolated_colors = isolated.then(|| {
                (
                    theme.colors.background.solid(),
                    theme.typography.colors.primary,
                )
            });
            let children = children(window, cx);
            div()
                .relative()
                .flex()
                .flex_row()
                .flex_wrap()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(px(PREVIEW_BASIS))
                .min_w_0()
                .min_h(px(PREVIEW_MIN_HEIGHT))
                .py(theme_spacing(PREVIEW_PADDING_Y))
                .px(theme_spacing(PREVIEW_PADDING_X))
                .gap(theme_spacing(PREVIEW_GAP))
                .items_center()
                .content_center()
                .map(|preview| match align {
                    DemoAlign::Center => preview.justify_center(),
                    DemoAlign::Start => preview.justify_start(),
                })
                .when_some(isolated_colors, |preview, (background, text)| {
                    preview.bg(background).text_color(text)
                })
                .child(dot_grid(dot_color))
                .children(children)
        });
        let preview = match scoped {
            Some(theme) => scoped_theme(theme, false, preview).into_any_element(),
            None => preview.into_any_element(),
        };
        let has_knobs = !self.knobs.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .child(
                        div()
                            .typography(TypographyLevel::TitleMd)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .when_some(self.description, |heading, description| {
                        heading.child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(description),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .border_1()
                    .border_color(frame_border)
                    .rounded(px(FRAME_RADIUS))
                    .overflow_hidden()
                    .child(preview)
                    .when(has_knobs, |frame| {
                        frame.child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_shrink(1.0)
                                .flex_basis(px(KNOBS_BASIS))
                                .min_w(px(KNOBS_MIN_WIDTH))
                                .p(theme_spacing(KNOBS_PADDING))
                                .gap(theme_spacing(KNOBS_GAP))
                                .ml(px(-1.0))
                                .mt(px(-1.0))
                                .border_l_1()
                                .border_t_1()
                                .border_color(frame_border)
                                .bg(knobs_background)
                                .children(self.knobs),
                        )
                    }),
            )
            .into_any_element()
    }
}

fn dot_grid(color: Hsla) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _state, window, _cx| {
            let columns = (f32::from(bounds.size.width) / DOT_SPACING).ceil() as usize;
            let rows = (f32::from(bounds.size.height) / DOT_SPACING).ceil() as usize;
            for row in 0..rows {
                for column in 0..columns {
                    let center = point(
                        bounds.left() + px(DOT_SPACING * (column as f32 + 0.5)),
                        bounds.top() + px(DOT_SPACING * (row as f32 + 0.5)),
                    );
                    let dot = Bounds::new(
                        point(center.x - px(DOT_RADIUS), center.y - px(DOT_RADIUS)),
                        size(px(DOT_RADIUS * 2.0), px(DOT_RADIUS * 2.0)),
                    );
                    window.paint_quad(fill(dot, color).corner_radii(px(DOT_RADIUS)));
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn knob_label(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(KNOB_LABEL_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .letter_spacing(LetterSpacing::Em(KNOB_LABEL_LETTER_SPACING))
        .text_color(cx.theme().typography.colors.muted)
        .child(text.into())
}

pub fn knob_select<Value: KnobValue>(
    id: impl Into<SharedString>,
    label: &'static str,
    value: Value,
    options: &[Value],
    on_change: impl Fn(Value, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let choices: Vec<Value> = options.to_vec();
    let select_options = choices
        .iter()
        .map(|option| SelectOption {
            value: SharedString::new_static(option.knob_name()),
            label: SharedString::new_static(option.knob_name()),
            variant: None,
            content: None,
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(knob_label(label, cx))
        .child(
            Select::new(
                id.into(),
                SelectProps {
                    color: ColorValue::Theme(Color::Neutral),
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    ..SelectProps::default()
                },
                select_options,
                Some(SharedString::new_static(value.knob_name())),
            )
            .on_change(move |selected, window, cx| {
                if let Some(choice) = choices
                    .iter()
                    .find(|choice| choice.knob_name() == selected.as_ref())
                {
                    on_change(*choice, window, cx);
                }
            }),
        )
        .into_any_element()
}

pub fn knob_switch(
    id: impl Into<SharedString>,
    label: &'static str,
    checked: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(knob_label(label, cx))
        .child(
            Switch::new(
                id.into(),
                SwitchProps {
                    size: SizeValue::Size(Size::Sm),
                    checked,
                    ..SwitchProps::default()
                },
            )
            .on_change(on_change),
        )
        .into_any_element()
}

pub fn knob_slider(
    id: impl Into<SharedString>,
    label: &'static str,
    value: f32,
    min: f32,
    max: f32,
    on_change: impl Fn(f32, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(knob_label(format!("{label}: {value}"), cx))
        .child(
            Slider::new(
                id.into(),
                SliderProps {
                    size: SizeValue::Size(Size::Sm),
                    min,
                    max,
                    ..SliderProps::default()
                },
                value,
            )
            .on_change(on_change),
        )
        .into_any_element()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StyleValues {
    pub variant: Option<Variant>,
    pub color: Option<Color>,
    pub size: Option<Size>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleChange {
    Variant(Variant),
    Color(Color),
    Size(Size),
}

pub type StyleChangeHandler = Rc<dyn Fn(StyleChange, &mut Window, &mut App)>;

pub fn style_knobs(
    id_prefix: &'static str,
    values: StyleValues,
    on_change: StyleChangeHandler,
    cx: &App,
) -> Vec<AnyElement> {
    let mut knobs = Vec::new();
    if let Some(variant) = values.variant {
        let handler = on_change.clone();
        knobs.push(knob_select(
            format!("{id_prefix}-variant"),
            "variant",
            variant,
            &PLAYGROUND_VARIANTS,
            move |variant, window, cx| handler(StyleChange::Variant(variant), window, cx),
            cx,
        ));
    }
    if let Some(color) = values.color {
        let handler = on_change.clone();
        knobs.push(knob_select(
            format!("{id_prefix}-color"),
            "color",
            color,
            &PLAYGROUND_COLORS,
            move |color, window, cx| handler(StyleChange::Color(color), window, cx),
            cx,
        ));
    }
    if let Some(size) = values.size {
        let handler = on_change;
        knobs.push(knob_select(
            format!("{id_prefix}-size"),
            "size",
            size,
            &PLAYGROUND_SIZES,
            move |size, window, cx| handler(StyleChange::Size(size), window, cx),
            cx,
        ));
    }
    knobs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalize_uppercases_only_the_first_letter() {
        assert_eq!(capitalize("outlined"), "Outlined");
        assert_eq!(capitalize(""), "");
    }
}
