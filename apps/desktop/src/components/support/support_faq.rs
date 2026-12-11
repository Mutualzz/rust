use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, FontWeight, SharedString, Transformation, Window, div, percentage, prelude::*,
    px, svg,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, KeyTarget, StyledTypography, reduced_motion};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const FAQ_KEYS: [&str; 4] = ["report", "appeal", "delete", "block"];
const LIST_GAP: f32 = 2.0;
const RADIUS: f32 = 12.0;
const BACKGROUND_ALPHA: f32 = 0.06;
const SUMMARY_GAP: f32 = 3.0;
const SUMMARY_PADDING_Y: f32 = 3.25;
const PADDING_X: f32 = 4.0;
const ANSWER_PADDING_BOTTOM: f32 = 3.5;
const CARET_SIZE: f32 = 16.0;
const FOCUS_RING_OFFSET: f32 = -2.0;
const CARET_OPEN_TURNS: f32 = 0.5;
const CARET_DURATION: Duration = Duration::from_millis(150);

#[derive(Default)]
struct FaqItem {
    open: bool,
    from: f32,
    started: Option<Instant>,
}

impl FaqItem {
    fn target(&self) -> f32 {
        if self.open { CARET_OPEN_TURNS } else { 0.0 }
    }

    fn turns(&self, now: Instant) -> f32 {
        let Some(started) = self.started else {
            return self.target();
        };
        let progress = now.duration_since(started).as_secs_f32() / CARET_DURATION.as_secs_f32();
        if progress >= 1.0 {
            return self.target();
        }
        self.from + (self.target() - self.from) * gpui::css_ease(progress)
    }

    fn is_moving(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|started| now.duration_since(started) < CARET_DURATION)
    }

    fn toggle(&mut self, animated: bool, now: Instant) {
        self.from = self.turns(now);
        self.open = !self.open;
        self.started = animated.then_some(now);
    }
}

fn faq_item(key: &'static str, window: &mut Window, cx: &mut App) -> AnyElement {
    let item = window.use_keyed_state(
        SharedString::from(format!("support-faq-{key}")),
        cx,
        |_window, _cx| FaqItem::default(),
    );
    let now = Instant::now();
    let (open, turns, moving) = {
        let item = item.read(cx);
        (item.open, item.turns(now), item.is_moving(now))
    };
    if moving {
        window.request_animation_frame();
    }
    let text_colors = cx.theme().typography.colors;
    let background = text_colors.primary.opacity(BACKGROUND_ALPHA);
    let click_item = item.clone();
    let toggle = |item: &gpui::Entity<FaqItem>, cx: &mut App| {
        item.update(cx, |item, cx| {
            item.toggle(!reduced_motion(), Instant::now());
            cx.notify();
        });
    };
    let caret = Icon::new(IconName::CaretDown)
        .weight(Weight::Bold)
        .path()
        .ok()
        .map(|path| {
            svg()
                .flex_none()
                .size(px(CARET_SIZE))
                .text_color(text_colors.muted)
                .path(path)
                .with_transformation(Transformation::rotate(percentage(turns)))
        });
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .rounded(px(RADIUS))
        .bg(background)
        .child(
            div()
                .id(SharedString::from(format!("support-faq-summary-{key}")))
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(SUMMARY_GAP))
                .px(theme_spacing(PADDING_X))
                .py(theme_spacing(SUMMARY_PADDING_Y))
                .rounded(px(RADIUS))
                .cursor_pointer()
                .user_select_none()
                .hover(move |style| style.bg(background))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_1()
                        .min_w_0()
                        .child(t(&format!("common:support.faqItems.{key}.q"))),
                )
                .children(caret)
                .child(
                    KeyTarget::new(SharedString::from(format!("support-faq-key-{key}")))
                        .radius(px(RADIUS))
                        .ring_offset(FOCUS_RING_OFFSET)
                        .on_click(move |_event, _window, cx| toggle(&item, cx)),
                )
                .on_click(move |_event, _window, cx| toggle(&click_item, cx)),
        )
        .when(open, |details| {
            details.child(
                div()
                    .px(theme_spacing(PADDING_X))
                    .pb(theme_spacing(ANSWER_PADDING_BOTTOM))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.secondary)
                            .child(t(&format!("common:support.faqItems.{key}.a"))),
                    ),
            )
        })
        .into_any_element()
}

pub fn support_faq(window: &mut Window, cx: &mut App) -> AnyElement {
    let items: Vec<AnyElement> = FAQ_KEYS
        .iter()
        .map(|key| faq_item(key, window, cx))
        .collect();
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(theme_spacing(LIST_GAP))
        .children(items)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_turns_half_way_round_and_back() {
        let start = Instant::now();
        let mut item = FaqItem::default();
        assert_eq!(item.turns(start), 0.0);
        item.toggle(true, start);
        let halfway = start + CARET_DURATION / 2;
        let turning = item.turns(halfway);
        assert!(turning > 0.0 && turning < CARET_OPEN_TURNS);
        item.toggle(true, halfway);
        assert_eq!(item.turns(halfway), turning);
        assert_eq!(item.turns(halfway + CARET_DURATION), 0.0);
    }

    #[test]
    fn reduced_motion_skips_the_turn() {
        let start = Instant::now();
        let mut item = FaqItem::default();
        item.toggle(false, start);
        assert_eq!(item.turns(start), CARET_OPEN_TURNS);
        assert!(!item.is_moving(start));
    }
}
