use std::time::Instant;

use gpui::{
    AnyElement, App, Entity, MouseButton, ObjectFit, Pixels, Point, SharedString, div, img,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_protocol::{BadgeSettings, is_always_visible_badge, normalize_badge_settings};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::icon_button;
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};
use crate::components::user::user_badges::badge_label;

const BADGE_ICON_SIZE: f32 = 20.0;
const SMALL_ICON_SIZE: f32 = 14.0;
const ROW_GAP: f32 = 2.0;
const ROW_PADDING_X: f32 = 1.5;
const ROW_PADDING_Y: f32 = 1.0;
const ROW_RADIUS: f32 = 6.0;
const ROW_DRAGGING_OPACITY: f32 = 0.7;
const HANDLE_OPACITY: f32 = 0.5;
const HIDDEN_ICON_OPACITY: f32 = 0.4;
const HIDDEN_LABEL_OPACITY: f32 = 0.5;
const LOCK_OPACITY: f32 = 0.5;
const LOCK_PADDING: f32 = 1.0;
const DRAG_ACTIVATION_DISTANCE: f32 = 4.0;

pub fn badges_sortable() -> SortableList {
    SortableList::new(SortableAxis::Vertical, DRAG_ACTIVATION_DISTANCE)
}

fn badge_keys(badges: &[&'static str]) -> Vec<SharedString> {
    badges
        .iter()
        .map(|badge| SharedString::from(*badge))
        .collect()
}

fn normalized(order: Vec<String>, hidden: Vec<String>) -> Option<BadgeSettings> {
    normalize_badge_settings(&BadgeSettings { order, hidden })
}

pub fn move_badge(badges: &[&'static str], old_index: usize, new_index: usize) -> Vec<String> {
    let mut order: Vec<String> = badges.iter().map(|badge| (*badge).to_owned()).collect();
    let dragged = order.remove(old_index);
    order.insert(new_index, dragged);
    order
}

pub fn toggle_hidden(settings: Option<&BadgeSettings>, badge: &str) -> Option<BadgeSettings> {
    let BadgeSettings { order, mut hidden } = settings.cloned().unwrap_or_default();
    match hidden.iter().position(|entry| entry == badge) {
        Some(position) => {
            hidden.remove(position);
        }
        None => hidden.push(badge.to_owned()),
    }
    normalized(order, hidden)
}

impl ProfileEditorState {
    pub(crate) fn current_badges(&self, cx: &App) -> Vec<&'static str> {
        let order = self
            .draft()
            .and_then(|draft| draft.badge_settings.as_ref())
            .map(|settings| settings.order.as_slice())
            .unwrap_or_default();
        self.client_state
            .as_ref()
            .and_then(|client_state| client_state.read(cx).current_user.as_ref())
            .map(|user| user.ordered_badges(order))
            .unwrap_or_default()
    }

    fn badges_drag_end(&mut self, cx: &mut gpui::Context<Self>) {
        let now = Instant::now();
        let badges = self.current_badges(cx);
        let Some(drop) = self.badges_sortable.release(&badge_keys(&badges), now) else {
            cx.notify();
            return;
        };
        let moved = drop.is_move();
        if moved {
            let order = move_badge(&badges, drop.old_index, drop.new_index);
            self.update_draft(cx, |draft| {
                let hidden = draft
                    .badge_settings
                    .as_ref()
                    .map(|settings| settings.hidden.clone())
                    .unwrap_or_default();
                draft.badge_settings = normalized(order, hidden);
            });
        }
        self.badges_sortable
            .settle(drop, moved, DropAnimation::SnapWhenMoved, now);
        cx.notify();
    }

    fn toggle_badge_hidden(&mut self, badge: &'static str, cx: &mut gpui::Context<Self>) {
        self.update_draft(cx, |draft| {
            draft.badge_settings = toggle_hidden(draft.badge_settings.as_ref(), badge);
        });
    }
}

struct BadgeRow {
    badge: &'static str,
    hidden: bool,
    key: SharedString,
    offset: Point<Pixels>,
    dragging: bool,
    measure: AnyElement,
    icon_url: String,
}

fn badge_action(
    state: &Entity<ProfileEditorState>,
    badge: &'static str,
    hidden: bool,
    cx: &App,
) -> AnyElement {
    if is_always_visible_badge(badge) {
        return mutualzz_ui::Tooltip::new(
            SharedString::from(format!("profile-badge-lock-tooltip-{badge}")),
            crate::components::tooltip::props(t(
                "settings:profile.inspector.appearance.badges.alwaysShown",
            )),
        )
        .child(
            div()
                .flex()
                .p(theme_spacing(LOCK_PADDING))
                .opacity(LOCK_OPACITY)
                .child(
                    Icon::new(IconName::LockSimple)
                        .size(px(SMALL_ICON_SIZE))
                        .color(cx.theme().typography.colors.primary),
                ),
        )
        .into_any_element();
    }
    let toggle_state = state.clone();
    let toggle_label = if hidden {
        t("settings:profile.inspector.appearance.badges.show")
    } else {
        t("settings:profile.inspector.appearance.badges.hide")
    };
    let aria_label = toggle_label.to_string();
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("profile-badge-toggle-tooltip-{badge}")),
        crate::components::tooltip::props(toggle_label),
    )
    .child(
        div()
            .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
                cx.stop_propagation()
            })
            .child(
                IconButton::new(
                    SharedString::from(format!("profile-badge-toggle-{badge}")),
                    Icon::new(if hidden {
                        IconName::EyeSlash
                    } else {
                        IconName::Eye
                    }),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(aria_label)
                .on_click(move |_event, _window, cx| {
                    toggle_state.update(cx, |state, cx| state.toggle_badge_hidden(badge, cx));
                }),
            ),
    )
    .into_any_element()
}

fn badge_row(state: &Entity<ProfileEditorState>, row: BadgeRow, cx: &App) -> AnyElement {
    let BadgeRow {
        badge,
        hidden,
        key,
        offset,
        dragging,
        measure,
        icon_url,
    } = row;
    let press_state = state.clone();
    div()
        .id(SharedString::from(format!("profile-badge-row-{badge}")))
        .relative()
        .left(offset.x)
        .top(offset.y)
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(ROW_GAP))
        .px(theme_spacing(ROW_PADDING_X))
        .py(theme_spacing(ROW_PADDING_Y))
        .rounded(px(ROW_RADIUS))
        .cursor_grab()
        .when(dragging, |row| row.opacity(ROW_DRAGGING_OPACITY))
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let position = event.position;
            press_state.update(cx, |state, cx| {
                state.badges_sortable.begin(key.clone(), position);
                cx.notify();
            });
        })
        .child(
            div().flex_none().opacity(HANDLE_OPACITY).child(
                Icon::new(IconName::DotsSixVertical)
                    .size(px(SMALL_ICON_SIZE))
                    .color(cx.theme().typography.colors.primary),
            ),
        )
        .child(
            img(icon_url)
                .flex_none()
                .size(px(BADGE_ICON_SIZE))
                .object_fit(ObjectFit::Contain)
                .when(hidden, |icon| icon.opacity(HIDDEN_ICON_OPACITY)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::BodySm)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .when(hidden, |label| label.opacity(HIDDEN_LABEL_OPACITY))
                .child(badge_label(badge)),
        )
        .child(badge_action(state, badge, hidden, cx))
        .child(measure)
        .into_any_element()
}

pub fn profile_badges_panel(state: &Entity<ProfileEditorState>, cx: &App) -> Option<AnyElement> {
    let snapshot = state.read(cx);
    let badges = snapshot.current_badges(cx);
    if badges.is_empty() {
        return None;
    }
    let settings = snapshot
        .draft()
        .and_then(|draft| draft.badge_settings.clone());
    let hidden_badges = settings
        .as_ref()
        .map(|settings| settings.hidden.clone())
        .unwrap_or_default();
    let rest = snapshot.rest().clone();
    let now = Instant::now();
    let keys = badge_keys(&badges);
    let offsets = snapshot.badges_sortable.offsets(&keys, now);
    let dragging_key = snapshot.badges_sortable.dragging_key().cloned();
    let capturing = snapshot.badges_sortable.is_capturing();
    let frames = snapshot.badges_sortable.animation_frames(now);

    let rows: Vec<AnyElement> = badges
        .iter()
        .copied()
        .enumerate()
        .map(|(index, badge)| {
            let key = keys[index].clone();
            badge_row(
                state,
                BadgeRow {
                    badge,
                    hidden: !is_always_visible_badge(badge)
                        && hidden_badges.iter().any(|entry| entry == badge),
                    dragging: dragging_key.as_ref() == Some(&key),
                    key,
                    offset: offsets.get(index).copied().unwrap_or_default(),
                    measure: snapshot.badges_sortable.measure(index, badges.len(), now),
                    icon_url: rest.badge_url(badge),
                },
                cx,
            )
        })
        .collect();

    let reset_state = state.clone();
    let move_state = state.clone();
    let up_state = state.clone();
    Some(
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.25))
                    .children(rows),
            )
            .when(settings.is_some(), |panel| {
                panel.child(
                    div().flex().child(
                        Button::new(
                            "profile-badges-reset",
                            t("settings:profile.inspector.appearance.badges.reset"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            reset_state.update(cx, |state, cx| {
                                state.update_draft(cx, |draft| draft.badge_settings = None)
                            });
                        }),
                    ),
                )
            })
            .children(frames)
            .when(capturing, |panel| {
                panel.child(pointer_capture(
                    move |position, _window, cx| {
                        move_state.update(cx, |state, cx| {
                            state.badges_sortable.move_to(position);
                            cx.notify();
                        });
                    },
                    move |_window, cx| {
                        up_state.update(cx, |state, cx| state.badges_drag_end(cx));
                    },
                ))
            })
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_badge_keeps_the_rest_in_order() {
        let moved = move_badge(&["Founder", "Staff", "Tester"], 0, 2);
        assert_eq!(moved, vec!["Staff", "Tester", "Founder"]);
    }

    #[test]
    fn toggling_hides_then_shows_and_clears_empty_settings() {
        let hidden = toggle_hidden(None, "Tester");
        assert_eq!(
            hidden,
            Some(BadgeSettings {
                order: Vec::new(),
                hidden: vec!["Tester".to_owned()],
            })
        );
        assert_eq!(toggle_hidden(hidden.as_ref(), "Tester"), None);
    }

    #[test]
    fn staff_cannot_be_hidden() {
        assert_eq!(toggle_hidden(None, "Staff"), None);
    }
}
