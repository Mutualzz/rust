use gpui::{AnyElement, App, ObjectFit, SharedString, div, img, prelude::*, px, relative};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

const SPACE_ICON_GROUP: &str = "space-icon";
const RESTING_RADIUS: f32 = 10.0;
const ACTIVE_RADIUS: f32 = 15.0;
const TEXT_PADDING_DIVISOR: f32 = 6.0;

pub fn as_acronym(name: &str) -> String {
    name.split(' ')
        .filter_map(|word| word.chars().next())
        .collect()
}

pub fn space_icon(
    id: impl Into<SharedString>,
    name: &str,
    icon_url: Option<String>,
    selected: bool,
    size: f32,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let text_primary = theme.typography.colors.primary;
    let radius = if selected {
        ACTIVE_RADIUS
    } else {
        RESTING_RADIUS
    };

    let avatar = div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .size(px(size))
        .rounded(px(radius))
        .cursor_pointer()
        .group(SPACE_ICON_GROUP)
        .hover(|style| style.rounded(px(ACTIVE_RADIUS)));

    match icon_url {
        Some(icon_url) => avatar.child(
            img(icon_url)
                .rounded(px(radius))
                .group_hover(SPACE_ICON_GROUP, |image| image.rounded(px(ACTIVE_RADIUS)))
                .size_full()
                .object_fit(ObjectFit::Cover),
        ),
        None => avatar
            .border_1()
            .border_color(primary)
            .p(px(size / TEXT_PADDING_DIVISOR))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_primary)
                    .child(as_acronym(name)),
            ),
    }
}

pub fn small_space_icon(
    name: &str,
    icon_url: Option<String>,
    size: f32,
    radius: f32,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let icon = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .size(px(size))
        .rounded(px(radius));
    match icon_url {
        Some(icon_url) => icon
            .child(
                img(icon_url)
                    .rounded(px(radius))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        None => icon
            .border_1()
            .border_color(theme.colors.primary)
            .text_size(px(size / 2.0))
            .line_height(relative(1.0))
            .text_color(theme.typography.colors.primary)
            .child(as_acronym(name))
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acronym_takes_the_first_letter_of_each_word() {
        assert_eq!(as_acronym("Mutualzz Dev Team"), "MDT");
        assert_eq!(as_acronym("solo"), "s");
    }
}
