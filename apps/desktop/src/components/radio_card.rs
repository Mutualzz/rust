use gpui::{App, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use gpui_phosphor::Icon;
use mutualzz_ui::{ActiveTheme, Radio, RadioProps, StyledTypography};
use mutualzz_ui_core::{Color, ColorValue, TypographyLevel, Variant, theme_spacing, with_alpha};

const RADIO_CARD_RADIUS: f32 = 10.0;
const RADIO_CARD_ICON_SIZE: f32 = 20.0;
const RADIO_CARD_BORDER_ALPHA: u8 = 24;
const RADIO_CARD_SELECTED_ALPHA: u8 = 14;
const RADIO_CARD_SELECTED_HOVER_ALPHA: u8 = 20;
const RADIO_CARD_HOVER_ALPHA: u8 = 10;
const RADIO_CARD_TRANSITION: std::time::Duration = std::time::Duration::from_millis(120);

pub struct RadioCardProps {
    pub selected: bool,
    pub disabled: bool,
    pub icon: Option<Icon>,
    pub title: String,
    pub description: Option<String>,
}

pub fn radio_card(
    id: impl Into<SharedString>,
    props: RadioCardProps,
    on_select: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<gpui::Div> {
    let id: SharedString = id.into();
    let theme = cx.theme().clone();
    let RadioCardProps {
        selected,
        disabled,
        icon,
        title,
        description,
    } = props;
    let border_color = if selected {
        theme.colors.primary
    } else {
        with_alpha(theme.colors.neutral, RADIO_CARD_BORDER_ALPHA)
    };
    let background = selected.then(|| with_alpha(theme.colors.primary, RADIO_CARD_SELECTED_ALPHA));
    let hover_background = if selected {
        with_alpha(theme.colors.primary, RADIO_CARD_SELECTED_HOVER_ALPHA)
    } else {
        with_alpha(theme.colors.neutral, RADIO_CARD_HOVER_ALPHA)
    };
    div()
        .id(id.clone())
        .role(gpui::accesskit::Role::RadioButton)
        .aria_label(SharedString::from(title.clone()))
        .aria_toggled(if selected {
            gpui::accesskit::Toggled::True
        } else {
            gpui::accesskit::Toggled::False
        })
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.5))
        .w_full()
        .p(theme_spacing(2.5))
        .rounded(px(RADIO_CARD_RADIUS))
        .border_1()
        .border_color(border_color)
        .when_some(background, |card, background| card.bg(background))
        .text_color(theme.typography.colors.primary)
        .transition_properties(
            &[
                gpui::TransitionProperty::Background,
                gpui::TransitionProperty::BorderColor,
            ],
            RADIO_CARD_TRANSITION,
            gpui::css_ease,
        )
        .when(disabled, |card| card.cursor_not_allowed().opacity(0.6))
        .when(!disabled, |card| {
            card.cursor_pointer()
                .hover(move |style| style.bg(hover_background))
                .on_click(move |_event, window, cx| on_select(window, cx))
        })
        .children(icon.map(|icon| icon.size(px(RADIO_CARD_ICON_SIZE))))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(description.map(|description| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.typography.colors.muted)
                        .child(description)
                })),
        )
        .child(Radio::new(
            SharedString::from(format!("{id}-radio")),
            RadioProps {
                variant: Variant::Outlined,
                color: ColorValue::Theme(if selected {
                    Color::Primary
                } else {
                    Color::Neutral
                }),
                checked: selected,
                ..RadioProps::default()
            },
        ))
}
