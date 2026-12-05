use gpui::{AnyElement, App, FontWeight, div, prelude::*, px};
use mutualzz_client::Changelog;
use mutualzz_client::changelogs::{
    ChangelogPlatform, changelog_version_for, changelog_version_label,
};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, with_alpha};

const PILL_ALPHA: u8 = 12;
const PILL_RADIUS: f32 = 999.0;
const PILL_PADDING_X: f32 = 8.0;
const PILL_PADDING_Y: f32 = 2.0;
const PILL_BACKDROP_BLUR: f32 = 8.0;

pub fn changelog_version_pills(
    changelog: &Changelog,
    platforms: &[ChangelogPlatform],
    blurred: bool,
    cx: &App,
) -> Vec<AnyElement> {
    let theme = cx.theme();
    let show_platform_name = platforms.len() > 1;
    platforms
        .iter()
        .filter_map(|platform| {
            let version = changelog_version_for(changelog, *platform)?;
            Some(
                div()
                    .flex()
                    .flex_none()
                    .px(px(PILL_PADDING_X))
                    .py(px(PILL_PADDING_Y))
                    .rounded(px(PILL_RADIUS))
                    .bg(with_alpha(theme.colors.neutral, PILL_ALPHA))
                    .when(blurred, |pill| pill.backdrop_blur(px(PILL_BACKDROP_BLUR)))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(theme.typography.colors.muted)
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .child(changelog_version_label(
                                version,
                                *platform,
                                show_platform_name,
                            )),
                    )
                    .into_any_element(),
            )
        })
        .collect()
}
