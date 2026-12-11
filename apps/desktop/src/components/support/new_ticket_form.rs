use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Pixels, Render, SharedString, Subscription, TransitionProperty, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::support::{
    DEFAULT_SUPPORT_CATEGORY, NewSupportTicket, SUPPORT_CATEGORIES, TICKET_MESSAGE_MAX_LENGTH,
    TICKET_SUBJECT_MAX_LENGTH, support_category_key,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, KeyTarget,
    StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::{spawn_ticket_request, support_category_icon};
use crate::components::toast;
use crate::routes::authenticated::support::{TICKETS_QUERY, ticket_key};
use crate::stores::query_client;

pub const NEW_TICKET_FORM_PADDING: f32 = 5.0;
const TRANSITION: Duration = Duration::from_millis(120);
const FORM_GAP: f32 = 5.0;
const FIELD_GAP: f32 = 2.0;
const TILE_MIN_WIDTH: f32 = 170.0;
const TILE_GAP: f32 = 2.0;
const TILE_CONTENT_GAP: f32 = 2.5;
const TILE_PADDING: f32 = 3.0;
const TILE_RADIUS: f32 = 12.0;
const TILE_ICON_SIZE: f32 = 20.0;
const TILE_SELECTED_ALPHA: f32 = 0.18;
const TILE_ALPHA: f32 = 0.06;
const TILE_HOVER_ALPHA: f32 = 0.10;
const TILE_BORDER_ALPHA: f32 = 0.12;
const TILE_FOCUS_RING_OFFSET: f32 = 2.0;
const MESSAGE_MIN_ROWS: usize = 7;
const MESSAGE_MAX_ROWS: usize = 16;

pub type TicketCreated = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct NewTicketForm {
    rest: RestClient,
    width: f32,
    category: &'static str,
    category_focus: FocusHandle,
    subject: Entity<InputState>,
    message: Entity<InputState>,
    creating: bool,
    on_created: TicketCreated,
    _subscriptions: Vec<Subscription>,
}

pub fn tile_columns(width: f32) -> u16 {
    let tile_gap = f32::from(theme_spacing(TILE_GAP));
    (((width + tile_gap) / (TILE_MIN_WIDTH + tile_gap)).floor() as u16).max(1)
}

fn adjacent_category(category: &str, key: &str) -> Option<&'static str> {
    let count = SUPPORT_CATEGORIES.len();
    let index = SUPPORT_CATEGORIES
        .iter()
        .position(|value| *value == category)?;
    let next = match key {
        "right" | "down" => (index + 1) % count,
        "left" | "up" => (index + count - 1) % count,
        _ => return None,
    };
    Some(SUPPORT_CATEGORIES[next])
}

fn field_label(text: String) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn input_label(id: &'static str, text: String, input: &Entity<InputState>) -> AnyElement {
    let input = input.clone();
    div()
        .flex()
        .flex_row()
        .child(
            div()
                .id(id)
                .child(field_label(text))
                .on_click(move |_event, window, cx| {
                    let handle = input.focus_handle(cx);
                    window.focus(&handle, cx);
                }),
        )
        .into_any_element()
}

impl NewTicketForm {
    pub fn new(
        rest: RestClient,
        width: f32,
        on_created: TicketCreated,
        cx: &mut Context<Self>,
    ) -> Self {
        let subject = cx.new(|cx| InputState::new(cx).with_max_length(TICKET_SUBJECT_MAX_LENGTH));
        let message = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(MESSAGE_MIN_ROWS, Some(MESSAGE_MAX_ROWS))
                .with_max_length(TICKET_MESSAGE_MAX_LENGTH)
        });
        let subscriptions = [&subject, &message]
            .map(|input| {
                cx.subscribe(input, |_form, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .into();
        Self {
            rest,
            width,
            category: DEFAULT_SUPPORT_CATEGORY,
            category_focus: cx.focus_handle().tab_stop(true),
            subject,
            message,
            creating: false,
            on_created,
            _subscriptions: subscriptions,
        }
    }

    #[cfg(test)]
    pub fn category(&self) -> &'static str {
        self.category
    }

    #[cfg(test)]
    pub fn category_focus(&self) -> FocusHandle {
        self.category_focus.clone()
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    fn trimmed(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).text().trim().to_owned()
    }

    fn can_submit(&self, cx: &App) -> bool {
        !self.creating
            && !Self::trimmed(&self.subject, cx).is_empty()
            && !Self::trimmed(&self.message, cx).is_empty()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let window_handle = window.window_handle();
        let category = self.category;
        let subject = Self::trimmed(&self.subject, cx);
        let message = Self::trimmed(&self.message, cx);
        let on_created = self.on_created.clone();
        let rest = self.rest.clone();
        self.creating = true;
        cx.notify();
        spawn_ticket_request(
            async move {
                rest.create_support_ticket(NewSupportTicket {
                    category,
                    subject: &subject,
                    message: &message,
                })
                .await
            },
            move |result, form, cx| {
                let _ = form.update(cx, |form, _cx| form.creating = false);
                match result {
                    Ok(detail) => {
                        let ticket_id = detail.ticket.id.clone();
                        query_client::set_data(
                            &ticket_key(&ticket_id),
                            detail,
                            QueryOptions::default(),
                            cx,
                        );
                        query_client::invalidate(&[TICKETS_QUERY], cx);
                        let _ = window_handle
                            .update(cx, |_root, window, cx| on_created(ticket_id, window, cx));
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn select_category(&mut self, category: &'static str, cx: &mut Context<Self>) {
        self.category = category;
        cx.notify();
    }

    fn category_tile(&self, category: &'static str, cx: &Context<Self>) -> AnyElement {
        let selected = category == self.category;
        let primary = cx.theme().colors.primary;
        let text_colors = cx.theme().typography.colors;
        let border: Pixels = if selected { px(2.0) } else { px(1.0) };
        div()
            .id(SharedString::from(format!("support-category-{category}")))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .gap(theme_spacing(TILE_CONTENT_GAP))
            .p(theme_spacing(TILE_PADDING))
            .rounded(px(TILE_RADIUS))
            .cursor_pointer()
            .user_select_none()
            .transition_properties(
                &[TransitionProperty::Background],
                TRANSITION,
                gpui::css_ease,
            )
            .map(|tile| {
                if selected {
                    tile.bg(primary.opacity(TILE_SELECTED_ALPHA))
                } else {
                    tile.bg(text_colors.primary.opacity(TILE_ALPHA))
                        .hover(move |style| style.bg(text_colors.primary.opacity(TILE_HOVER_ALPHA)))
                }
            })
            .child(
                div()
                    .id(SharedString::from(format!(
                        "support-category-outline-{category}"
                    )))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(TILE_RADIUS))
                    .border(border)
                    .border_color(if selected {
                        primary
                    } else {
                        text_colors.primary.opacity(TILE_BORDER_ALPHA)
                    })
                    .transition_properties(
                        &[TransitionProperty::BorderColor],
                        TRANSITION,
                        gpui::css_ease,
                    ),
            )
            .child(
                Icon::new(support_category_icon(category))
                    .weight(if selected {
                        Weight::Fill
                    } else {
                        Weight::Regular
                    })
                    .size(px(TILE_ICON_SIZE))
                    .color(if selected {
                        primary
                    } else {
                        text_colors.secondary
                    }),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(if selected {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .min_w_0()
                    .child(t(&support_category_key(category))),
            )
            .when(selected, |tile| {
                tile.child(
                    KeyTarget::new("support-category-key")
                        .focus_handle(&self.category_focus)
                        .radius(px(TILE_RADIUS))
                        .ring_offset(TILE_FOCUS_RING_OFFSET)
                        .on_key(cx.listener(|form, event: &KeyDownEvent, window, cx| {
                            let key = event.keystroke.key.as_str();
                            if key == "enter" {
                                cx.stop_propagation();
                                form.submit(window, cx);
                            } else if let Some(category) = adjacent_category(form.category, key) {
                                cx.stop_propagation();
                                form.select_category(category, cx);
                            }
                        })),
                )
            })
            .on_click(cx.listener(move |form, _event, window, cx| {
                window.focus(&form.category_focus, cx);
                form.select_category(category, cx);
            }))
            .into_any_element()
    }
}

impl Render for NewTicketForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tiles: Vec<AnyElement> = SUPPORT_CATEGORIES
            .iter()
            .map(|category| self.category_tile(category, cx))
            .collect();
        let field = || {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .gap(theme_spacing(FIELD_GAP))
        };
        div()
            .id("support-new-ticket-form")
            .flex()
            .flex_col()
            .flex_1()
            .w_full()
            .h_full()
            .min_h_0()
            .overflow_y_scroll()
            .gap(theme_spacing(FORM_GAP))
            .p(theme_spacing(NEW_TICKET_FORM_PADDING))
            .child(
                field()
                    .child(field_label(t("common:support.category")))
                    .child(
                        div()
                            .grid()
                            .grid_cols(tile_columns(
                                self.width
                                    - f32::from(theme_spacing(NEW_TICKET_FORM_PADDING)) * 2.0,
                            ))
                            .gap(theme_spacing(TILE_GAP))
                            .children(tiles),
                    ),
            )
            .child(
                field()
                    .child(input_label(
                        "support-subject-label",
                        t("common:support.subjectPlaceholder"),
                        &self.subject,
                    ))
                    .child(
                        div()
                            .w_full()
                            .on_key_down(cx.listener(|form, event: &KeyDownEvent, window, cx| {
                                if event.keystroke.key == "enter" {
                                    form.submit(window, cx);
                                }
                            }))
                            .child(Input::new(
                                "support-ticket-subject",
                                &self.subject,
                                InputProps {
                                    full_width: true,
                                    ..InputProps::default()
                                },
                            )),
                    ),
            )
            .child(
                field()
                    .child(input_label(
                        "support-message-label",
                        t("common:support.describeIssue"),
                        &self.message,
                    ))
                    .child(Textarea::new(
                        "support-ticket-message",
                        &self.message,
                        TextareaProps::default(),
                    )),
            )
            .child(
                div().flex().flex_none().child(
                    Button::new(
                        "support-ticket-submit",
                        if self.creating {
                            t("common:report.submitting")
                        } else {
                            t("common:support.submitTicket")
                        },
                        ButtonProps {
                            disabled: !self.can_submit(cx),
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|form, _event, window, cx| form.submit(window, cx))),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_width_like_auto_fill() {
        assert_eq!(tile_columns(169.0), 1);
        assert_eq!(tile_columns(347.0), 1);
        assert_eq!(tile_columns(348.0), 2);
        assert_eq!(tile_columns(760.0), 4);
    }

    #[test]
    fn arrows_wrap_around_the_categories() {
        assert_eq!(adjacent_category("account", "right"), Some("bug"));
        assert_eq!(adjacent_category("account", "up"), Some("other"));
        assert_eq!(adjacent_category("other", "down"), Some("account"));
        assert_eq!(adjacent_category("bug", "tab"), None);
    }
}
