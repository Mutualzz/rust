use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use mutualzz_ui::{ActiveTheme, DividerColor, DividerProps, StyledTypography};
use mutualzz_ui_core::{TypographyColor, TypographyLevel, theme_spacing};

const SECTION_DIVIDER_OPACITY: f32 = 0.25;

pub struct SpaceProfileFieldProps {
    pub label: AnyElement,
    pub description: Option<String>,
    pub count: Option<(usize, usize)>,
    pub header_action: Option<AnyElement>,
}

pub fn space_profile_field(
    props: SpaceProfileFieldProps,
    children: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .flex_1()
                                .gap(theme_spacing(1.0))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyMd)
                                        .font_weight(FontWeight::BOLD)
                                        .child(props.label),
                                )
                                .children(props.count.filter(|(value, _max)| *value > 0).map(
                                    |(value, max)| {
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(muted)
                                            .child(format!("{value}/{max}"))
                                    },
                                )),
                        )
                        .children(props.header_action),
                )
                .children(props.description.map(|description| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(description)
                })),
        )
        .children(children)
        .into_any_element()
}

pub fn section_divider(cx: &App) -> AnyElement {
    mutualzz_ui::divider(
        DividerProps {
            line_color: DividerColor::Typography(TypographyColor::Muted),
            ..DividerProps::default()
        },
        cx,
    )
    .opacity(SECTION_DIVIDER_OPACITY)
    .into_any_element()
}

pub fn with_dividers(sections: Vec<AnyElement>, cx: &App) -> Vec<AnyElement> {
    let mut children = Vec::with_capacity(sections.len() * 2);
    for (index, section) in sections.into_iter().enumerate() {
        if index > 0 {
            children.push(section_divider(cx));
        }
        children.push(section);
    }
    children
}
