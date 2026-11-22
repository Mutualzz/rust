use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::{RestClient, rest_error};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, Modal,
    ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};

const MODAL_RADIUS: f32 = 8.0;
const MODAL_ELEVATION: u8 = 1;
const MODAL_ELEVATION_EMBOSSED: u8 = 5;
const MODAL_WIDTH_FRACTION: f32 = 0.2;
const MODAL_MIN_HEIGHT: f32 = 250.0;

pub struct CategoryCreateProps {
    pub rest: RestClient,
    pub space_id: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct CategoryCreateState {
    name: Entity<InputState>,
    creating: bool,
    name_error: Option<String>,
    _subscription: Subscription,
}

impl CategoryCreateState {
    fn create(
        &mut self,
        rest: RestClient,
        space_id: String,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        let name = self.name.read(cx).text().to_owned();
        if name.is_empty() || self.creating {
            return;
        }
        self.creating = true;
        cx.notify();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.create_category(&space_id, &name).await },
            );
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.creating = false;
                match result {
                    Ok(()) => on_done(cx),
                    Err(error) => {
                        if let Some(field_error) = rest_error(&error)
                            .into_iter()
                            .flat_map(|rest_error| rest_error.errors.iter())
                            .rfind(|field_error| field_error.path == "name")
                        {
                            state.name_error = Some(field_error.message.clone());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn category_create_modal(
    props: CategoryCreateProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("create-category-{}", props.space_id)),
        cx,
        |window, cx| {
            let name = cx.new(|cx| {
                InputState::new(cx)
                    .with_placeholder(t("space:channels.createCategory.namePlaceholder"))
            });
            window.focus(&name.focus_handle(cx), cx);
            let subscription = cx
                .subscribe(&name, |_state, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                });
            CategoryCreateState {
                name,
                creating: false,
                name_error: None,
                _subscription: subscription,
            }
        },
    );
    let snapshot = state.read(cx);
    let name = snapshot.name.clone();
    let creating = snapshot.creating;
    let name_error = snapshot.name_error.clone();
    let empty = name.read(cx).text().is_empty();
    let danger = cx.theme().colors.danger;
    let width = f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION;
    let cancel = props.on_close.clone();
    let submit: Rc<dyn Fn(&mut App)> = {
        let state = state.clone();
        let rest = props.rest.clone();
        let space_id = props.space_id.clone();
        let on_done = props.on_done.clone();
        Rc::new(move |cx| {
            let rest = rest.clone();
            let space_id = space_id.clone();
            let on_done = on_done.clone();
            state.update(cx, |state, cx| state.create(rest, space_id, on_done, cx));
        })
    };
    let enter_submit = submit.clone();
    Modal::new(
        "create-category-modal",
        props.on_close.clone(),
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .id("create-category-card")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .justify_between()
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .min_h(px(MODAL_MIN_HEIGHT))
        .px(theme_spacing(5.0))
        .on_key_down(move |event, _window, cx| {
            if event.keystroke.key == "enter" {
                enter_submit(cx);
            }
        })
        .child(
            div()
                .flex()
                .flex_col()
                .my_auto()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .child(t("space:channels.createCategory.name")),
                )
                .child(
                    Input::new(
                        "create-category-name",
                        &name,
                        InputProps {
                            color: ColorValue::Theme(Color::Neutral),
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::FolderSimple).weight(Weight::Fill)),
                )
                .children(name_error.map(|error| {
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(danger)
                        .child(error)
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .mb(theme_spacing(2.5))
                .child(
                    Button::new(
                        "create-category-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Danger.into(),
                            expand: true,
                            disabled: creating,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::new(
                        "create-category-submit",
                        t("space:channels.createCategory.submit"),
                        ButtonProps {
                            expand: true,
                            disabled: creating || empty,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| submit(cx)),
                ),
        ),
    )
    .show_close_button(false)
    .into_any_element()
}
