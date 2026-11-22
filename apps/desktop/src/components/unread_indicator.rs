use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, is_light, negate};

const BADGE_SIZE: f32 = 16.0;
const BADGE_PADDING_INLINE: f32 = 4.0;
const BADGE_FONT_SIZE: f32 = 10.0;
const BADGE_LIMIT: u32 = 99;
const DOT_SIZE: f32 = 8.0;

pub fn unread_indicator(mention_count: u32, unread: bool, cx: &App) -> Option<AnyElement> {
    let theme = cx.theme();
    if mention_count > 0 {
        let danger = theme.colors.danger;
        let primary_text = theme.typography.colors.primary;
        let on_danger = if is_light(danger) {
            negate(primary_text)
        } else {
            primary_text
        };
        return Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(px(BADGE_SIZE))
                .h(px(BADGE_SIZE))
                .px(px(BADGE_PADDING_INLINE))
                .rounded_full()
                .bg(danger)
                .child(
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .text_size(px(BADGE_FONT_SIZE))
                        .text_color(on_danger)
                        .child(if mention_count > BADGE_LIMIT {
                            "99+".to_owned()
                        } else {
                            mention_count.to_string()
                        }),
                )
                .into_any_element(),
        );
    }
    if !unread {
        return None;
    }
    Some(
        div()
            .flex_none()
            .size(px(DOT_SIZE))
            .rounded_full()
            .bg(theme.typography.colors.primary)
            .into_any_element(),
    )
}
