use gpui::{
    Context, Entity, EventEmitter, Focusable, FontWeight, Subscription, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::threads::{
    DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES, THREAD_NAME_MAX_LENGTH, thread_name_from_message,
};
use mutualzz_client::{ClientState, CreateThreadRequest, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use super::{auto_archive_select, switch_row, thread_error_message};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 12.0;
const CARD_WIDTH: f32 = 440.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;

pub enum CreateThreadEvent {
    Close,
    Created(String),
}

pub struct CreateThreadModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    parent_id: String,
    starter_message_id: Option<String>,
    name: Entity<InputState>,
    is_private: bool,
    auto_archive_minutes: u32,
    pending: bool,
    _subscription: Subscription,
}

impl EventEmitter<CreateThreadEvent> for CreateThreadModal {}

impl CreateThreadModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        parent_id: String,
        starter_message: Option<(String, Option<String>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let starter_name = thread_name_from_message(
            starter_message
                .as_ref()
                .and_then(|(_message_id, content)| content.as_deref()),
        );
        let name = cx.new(|cx| {
            let mut input = InputState::new(cx)
                .with_max_length(THREAD_NAME_MAX_LENGTH)
                .with_placeholder(t("chat:threads.namePlaceholder"));
            input.set_content(starter_name, window, cx);
            input
        });
        window.focus(&name.focus_handle(cx), cx);
        let subscription = cx.subscribe(&name, |_modal, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        Self {
            rest,
            client_state,
            parent_id,
            starter_message_id: starter_message.map(|(message_id, _content)| message_id),
            name,
            is_private: false,
            auto_archive_minutes: DEFAULT_THREAD_AUTO_ARCHIVE_MINUTES,
            pending: false,
            _subscription: subscription,
        }
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().trim().to_owned();
        if name.is_empty() || self.pending {
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let parent_id = self.parent_id.clone();
        let request = CreateThreadRequest {
            name,
            private: self.is_private.then_some(true),
            message_id: self.starter_message_id.clone(),
            auto_archive_minutes: self.auto_archive_minutes,
        };
        let task =
            Tokio::spawn_result(
                cx,
                async move { rest.create_thread(&parent_id, &request).await },
            );
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(thread) => {
                        let thread_id = thread.id.clone();
                        modal.client_state.update(cx, |state, _cx| {
                            state.upsert_channel(thread);
                            state.set_thread_joined(&thread_id, true);
                        });
                        cx.emit(CreateThreadEvent::Created(thread_id));
                    }
                    Err(error) => {
                        crate::components::toast::show_error(thread_error_message(&error), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for CreateThreadModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_create_private = self.starter_message_id.is_none()
            && self
                .client_state
                .read(cx)
                .can_create_thread(&self.parent_id, true);
        let empty = self.name.read(cx).text().trim().is_empty();
        let pending = self.pending;
        let muted = cx.theme().typography.colors.muted;
        paper(
            PaperProps {
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .id("create-thread-card")
        .flex_col()
        .gap(theme_spacing(2.5))
        .p(theme_spacing(5.0))
        .rounded(px(CARD_RADIUS))
        .w(px(CARD_WIDTH))
        .max_w_full()
        .on_key_down(
            cx.listener(|modal, event: &gpui::KeyDownEvent, _window, cx| {
                if event.keystroke.key == "enter" {
                    modal.create(cx);
                }
            }),
        )
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(t("chat:threads.createTitle")),
        )
        .child(input_with_label(
            InputWithLabelProps {
                id: "create-thread-name".into(),
                label: t("chat:threads.name").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.name,
            window,
            cx,
        ))
        .child(auto_archive_select(
            "create-thread-auto-archive",
            self.auto_archive_minutes,
            {
                let modal = cx.weak_entity();
                move |minutes, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.auto_archive_minutes = minutes;
                        cx.notify();
                    });
                }
            },
        ))
        .when(can_create_private, |card| {
            let modal = cx.weak_entity();
            card.child(switch_row(
                "create-thread-private",
                t("chat:threads.private"),
                Some(t("chat:threads.privateHint")),
                self.is_private,
                muted,
                move |checked, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.is_private = checked;
                        cx.notify();
                    });
                },
            ))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "create-thread-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|_modal, _event, _window, cx| {
                        cx.emit(CreateThreadEvent::Close);
                    })),
                )
                .child(
                    Button::new(
                        "create-thread-submit",
                        t("chat:threads.create"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            expand: true,
                            loading: pending,
                            disabled: empty,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.create(cx))),
                ),
        )
    }
}
