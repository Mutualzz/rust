use gpui::{AnyElement, App, SharedString, div, prelude::*};
use mutualzz_i18n::{rich_segments, t};
use mutualzz_ui::{ActiveTheme, Link, LinkProps, LinkUnderline, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

const TERMS_URL: &str = "https://mutualzz.com/tos";
const PRIVACY_URL: &str = "https://mutualzz.com/privacy";

fn link_url(tag: &str) -> Option<&'static str> {
    match tag {
        "terms" => Some(TERMS_URL),
        "privacy" => Some(PRIVACY_URL),
        _ => None,
    }
}

pub fn legal_consent(id_prefix: &str, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let mut pieces: Vec<AnyElement> = Vec::new();
    for (index, segment) in rich_segments(&t("auth:register.legalConsent"))
        .into_iter()
        .enumerate()
    {
        match segment.tag.as_deref().and_then(link_url) {
            Some(url) => pieces.push(
                Link::new(
                    SharedString::from(format!("{id_prefix}-legal-{index}")),
                    segment.text,
                    LinkProps {
                        underline: LinkUnderline::Hover,
                        level: Some(TypographyLevel::BodyXs),
                        ..LinkProps::default()
                    },
                )
                .on_click(move |_event, _window, cx| cx.open_url(url))
                .into_any_element(),
            ),
            None => pieces.extend(
                segment
                    .text
                    .split_inclusive(' ')
                    .map(|word| div().child(word.replace(' ', "\u{a0}")).into_any_element()),
            ),
        }
    }
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .justify_center()
        .w_full()
        .typography(TypographyLevel::BodyXs)
        .text_color(muted)
        .children(pieces)
        .into_any_element()
}
