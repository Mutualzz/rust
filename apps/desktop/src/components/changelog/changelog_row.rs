use std::time::Duration;

use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, TransitionProperty, div, img, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::Changelog;
use mutualzz_client::changelogs::ChangelogPlatform;
use mutualzz_ui::{ActiveTheme, KeyTarget, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::changelog_version_pills::changelog_version_pills;
use super::{changelog_image_source, changelog_published_date};
use crate::components::support::SupportAction;

const TRANSITION: Duration = Duration::from_millis(120);
const GAP: f32 = 3.0;
const PADDING: f32 = 2.5;
const RADIUS: f32 = 12.0;
const ACTIVE_ALPHA: f32 = 0.16;
const HOVER_ALPHA: f32 = 0.08;
const THUMB_WIDTH: f32 = 56.0;
const THUMB_HEIGHT: f32 = 40.0;
const THUMB_RADIUS: f32 = 10.0;
const TILE_ICON_SIZE: f32 = 19.0;
const TILE_ACTIVE_ALPHA: f32 = 0.22;
const TEXT_GAP: f32 = 1.25;
const TITLE_GAP: f32 = 1.5;
const NEW_PADDING_X: f32 = 1.75;
const NEW_PADDING_Y: f32 = 1.0;
const NEW_ALPHA: f32 = 0.16;
const PILL_RADIUS: f32 = 999.0;
const FOCUS_RING_OFFSET: f32 = -2.0;

pub struct ChangelogRowProps<'row> {
    pub changelog: &'row Changelog,
    pub active: bool,
    pub new_label: Option<String>,
    pub platforms: &'row [ChangelogPlatform],
    pub on_click: SupportAction,
}

pub fn changelog_row(props: ChangelogRowProps, cx: &App) -> AnyElement {
    let ChangelogRowProps {
        changelog,
        active,
        new_label,
        platforms,
        on_click,
    } = props;
    let primary = cx.theme().colors.primary;
    let text_colors = cx.theme().typography.colors;
    let thumbnail = match changelog.image_url.as_deref() {
        Some(image_url) => img(changelog_image_source(image_url))
            .flex_none()
            .w(px(THUMB_WIDTH))
            .h(px(THUMB_HEIGHT))
            .rounded(px(THUMB_RADIUS))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(THUMB_WIDTH))
            .h(px(THUMB_HEIGHT))
            .rounded(px(THUMB_RADIUS))
            .bg(if active {
                primary.opacity(TILE_ACTIVE_ALPHA)
            } else {
                text_colors.primary.opacity(HOVER_ALPHA)
            })
            .child(
                Icon::new(IconName::Sparkle)
                    .weight(if active {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    })
                    .size(px(TILE_ICON_SIZE))
                    .color(if active { primary } else { text_colors.primary }),
            )
            .into_any_element(),
    };
    let new_tag = new_label.map(|new_label| {
        div()
            .flex_none()
            .px(theme_spacing(NEW_PADDING_X))
            .py(px(NEW_PADDING_Y))
            .rounded(px(PILL_RADIUS))
            .bg(primary.opacity(NEW_ALPHA))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(primary)
                    .whitespace_nowrap()
                    .child(new_label),
            )
    });
    let key_click = on_click.clone();
    div()
        .id(SharedString::from(format!(
            "changelog-row-{}",
            changelog.id
        )))
        .relative()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .min_w_0()
        .gap(theme_spacing(GAP))
        .p(theme_spacing(PADDING))
        .rounded(px(RADIUS))
        .cursor_pointer()
        .user_select_none()
        .transition_properties(
            &[TransitionProperty::Background],
            TRANSITION,
            gpui::css_ease,
        )
        .map(|row| {
            if active {
                row.bg(primary.opacity(ACTIVE_ALPHA))
            } else {
                row.hover(move |style| style.bg(text_colors.primary.opacity(HOVER_ALPHA)))
            }
        })
        .child(thumbnail)
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(TEXT_GAP))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(TITLE_GAP))
                        .max_w_full()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(if active {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::SEMIBOLD
                                })
                                .min_w_0()
                                .truncate()
                                .child(changelog.title.clone()),
                        )
                        .children(new_tag),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(theme_spacing(TITLE_GAP))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(text_colors.muted)
                                .whitespace_nowrap()
                                .child(changelog_published_date(changelog)),
                        )
                        .children(changelog_version_pills(changelog, platforms, false, cx)),
                ),
        )
        .child(
            KeyTarget::new(SharedString::from(format!(
                "changelog-row-key-{}",
                changelog.id
            )))
            .radius(px(RADIUS))
            .ring_offset(FOCUS_RING_OFFSET)
            .on_click(move |_event, window, cx| key_click(window, cx)),
        )
        .on_click(move |_event, window, cx| on_click(window, cx))
        .into_any_element()
}
