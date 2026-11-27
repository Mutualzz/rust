use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, TransitionProperty, Window, div, img,
    prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{BadgeSettings, User};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{dynamic_elevation, theme_spacing, with_alpha};

const BADGE_HOVER_TRANSITION: std::time::Duration = std::time::Duration::from_millis(150);
const BADGE_HOVER_LIFT: f32 = -1.0;
const BADGE_HOVER_SCALE: f32 = 1.1;
const TRAY_PADDING_X: f32 = 6.0;
const TRAY_PADDING_Y: f32 = 4.0;
const TRAY_MARGIN_TOP: f32 = 4.0;
const TRAY_ELEVATION: i8 = 5;
const TRAY_ALPHA: u8 = 60;
const TRAY_BORDER_ALPHA: u8 = 15;
pub const MAX_VISIBLE_BADGES: usize = 6;
const OVERFLOW_PADDING_X: f32 = 4.0;
const OVERFLOW_FONT_RATIO: f32 = 0.55;
const OVERFLOW_HOVER_ALPHA: u8 = 25;

pub fn split_badges(
    badges: Vec<&'static str>,
    max: usize,
) -> (Vec<&'static str>, Vec<&'static str>) {
    if badges.len() <= max {
        return (badges, Vec::new());
    }
    let mut visible = badges;
    let hidden = visible.split_off(max.saturating_sub(1));
    (visible, hidden)
}

pub fn badge_label(badge: &str) -> String {
    t(&format!("common:badges.{badge}"))
}

struct BadgeEntry {
    name: &'static str,
    url: String,
    label: String,
}

pub fn user_badges(
    id_prefix: &str,
    user: &User,
    settings: Option<&BadgeSettings>,
    size: f32,
    max: usize,
    rest: &RestClient,
) -> Option<AnyElement> {
    let badges = user.visible_badges(settings);
    if badges.is_empty() {
        return None;
    }
    let entries = badges
        .into_iter()
        .map(|badge| BadgeEntry {
            name: badge,
            url: rest.badge_url(badge),
            label: badge_label(badge),
        })
        .collect();
    Some(
        BadgeTray {
            key: SharedString::from(format!("{id_prefix}-badges-{}", user.id)),
            entries,
            size,
            max,
        }
        .into_any_element(),
    )
}

#[derive(IntoElement)]
struct BadgeTray {
    key: SharedString,
    entries: Vec<BadgeEntry>,
    size: f32,
    max: usize,
}

impl RenderOnce for BadgeTray {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let expanded_state = window.use_keyed_state(self.key.clone(), cx, |_window, _cx| false);
        let expanded = *expanded_state.read(cx);
        let names: Vec<&'static str> = self.entries.iter().map(|entry| entry.name).collect();
        let (collapsed_names, hidden_names) = split_badges(names, self.max);
        let collapsed_count = collapsed_names.len();
        let shown_count = if expanded {
            self.entries.len()
        } else {
            collapsed_count
        };
        let overflow = (!hidden_names.is_empty()).then(|| {
            overflow_chip(
                &self.key,
                hidden_names.len(),
                expanded,
                self.size,
                move |cx| {
                    expanded_state.update(cx, |expanded, cx| {
                        *expanded = !*expanded;
                        cx.notify();
                    })
                },
                cx,
            )
        });
        let reduced_motion = mutualzz_ui::reduced_motion();
        let size = self.size;
        let key = self.key;
        let tray_background = with_alpha(
            dynamic_elevation(cx.theme().colors.surface.solid(), TRAY_ELEVATION),
            TRAY_ALPHA,
        );
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .self_start()
            .mt(px(TRAY_MARGIN_TOP))
            .px(px(TRAY_PADDING_X))
            .py(px(TRAY_PADDING_Y))
            .rounded_full()
            .bg(tray_background)
            .border_1()
            .border_color(with_alpha(cx.theme().colors.neutral, TRAY_BORDER_ALPHA))
            .gap(theme_spacing(1.5))
            .children(self.entries.into_iter().take(shown_count).map(|entry| {
                mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("{key}-{}", entry.name)),
                    crate::components::tooltip::props(entry.label),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{key}-icon-{}", entry.name)))
                        .flex()
                        .when(!reduced_motion, |icon| {
                            icon.transition_properties(
                                &[TransitionProperty::Transform],
                                BADGE_HOVER_TRANSITION,
                                gpui::css_ease,
                            )
                            .hover(|style| {
                                style
                                    .translate(px(0.0), px(BADGE_HOVER_LIFT))
                                    .scale(BADGE_HOVER_SCALE)
                            })
                        })
                        .child(img(entry.url).size(px(size)).object_fit(ObjectFit::Contain)),
                )
            }))
            .children(overflow)
    }
}

fn overflow_chip(
    key: &str,
    count: usize,
    expanded: bool,
    size: f32,
    toggle: impl Fn(&mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let font_size = (size * OVERFLOW_FONT_RATIO).round();
    let muted = cx.theme().typography.colors.muted;
    let primary = cx.theme().typography.colors.primary;
    let neutral = cx.theme().colors.neutral;
    div()
        .id(SharedString::from(format!("{key}-overflow-chip")))
        .flex()
        .items_center()
        .justify_center()
        .h(px(size))
        .min_w(px(size))
        .px(px(OVERFLOW_PADDING_X))
        .rounded_full()
        .text_size(px(font_size))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(1.0))
        .text_color(muted)
        .bg(with_alpha(neutral, TRAY_BORDER_ALPHA))
        .cursor_pointer()
        .transition_properties(
            &[
                TransitionProperty::Background,
                TransitionProperty::TextColor,
            ],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .hover(move |style| {
            style
                .bg(with_alpha(neutral, OVERFLOW_HOVER_ALPHA))
                .text_color(primary)
        })
        .on_click(move |_event, _window, cx| {
            cx.stop_propagation();
            toggle(cx);
        })
        .map(|chip| {
            if expanded {
                chip.child(
                    Icon::new(IconName::CaretLeft)
                        .weight(Weight::Bold)
                        .size(px(font_size))
                        .text_color(muted),
                )
            } else {
                chip.child(format!("+{count}"))
            }
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::split_badges;

    #[test]
    fn keeps_every_badge_up_to_the_limit() {
        let (visible, hidden) = split_badges(vec!["Founder", "Staff", "Tester"], 3);
        assert_eq!(visible, vec!["Founder", "Staff", "Tester"]);
        assert!(hidden.is_empty());
    }

    #[test]
    fn overflow_takes_the_last_slot() {
        let badges = vec![
            "Founder",
            "Staff",
            "Employee",
            "Developer",
            "Artist",
            "Creator",
            "Tester",
        ];
        let (visible, hidden) = split_badges(badges, 6);
        assert_eq!(
            visible,
            vec!["Founder", "Staff", "Employee", "Developer", "Artist"]
        );
        assert_eq!(hidden, vec!["Creator", "Tester"]);
    }
}
