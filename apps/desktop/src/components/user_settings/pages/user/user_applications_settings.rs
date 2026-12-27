use mutualzz_i18n::{t, t_args};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, KeyDownEvent, ObjectFit,
    PathPromptOptions, SharedString, Subscription, WeakEntity, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::applications::{
    APPLICATION_DESCRIPTION_MAX_LENGTH, APPLICATION_NAME_MAX_LENGTH, Application,
    MAX_APPLICATIONS_PER_USER, application_dirty, application_name_valid,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{AvatarFile, RestClient};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, StyledTypography, Textarea,
    TextareaProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::delete_application_confirm::{
    DeleteApplicationConfirmProps, delete_application_confirm,
};
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::state::{SettingsState, register_draft};
use crate::components::settings::types::SettingsDraft;
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::components::user_settings::settings_field::settings_section_described;
use crate::components::user_settings::{SettingsToast, ToastHandler};
use crate::fonts::monospace_font;
use crate::stores::query_client;

fn applications_key() -> QueryKey {
    QueryKey::new(["applications", "@me"])
}

const ICON_SIZE: f32 = 64.0;
const ICON_RADIUS: f32 = 12.0;
const ICON_PLACEHOLDER_SIZE: f32 = 32.0;
const ICON_PLACEHOLDER_OPACITY: f32 = 0.5;

const EMPTY_PADDING_Y: f32 = 32.0;
const SKELETON_COUNT: usize = 2;
const ACCEPTED_ICON_TYPES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("jxl", "image/jxl"),
];

fn rest_error_message(error: &anyhow::Error) -> String {
    let message = error.to_string();
    if message.is_empty() {
        t("settings:applications.error")
    } else {
        message
    }
}

fn icon_content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    ACCEPTED_ICON_TYPES
        .iter()
        .find(|(accepted, _content_type)| *accepted == extension)
        .map(|(_accepted, content_type)| *content_type)
}

pub struct ApplicationsState {
    rest: RestClient,
    toast: ToastHandler,
    new_name: Entity<InputState>,
    creating: bool,
    saving: HashSet<String>,
    uploading: HashSet<String>,
    removing_icon: HashSet<String>,
    confirm_delete: Option<Application>,
    delete_pending: bool,
    _subscription: Subscription,
}

impl ApplicationsState {
    fn new(rest: RestClient, toast: ToastHandler, cx: &mut Context<Self>) -> Self {
        let new_name =
            cx.new(|cx| InputState::new(cx).with_max_length(APPLICATION_NAME_MAX_LENGTH));
        let subscription =
            cx.subscribe(&new_name, |_state, _input, _event: &InputStateEvent, cx| {
                cx.notify();
            });
        let mut state = Self {
            rest,
            toast,
            new_name,
            creating: false,
            saving: HashSet::new(),
            uploading: HashSet::new(),
            removing_icon: HashSet::new(),
            confirm_delete: None,
            delete_pending: false,
            _subscription: subscription,
        };
        state.fetch(cx);
        state
    }

    fn notify_toast(&self, toast: SettingsToast, cx: &mut App) {
        let handler = self.toast.clone();
        handler(toast, cx);
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure(
            &applications_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move { rest.applications().await }
            },
            cx,
        );
    }

    fn replace(updated: Application, cx: &mut App) {
        query_client::update_data::<Vec<Application>>(
            &applications_key(),
            |applications| {
                if let Some(existing) = applications
                    .iter_mut()
                    .find(|application| application.id == updated.id)
                {
                    *existing = updated;
                }
            },
            cx,
        );
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_name.read(cx).text().to_owned();
        self.creating = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.create_application(&name).await });
        cx.spawn_in(window, async move |state, cx| {
            let result = request.await;
            let _ = state.update_in(cx, |state, window, cx| {
                state.creating = false;
                match result {
                    Ok(created) => {
                        query_client::update_data::<Vec<Application>>(
                            &applications_key(),
                            |applications| applications.insert(0, created),
                            cx,
                        );
                        state
                            .new_name
                            .update(cx, |input, cx| input.set_content("", window, cx));
                        state.notify_toast(
                            SettingsToast::Success(t("settings:applications.created").to_owned()),
                            cx,
                        );
                    }
                    Err(error) => {
                        state.notify_toast(SettingsToast::Error(rest_error_message(&error)), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save(
        &mut self,
        id: String,
        name: String,
        description: String,
        inputs: WeakEntity<ApplicationCardInputs>,
        cx: &mut Context<Self>,
    ) {
        self.saving.insert(id.clone());
        cx.notify();
        let rest = self.rest.clone();
        let request_id = id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_application(&request_id, &name, &description)
                .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving.remove(&id);
                match result {
                    Ok(updated) => {
                        let _ = inputs.update(cx, |inputs, _cx| {
                            inputs.saved = Some(updated.clone());
                        });
                        Self::replace(updated, cx);
                        state.notify_toast(
                            SettingsToast::Success(t("settings:applications.saved").to_owned()),
                            cx,
                        );
                    }
                    Err(error) => {
                        state.notify_toast(SettingsToast::Error(rest_error_message(&error)), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn upload_icon(&mut self, id: String, path: PathBuf, cx: &mut Context<Self>) {
        let Some(content_type) = icon_content_type(&path) else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("icon")
            .to_owned();
        self.uploading.insert(id.clone());
        cx.notify();
        let rest = self.rest.clone();
        let request_id = id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let bytes = std::fs::read(&path)?;
            rest.upload_application_icon(
                &request_id,
                AvatarFile {
                    bytes,
                    filename,
                    content_type: content_type.to_owned(),
                },
            )
            .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.uploading.remove(&id);
                match result {
                    Ok(updated) => Self::replace(updated, cx),
                    Err(error) => {
                        state.notify_toast(SettingsToast::Error(rest_error_message(&error)), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_icon(&mut self, id: String, cx: &mut Context<Self>) {
        self.removing_icon.insert(id.clone());
        cx.notify();
        let rest = self.rest.clone();
        let request_id = id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.remove_application_icon(&request_id).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.removing_icon.remove(&id);
                match result {
                    Ok(updated) => Self::replace(updated, cx),
                    Err(error) => {
                        state.notify_toast(SettingsToast::Error(rest_error_message(&error)), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        let Some(application) = self.confirm_delete.clone() else {
            return;
        };
        self.delete_pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let request_id = application.id.clone();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.delete_application(&request_id).await },
        );
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.delete_pending = false;
                match result {
                    Ok(()) => {
                        query_client::update_data::<Vec<Application>>(
                            &applications_key(),
                            |applications| {
                                applications.retain(|existing| existing.id != application.id)
                            },
                            cx,
                        );
                        state.confirm_delete = None;
                        state.notify_toast(
                            SettingsToast::Success(t("settings:applications.deleted").to_owned()),
                            cx,
                        );
                    }
                    Err(error) => {
                        state.notify_toast(SettingsToast::Error(rest_error_message(&error)), cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub struct ApplicationCardInputs {
    name: Entity<InputState>,
    description: Entity<InputState>,
    saved: Option<Application>,
    _subscriptions: [Subscription; 2],
}

impl ApplicationCardInputs {
    fn new(application: &Application, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(cx).with_max_length(APPLICATION_NAME_MAX_LENGTH));
        let description = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(1, None)
                .with_max_length(APPLICATION_DESCRIPTION_MAX_LENGTH)
                .with_placeholder(t("settings:applications.descriptionPlaceholder"))
        });
        let notify =
            |_inputs: &mut Self, _input, _event: &InputStateEvent, cx: &mut Context<Self>| {
                cx.notify();
            };
        let mut inputs = Self {
            _subscriptions: [
                cx.subscribe(&name, notify),
                cx.subscribe(&description, notify),
            ],
            name,
            description,
            saved: None,
        };
        inputs.show(application, window, cx);
        inputs
    }

    fn show(&mut self, application: &Application, window: &mut Window, cx: &mut Context<Self>) {
        let name = application.name.clone();
        let description = application.description.clone().unwrap_or_default();
        self.name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.description
            .update(cx, |input, cx| input.set_content(description, window, cx));
        cx.notify();
    }
}

fn application_icon(application: &Application, rest: &RestClient) -> AnyElement {
    match application.icon.as_deref() {
        Some(hash) => div()
            .flex()
            .flex_none()
            .size(px(ICON_SIZE))
            .child(
                img(rest.application_icon_url(&application.id, hash))
                    .size_full()
                    .rounded(px(ICON_RADIUS))
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        None => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ICON_SIZE))
            .rounded(px(ICON_RADIUS))
            .opacity(ICON_PLACEHOLDER_OPACITY)
            .child(
                Icon::new(IconName::GameController)
                    .weight(Weight::Fill)
                    .size(px(ICON_PLACEHOLDER_SIZE)),
            )
            .into_any_element(),
    }
}

fn application_card(
    state: &Entity<ApplicationsState>,
    application: Application,
    settings: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = application.id.clone();
    let card_application = application.clone();
    let inputs = window.use_keyed_state(
        SharedString::from(format!("application-card-{id}")),
        cx,
        move |window, cx| ApplicationCardInputs::new(&card_application, window, cx),
    );
    inputs.update(cx, |inputs, cx| {
        if let Some(saved) = inputs.saved.take() {
            inputs.show(&saved, window, cx);
        }
    });
    let name_input = inputs.read(cx).name.clone();
    let description_input = inputs.read(cx).description.clone();
    let name = name_input.read(cx).text().to_owned();
    let description = description_input.read(cx).text().to_owned();
    let snapshot = state.read(cx);
    let saving = snapshot.saving.contains(&id);
    let uploading = snapshot.uploading.contains(&id);
    let removing = snapshot.removing_icon.contains(&id);
    let busy = saving || uploading || removing;
    let dirty = application_dirty(&application, &name, &description);
    let rest = snapshot.rest.clone();
    let muted = cx.theme().typography.colors.muted;

    let copy_state = state.clone();
    let copy_id = id.clone();
    let upload_state = state.clone();
    let upload_id = id.clone();
    let remove_state = state.clone();
    let remove_id = id.clone();
    let delete_state = state.clone();
    let delete_application = application.clone();
    let save_state = state.clone();
    let save_id = id.clone();
    let save_inputs = inputs.clone();

    if dirty {
        let trimmed_valid = application_name_valid(&name);
        let reset_inputs = inputs.clone();
        let reset_application = application.clone();
        register_draft(
            settings,
            SettingsDraft {
                saving,
                can_save: !busy && trimmed_valid,
                on_save: Rc::new(move |_window, cx| {
                    let name = name.clone();
                    let description = description.clone();
                    let inputs = save_inputs.downgrade();
                    save_state.update(cx, |state, cx| {
                        state.save(save_id.clone(), name, description, inputs, cx)
                    });
                }),
                on_reset: Rc::new(move |window, cx| {
                    reset_inputs
                        .update(cx, |inputs, cx| inputs.show(&reset_application, window, cx));
                }),
            },
            cx,
        );
    }

    settings_card(cx)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(application_icon(&application, &rest))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(theme_spacing(0.75))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::BOLD)
                                .child(SharedString::from(application.name.clone())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.0))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(muted)
                                        .font_family(monospace_font())
                                        .child(SharedString::from(id.clone())),
                                )
                                .child(
                                    Button::new(
                                        SharedString::from(format!("application-copy-{id}")),
                                        t("settings:applications.copyId"),
                                        ButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Plain,
                                            ..button::default_props()
                                        },
                                    )
                                    .on_click(
                                        move |_event, _window, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_id.clone(),
                                            ));
                                            let toast = copy_state.read(cx).toast.clone();
                                            toast(
                                                SettingsToast::Success(
                                                    t("settings:applications.copied").to_owned(),
                                                ),
                                                cx,
                                            );
                                        },
                                    ),
                                ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .child(
                    Button::new(
                        SharedString::from(format!("application-upload-{id}")),
                        t("settings:applications.uploadIcon"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Outlined,
                            disabled: busy,
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let receiver = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: None,
                        });
                        let upload_state = upload_state.clone();
                        let upload_id = upload_id.clone();
                        cx.spawn(async move |cx| {
                            let Ok(Ok(Some(paths))) = receiver.await else {
                                return;
                            };
                            let Some(path) = paths.into_iter().next() else {
                                return;
                            };
                            cx.update(|cx| {
                                upload_state
                                    .update(cx, |state, cx| state.upload_icon(upload_id, path, cx))
                            });
                        })
                        .detach();
                    }),
                )
                .when(application.icon.is_some(), |row| {
                    row.child(
                        Button::new(
                            SharedString::from(format!("application-remove-icon-{id}")),
                            t("settings:applications.removeIcon"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Plain,
                                color: Color::Neutral.into(),
                                disabled: busy,
                                ..button::default_props()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            remove_state
                                .update(cx, |state, cx| state.remove_icon(remove_id.clone(), cx));
                        }),
                    )
                }),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("settings:applications.iconHint")),
        )
        .child(input_with_label(
            InputWithLabelProps {
                id: SharedString::from(format!("application-name-{id}")).into(),
                label: t("settings:applications.name").into(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &name_input,
            window,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::MEDIUM)
                        .child(t("settings:applications.description")),
                )
                .child(Textarea::new(
                    SharedString::from(format!("application-description-{id}")),
                    &description_input,
                    TextareaProps::default(),
                )),
        )
        .child(
            div().flex().flex_row().child(
                Button::new(
                    SharedString::from(format!("application-delete-{id}")),
                    t("settings:applications.delete"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Outlined,
                        color: Color::Danger.into(),
                        disabled: busy,
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    delete_state.update(cx, |state, cx| {
                        state.confirm_delete = Some(delete_application.clone());
                        cx.notify();
                    });
                }),
            ),
        )
        .into_any_element()
}

pub fn user_applications_settings(
    rest: &RestClient,
    toast: ToastHandler,
    settings: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rest = rest.clone();
    let state = window.use_keyed_state("applications-state", cx, move |_window, cx| {
        ApplicationsState::new(rest, toast, cx)
    });
    let snapshot = state.read(cx);
    let applications = query_client::data::<Vec<Application>>(&applications_key(), cx)
        .cloned()
        .or_else(|| {
            query_client::state(&applications_key(), cx)
                .is_error()
                .then(Vec::new)
        });
    let new_name_input = snapshot.new_name.clone();
    let creating = snapshot.creating;
    let confirm_delete = snapshot.confirm_delete.clone();
    let delete_pending = snapshot.delete_pending;
    let count = applications.as_ref().map_or(0, Vec::len);
    let at_limit = count >= MAX_APPLICATIONS_PER_USER;
    let new_name = new_name_input.read(cx).text().to_owned();
    let can_create = !at_limit && !creating && application_name_valid(&new_name);
    let muted = cx.theme().typography.colors.muted;

    let enter_state = state.clone();
    let create_state = state.clone();
    let create_row = div()
        .flex()
        .flex_row()
        .items_end()
        .gap(theme_spacing(1.25))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.key != "enter" {
                return;
            }
            let ready = application_name_valid(enter_state.read(cx).new_name.read(cx).text());
            if ready {
                enter_state.update(cx, |state, cx| state.create(window, cx));
            }
        })
        .child(input_with_label(
            InputWithLabelProps {
                id: "application-new-name".into(),
                label: t("settings:applications.create").into(),
                description: Some(t("settings:applications.createDescription").into()),
                required: false,
                api_error: None,
                disabled: at_limit,
                end_decorator: None,
            },
            &new_name_input,
            window,
            cx,
        ))
        .child(
            Button::new(
                "application-create",
                t("settings:applications.create"),
                ButtonProps {
                    color: Color::Success.into(),
                    disabled: !can_create,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, window, cx| {
                create_state.update(cx, |state, cx| state.create(window, cx));
            }),
        );

    let section = settings_section_described(
        "",
        Some(&t("settings:applications.intro")),
        vec![
            create_row.into_any_element(),
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(SharedString::from(t_args(
                    "settings:applications.limit",
                    &[("count", &count), ("max", &MAX_APPLICATIONS_PER_USER)],
                )))
                .into_any_element(),
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t("settings:applications.applicationIdDescription"))
                .into_any_element(),
        ],
        cx,
    )
    .into_any_element();

    let body: Vec<AnyElement> = match applications {
        None => vec![
            list_skeleton(
                "applications-skeleton",
                mutualzz_i18n::t("chat:loading"),
                SKELETON_COUNT,
                ListRowSkeletonProps {
                    leading: ListRowSkeletonLeading::Icon,
                    ..ListRowSkeletonProps::default()
                },
                cx,
            )
            .into_any_element(),
        ],
        Some(applications) if applications.is_empty() => vec![
            div()
                .text_center()
                .text_color(muted)
                .py(px(EMPTY_PADDING_Y))
                .child(t("settings:applications.empty"))
                .into_any_element(),
        ],
        Some(applications) => applications
            .into_iter()
            .map(|application| application_card(&state, application, settings, window, cx))
            .collect(),
    };

    let confirm_modal = confirm_delete.map(|application| {
        let close_state = state.clone();
        let confirm_state = state.clone();
        delete_application_confirm(
            DeleteApplicationConfirmProps {
                name: application.name.into(),
                pending: delete_pending,
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.confirm_delete = None;
                        cx.notify();
                    });
                }),
                on_confirm: Rc::new(move |_window, cx| {
                    confirm_state.update(cx, |state, cx| state.delete(cx));
                }),
            },
            window,
            cx,
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(section)
        .children(body)
        .children(confirm_modal)
        .into_any_element()
}
