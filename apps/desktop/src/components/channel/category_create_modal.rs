use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{PERMISSION_MANAGE_ROLES, has_permission};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, Modal,
    ModalCloseHandler, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::channel::channel_icon_field::{
    ChannelIconField, ChannelIconFieldOptions, PendingChannelIcon, channel_icon_error,
};
use crate::components::channel::channel_name::{
    ChannelTextAddons, ChannelTextAddonsOptions, channel_name_input,
};
use crate::components::modals::modal_form::FormDone;
use crate::components::paper::{self, paper};
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};

const MODAL_RADIUS: f32 = 8.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_WIDTH: f32 = 440.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const MODAL_MIN_HEIGHT: f32 = 250.0;

pub struct CategoryCreateProps {
    pub rest: RestClient,
    pub client_state: Entity<ClientState>,
    pub space_id: String,
    pub on_close: ModalCloseHandler,
    pub on_done: FormDone,
}

struct CategoryCreateState {
    name: Entity<InputState>,
    name_addons: ChannelTextAddons,
    icon_field: Entity<ChannelIconField>,
    creating: bool,
    is_private: bool,
    name_error: Option<String>,
    icon_error: Option<String>,
    _subscriptions: [Subscription; 2],
}

impl CategoryCreateState {
    fn create(
        &mut self,
        rest: RestClient,
        space_id: String,
        can_make_private: bool,
        on_done: FormDone,
        cx: &mut Context<Self>,
    ) {
        let name = self.name.read(cx).text().to_owned();
        if name.is_empty() || self.creating {
            return;
        }
        self.creating = true;
        let is_private = self.is_private && can_make_private;
        self.name_error = None;
        self.icon_error = None;
        let icon = self.icon_field.read(cx).pending(cx);
        self.icon_field
            .update(cx, |field, cx| field.set_disabled(true, cx));
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            let icon = icon.map(PendingChannelIcon::into_update).transpose()?;
            rest.create_category(space_id, name, icon, is_private).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.creating = false;
                state
                    .icon_field
                    .update(cx, |field, cx| field.set_disabled(false, cx));
                match result {
                    Ok(_category) => on_done(cx),
                    Err(error) => {
                        let field_errors = rest_error(&error)
                            .map(|rest_error| rest_error.errors.clone())
                            .unwrap_or_default();
                        state.icon_error = channel_icon_error(&field_errors);
                        if let Some(field_error) = field_errors
                            .iter()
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
            let name = channel_name_input(
                &props.rest,
                t("space:channels.createCategory.namePlaceholder"),
                cx,
            );
            window.focus(&name.focus_handle(cx), cx);
            let name_addons = ChannelTextAddons::new(
                ChannelTextAddonsOptions {
                    id: "create-category-name",
                    input: &name,
                    rest: &props.rest,
                    space_id: Some(props.space_id.clone()),
                    channel_id: None,
                    mentions: false,
                    timestamp_picker: false,
                    label_formatting: true,
                    style_formatting: true,
                },
                cx,
            );
            let icon_field = cx.new(|cx| {
                ChannelIconField::new(
                    ChannelIconFieldOptions {
                        rest: props.rest.clone(),
                        client_state: props.client_state.clone(),
                        space_id: props.space_id.clone(),
                        channel_id: None,
                        channel_type: ChannelType::Category,
                    },
                    cx,
                )
            });
            let subscriptions = [
                cx.subscribe(&name, |_state, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                }),
                cx.observe(&icon_field, |_state, _field, cx| cx.notify()),
            ];
            CategoryCreateState {
                name,
                name_addons,
                icon_field,
                creating: false,
                is_private: false,
                name_error: None,
                icon_error: None,
                _subscriptions: subscriptions,
            }
        },
    );
    let snapshot = state.read(cx);
    let name = snapshot.name.clone();
    let creating = snapshot.creating;
    let is_private = snapshot.is_private;
    let name_error = snapshot.name_error.clone();
    let icon_error = snapshot.icon_error.clone();
    let icon_field = snapshot.icon_field.clone();
    let name_picker = snapshot.name_addons.picker_element();
    let name_overlays = snapshot.name_addons.overlays();
    let empty = name.read(cx).text().is_empty();
    let can_make_private = has_permission(
        props
            .client_state
            .read(cx)
            .own_space_permissions(&props.space_id),
        PERMISSION_MANAGE_ROLES,
    );
    let private_state = state.clone();
    let private_row = can_make_private.then(|| {
        settings_toggle_row_with(
            "create-category-private",
            ToggleRowProps {
                title: t("space:channels.permissions.privateCategory").into(),
                description: Some(t("space:channels.permissions.privateCategoryHint").into()),
                checked: is_private,
                disabled: creating,
                before_switch: None,
                description_danger: None,
            },
            move |is_private, _window, cx| {
                private_state.update(cx, |state, cx| {
                    state.is_private = is_private;
                    cx.notify();
                });
            },
            cx,
        )
    });
    let danger = cx.theme().colors.danger;
    let viewport = window.viewport_size();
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
            state.update(cx, |state, cx| {
                state.create(rest, space_id, can_make_private, on_done, cx)
            });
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
        .w(px(MODAL_WIDTH))
        .max_w(viewport.width * MODAL_MAX_WIDTH_FRACTION)
        .max_h(viewport.height * MODAL_MAX_HEIGHT_FRACTION)
        .overflow_y_scroll()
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
                .py(theme_spacing(5.0))
                .gap(theme_spacing(4.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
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
                            .start_decorator(Icon::new(IconName::FolderSimple).weight(Weight::Fill))
                            .when_some(name_picker, |input, picker| input.end_decorator(picker)),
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
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(icon_field)
                        .children(icon_error.map(|error| {
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .text_color(danger)
                                .child(error)
                        })),
                )
                .children(private_row),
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
        )
        .children(name_overlays),
    )
    .show_close_button(false)
    .into_any_element()
}
