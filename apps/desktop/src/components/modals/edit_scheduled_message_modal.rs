use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Task, Window, div, prelude::*, px,
};
use mutualzz_ui::{
    Button, ButtonProps, InputState, Modal, ModalCloseHandler, PaperProps, StyledTypography,
    Textarea, TextareaProps,
};
use mutualzz_ui_core::{Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 480.0;
const MODAL_VIEWPORT_MARGIN: f32 = 32.0;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const TEXTAREA_ROWS: usize = 5;
const MAX_CONTENT_LENGTH: usize = 2000;

pub type SaveScheduledContent = Rc<dyn Fn(String, &mut App) -> Task<bool>>;

pub struct EditScheduledMessageProps {
    pub id: SharedString,
    pub content: Option<String>,
    pub on_save: SaveScheduledContent,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct EditScheduledState {
    input: Entity<InputState>,
    saving: bool,
}

impl EditScheduledState {
    fn save(&mut self, on_save: SaveScheduledContent, on_done: FormDone, cx: &mut Context<Self>) {
        let content = self.input.read(cx).text().trim().to_owned();
        self.saving = true;
        cx.notify();
        let request = on_save(content, cx);
        cx.spawn(async move |state, cx| {
            let succeeded = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                cx.notify();
                if succeeded {
                    on_done(cx);
                }
            });
        })
        .detach();
    }
}

pub fn edit_scheduled_message_modal(
    props: EditScheduledMessageProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let initial = props.content.clone();
    let exists = initial.is_some();
    let state = window.use_keyed_state(props.id.clone(), cx, move |window, cx| {
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(TEXTAREA_ROWS, None)
                .with_max_length(MAX_CONTENT_LENGTH)
        });
        input.update(cx, |input, cx| {
            input.set_content(initial.unwrap_or_default(), window, cx)
        });
        EditScheduledState {
            input,
            saving: false,
        }
    });
    let snapshot = state.read(cx);
    let input = snapshot.input.clone();
    let saving = snapshot.saving;
    let viewport_width = f32::from(window.viewport_size().width);
    let cancel = props.on_close.clone();
    let on_save = props.on_save.clone();
    let on_done = props.on_done.clone();
    Modal::new(
        props.id.clone(),
        props.on_close.clone(),
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(MODAL_WIDTH.min(viewport_width - MODAL_VIEWPORT_MARGIN)))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(t("chat:scheduledMessages.editTitle")),
        )
        .child(Textarea::new(
            SharedString::from(format!("{}-text", props.id)),
            &input,
            TextareaProps::default(),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        SharedString::from(format!("{}-cancel", props.id)),
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: saving,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("{}-save", props.id)),
                        t("chat:scheduledMessages.save"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            expand: true,
                            disabled: saving || !exists,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let on_save = on_save.clone();
                        let on_done = on_done.clone();
                        state.update(cx, |state, cx| state.save(on_save, on_done, cx));
                    }),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
