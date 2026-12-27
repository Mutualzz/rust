use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use mutualzz_client::forums::ForumReactionValue;
use mutualzz_client::guide_draft::{
    GuideResourceDraft, GuideTodoDraft, guide_resource_channels, guide_todo_channels,
    guide_welcome_author_ids, is_resource_complete, is_todo_complete,
};
use mutualzz_client::space_guide::{
    SPACE_GUIDE_RESOURCE_DESCRIPTION_MAX_LENGTH, SPACE_GUIDE_RESOURCE_TITLE_MAX_LENGTH,
    SPACE_GUIDE_TODO_ACTION_CHAT, SPACE_GUIDE_TODO_ACTION_VIEW, SPACE_GUIDE_TODO_TITLE_MAX_LENGTH,
    SPACE_GUIDE_WELCOME_MAX_LENGTH, SPACE_GUIDE_WELCOME_MENTION,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::EXPRESSION_TYPE_EMOJI;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, Modal,
    Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::super::onboarding_answer_modal::modal_field;
use crate::components::button;
use crate::components::channel::channel_name::channel_name_option_content;
use crate::components::forum::forum_emoji_picker::{ForumEmojiPickerProps, forum_emoji_picker};
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::components::space_guide::guide_welcome_card::welcome_author;
use crate::components::space_settings::profile::space_image_field::{
    ImageDraft, SpaceImageFieldProps, space_image_field,
};
use crate::components::user::user_avatar::{
    AvatarCosmetics, user_avatar_with_cosmetics_without_menu,
};

const MODAL_WIDTH: f32 = 480.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const NO_CHANNEL: &str = "__none__";
const NO_AUTHOR: &str = "__none__";
const AUTHOR_AVATAR_SIZE: f32 = 20.0;
const RESOURCE_IMAGE_HEIGHT: f32 = 200.0;

pub enum GuideModalEvent {
    SaveWelcome {
        author_id: Option<String>,
        message: String,
    },
    SaveTodo(Box<GuideTodoDraft>),
    DeleteTodo(String),
    SaveResource(Box<GuideResourceDraft>),
    DeleteResource(String),
    Close,
}

enum GuideModalKind {
    Welcome {
        author_id: Option<String>,
        message: Entity<InputState>,
    },
    Todo {
        todo: GuideTodoDraft,
        title: Entity<InputState>,
    },
    Resource {
        resource: GuideResourceDraft,
        title: Entity<InputState>,
        description: Entity<InputState>,
    },
}

pub struct GuideItemModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    is_new: bool,
    kind: GuideModalKind,
    pending_focus: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GuideModalEvent> for GuideItemModal {}

fn text_input(
    max_length: usize,
    placeholder: Option<String>,
    multiline: bool,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let input = cx.new(|cx| {
        let state = InputState::new(cx).with_max_length(max_length);
        let state = if multiline {
            state.with_multiline(1, None)
        } else {
            state
        };
        match placeholder {
            Some(placeholder) => state.with_placeholder(placeholder),
            None => state,
        }
    });
    let value = value.to_owned();
    input.update(cx, |input, cx| input.set_content(value, window, cx));
    input
}

impl GuideItemModal {
    pub fn welcome(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        author_id: Option<String>,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message_input = text_input(
            SPACE_GUIDE_WELCOME_MAX_LENGTH,
            Some(t_args(
                "space:guide.settings.welcomePlaceholder",
                &[("mention", &SPACE_GUIDE_WELCOME_MENTION)],
            )),
            true,
            message,
            window,
            cx,
        );
        let subscriptions = vec![cx.subscribe(
            &message_input,
            |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
        )];
        let pending_focus = Some(message_input.read(cx).focus_handle(cx));
        Self {
            rest,
            client_state,
            space_id,
            is_new: true,
            kind: GuideModalKind::Welcome {
                author_id,
                message: message_input,
            },
            pending_focus,
            _subscriptions: subscriptions,
        }
    }

    pub fn todo(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        todo: GuideTodoDraft,
        is_new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = text_input(
            SPACE_GUIDE_TODO_TITLE_MAX_LENGTH,
            Some(t("space:guide.settings.todoTitlePlaceholder")),
            false,
            &todo.title,
            window,
            cx,
        );
        let subscriptions =
            vec![
                cx.subscribe(&title, |modal, input, _event: &InputStateEvent, cx| {
                    let text = input.read(cx).text().to_owned();
                    if let GuideModalKind::Todo { todo, .. } = &mut modal.kind {
                        todo.title = text;
                    }
                    cx.notify();
                }),
            ];
        Self {
            rest,
            client_state,
            space_id,
            is_new,
            kind: GuideModalKind::Todo { todo, title },
            pending_focus: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn resource(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        resource: GuideResourceDraft,
        is_new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = text_input(
            SPACE_GUIDE_RESOURCE_TITLE_MAX_LENGTH,
            Some(t("space:guide.settings.resourceTitlePlaceholder")),
            false,
            &resource.title,
            window,
            cx,
        );
        let description = text_input(
            SPACE_GUIDE_RESOURCE_DESCRIPTION_MAX_LENGTH,
            None,
            true,
            &resource.description,
            window,
            cx,
        );
        let subscriptions = vec![
            cx.subscribe(&title, |modal, input, _event: &InputStateEvent, cx| {
                let text = input.read(cx).text().to_owned();
                if let GuideModalKind::Resource { resource, .. } = &mut modal.kind {
                    resource.title = text;
                }
                cx.notify();
            }),
            cx.subscribe(
                &description,
                |modal, input, _event: &InputStateEvent, cx| {
                    let text = input.read(cx).text().to_owned();
                    if let GuideModalKind::Resource { resource, .. } = &mut modal.kind {
                        resource.description = text;
                    }
                    cx.notify();
                },
            ),
        ];
        Self {
            rest,
            client_state,
            space_id,
            is_new,
            kind: GuideModalKind::Resource {
                resource,
                title,
                description,
            },
            pending_focus: None,
            _subscriptions: subscriptions,
        }
    }

    fn update_todo(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut GuideTodoDraft)) {
        if let GuideModalKind::Todo { todo, .. } = &mut self.kind {
            change(todo);
            cx.notify();
        }
    }

    fn update_resource(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut GuideResourceDraft),
    ) {
        if let GuideModalKind::Resource { resource, .. } = &mut self.kind {
            change(resource);
            cx.notify();
        }
    }

    fn set_author(&mut self, author_id: Option<String>, cx: &mut Context<Self>) {
        if let GuideModalKind::Welcome {
            author_id: current, ..
        } = &mut self.kind
        {
            *current = author_id;
            cx.notify();
        }
    }

    fn channel_valid(&self, channel_id: Option<&str>, cx: &App) -> bool {
        let Some(channel_id) = channel_id else {
            return false;
        };
        let state = self.client_state.read(cx);
        let channels = match &self.kind {
            GuideModalKind::Todo { todo, .. } => {
                guide_todo_channels(state, &self.space_id, todo.action)
            }
            GuideModalKind::Resource { .. } => guide_resource_channels(state, &self.space_id),
            GuideModalKind::Welcome { .. } => return false,
        };
        channels.iter().any(|channel| channel.id == channel_id)
    }

    fn complete(&self, cx: &App) -> bool {
        match &self.kind {
            GuideModalKind::Welcome { author_id, message } => {
                author_id.is_some() && !message.read(cx).text().trim().is_empty()
            }
            GuideModalKind::Todo { todo, .. } => {
                is_todo_complete(todo) && self.channel_valid(todo.channel_id.as_deref(), cx)
            }
            GuideModalKind::Resource { resource, .. } => {
                is_resource_complete(resource)
                    && self.channel_valid(resource.channel_id.as_deref(), cx)
            }
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !self.complete(cx) {
            return;
        }
        let event = match &self.kind {
            GuideModalKind::Welcome { author_id, message } => GuideModalEvent::SaveWelcome {
                author_id: author_id.clone(),
                message: message.read(cx).text().to_owned(),
            },
            GuideModalKind::Todo { todo, .. } => GuideModalEvent::SaveTodo(Box::new(todo.clone())),
            GuideModalKind::Resource { resource, .. } => {
                GuideModalEvent::SaveResource(Box::new(resource.clone()))
            }
        };
        cx.emit(event);
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        let event = match &self.kind {
            GuideModalKind::Welcome { .. } => return,
            GuideModalKind::Todo { todo, .. } => GuideModalEvent::DeleteTodo(todo.key.clone()),
            GuideModalKind::Resource { resource, .. } => {
                GuideModalEvent::DeleteResource(resource.key.clone())
            }
        };
        cx.emit(event);
    }

    fn channel_select(
        &self,
        id: &'static str,
        channel_ids: Vec<(String, String)>,
        value: Option<String>,
        on_change: impl Fn(&mut Self, Option<String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = t("space:guide.settings.channel");
        let mut options = vec![SelectOption {
            value: NO_CHANNEL.into(),
            label: t("space:guide.settings.pickChannel").into(),
            variant: None,
            content: None,
        }];
        options.extend(
            channel_ids
                .into_iter()
                .map(|(channel_id, name)| SelectOption {
                    value: channel_id.clone().into(),
                    label: format!("#{name}").into(),
                    variant: None,
                    content: Some(channel_name_option_content(
                        format!("{id}-{channel_id}"),
                        name,
                        true,
                    )),
                }),
        );
        let modal = cx.weak_entity();
        let on_change = Rc::new(on_change);
        Select::new(
            id,
            SelectProps {
                color: Color::Neutral.into(),
                ..SelectProps::default()
            },
            options,
            Some(SharedString::from(
                value.unwrap_or_else(|| NO_CHANNEL.to_owned()),
            )),
        )
        .aria_label(label)
        .on_change(move |selected, _window, cx| {
            let channel_id = (selected.as_ref() != NO_CHANNEL).then(|| selected.to_string());
            let on_change = on_change.clone();
            let _ = modal.update(cx, |modal, cx| on_change(modal, channel_id, cx));
        })
        .into_any_element()
    }

    fn emoji_picker(
        &self,
        todo: &GuideTodoDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let space_id = self.space_id.clone();
        let modal = cx.weak_entity();
        forum_emoji_picker(
            ForumEmojiPickerProps {
                id: "guide-todo-emoji".into(),
                value: Some(ForumReactionValue {
                    emoji_id: todo.emoji_id.clone(),
                    emoji_name: todo.emoji_unicode.clone(),
                }),
                label: t("space:guide.settings.emoji"),
                custom_emoji_filter: Rc::new(move |expression, _state| {
                    expression.expression_type == EXPRESSION_TYPE_EMOJI
                        && expression.space_id.as_deref() == Some(space_id.as_str())
                }),
                client_state: self.client_state.clone(),
                rest: self.rest.clone(),
                on_change: Rc::new(move |value, _window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.update_todo(cx, |todo| {
                            todo.emoji_unicode = if value.emoji_id.is_some() {
                                None
                            } else {
                                value.emoji_name.clone()
                            };
                            todo.emoji_id = value.emoji_id;
                        });
                    });
                }),
            },
            window,
            cx,
        )
    }

    fn welcome_fields(
        &self,
        author_id: Option<String>,
        message: Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (authors, rest) = {
            let state = self.client_state.read(cx);
            (
                guide_welcome_author_ids(state, &self.space_id)
                    .into_iter()
                    .filter_map(|user_id| welcome_author(state, &self.space_id, &user_id))
                    .collect::<Vec<_>>(),
                self.rest.clone(),
            )
        };
        let mut options = vec![SelectOption {
            value: NO_AUTHOR.into(),
            label: t("space:guide.settings.pickAuthor").into(),
            variant: None,
            content: None,
        }];
        options.extend(authors.into_iter().map(|author| {
            let name = author.display_name.clone();
            let rest = rest.clone();
            SelectOption {
                value: author.user.id.clone().into(),
                label: name.clone().into(),
                variant: None,
                content: Some(Rc::new(move |_window: &mut Window, cx: &mut App| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .child(user_avatar_with_cosmetics_without_menu(
                            Some(&author.user),
                            &rest,
                            AUTHOR_AVATAR_SIZE,
                            false,
                            AvatarCosmetics {
                                member: author.cosmetics.as_ref(),
                                member_avatar: author.member_avatar.as_deref(),
                                ..AvatarCosmetics::default()
                            },
                            cx,
                        ))
                        .child(name.clone())
                        .into_any_element()
                })),
            }
        }));
        let modal = cx.weak_entity();
        let author_label = t("space:guide.settings.welcomeAuthor");
        let author_select = Select::new(
            "guide-welcome-author",
            SelectProps {
                color: Color::Neutral.into(),
                ..SelectProps::default()
            },
            options,
            Some(SharedString::from(
                author_id.unwrap_or_else(|| NO_AUTHOR.to_owned()),
            )),
        )
        .aria_label(author_label.clone())
        .on_change(move |selected, _window, cx| {
            let author_id = (selected.as_ref() != NO_AUTHOR).then(|| selected.to_string());
            let _ = modal.update(cx, |modal, cx| modal.set_author(author_id, cx));
        })
        .into_any_element();
        let length = message.read(cx).text().chars().count();
        let muted = cx.theme().typography.colors.muted;
        vec![
            modal_field(author_label, None, author_select, cx),
            modal_field(
                t("space:guide.settings.welcomeMessage"),
                Some(t_args(
                    "space:guide.settings.welcomeDescription",
                    &[("mention", &SPACE_GUIDE_WELCOME_MENTION)],
                )),
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(Textarea::new(
                        "guide-welcome-message",
                        &message,
                        TextareaProps::default(),
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(format!("{length}/{SPACE_GUIDE_WELCOME_MAX_LENGTH}")),
                    )
                    .into_any_element(),
                cx,
            ),
        ]
    }

    fn todo_fields(
        &self,
        todo: GuideTodoDraft,
        title: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let channels: Vec<(String, String)> = {
            let state = self.client_state.read(cx);
            guide_todo_channels(state, &self.space_id, todo.action)
                .into_iter()
                .map(|channel| (channel.id.clone(), channel.name.clone().unwrap_or_default()))
                .collect()
        };
        let channel_valid = self.channel_valid(todo.channel_id.as_deref(), cx);
        let action_label = t("space:guide.settings.todoAction");
        let modal = cx.weak_entity();
        let action_select = Select::new(
            "guide-todo-action",
            SelectProps {
                color: Color::Neutral.into(),
                ..SelectProps::default()
            },
            vec![
                SelectOption {
                    value: SPACE_GUIDE_TODO_ACTION_VIEW.to_string().into(),
                    label: t("space:guide.settings.actionView").into(),
                    variant: None,
                    content: None,
                },
                SelectOption {
                    value: SPACE_GUIDE_TODO_ACTION_CHAT.to_string().into(),
                    label: t("space:guide.settings.actionChat").into(),
                    variant: None,
                    content: None,
                },
            ],
            Some(todo.action.to_string().into()),
        )
        .aria_label(action_label.clone())
        .on_change(move |value, _window, cx| {
            let Ok(action) = value.parse::<u8>() else {
                return;
            };
            let _ = modal.update(cx, |modal, cx| {
                modal.update_todo(cx, |todo| todo.action = action)
            });
        })
        .into_any_element();
        let channel_select = self.channel_select(
            "guide-todo-channel",
            channels,
            channel_valid.then(|| todo.channel_id.clone()).flatten(),
            |modal, channel_id, cx| modal.update_todo(cx, |todo| todo.channel_id = channel_id),
            cx,
        );
        let emoji = self.emoji_picker(&todo, window, cx);
        vec![
            modal_field(action_label, None, action_select, cx),
            modal_field(
                t("space:guide.settings.channel"),
                Some(if todo.action == SPACE_GUIDE_TODO_ACTION_CHAT {
                    t("space:guide.settings.chatChannelHint")
                } else {
                    t("space:guide.settings.viewChannelHint")
                }),
                channel_select,
                cx,
            ),
            modal_field(
                t("space:guide.settings.todoTitle"),
                None,
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(emoji)
                    .child(div().flex_1().min_w_0().child(Input::new(
                        "guide-todo-title",
                        &title,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )))
                    .into_any_element(),
                cx,
            ),
        ]
    }

    fn resource_fields(
        &self,
        resource: GuideResourceDraft,
        title: Entity<InputState>,
        description: Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let channels: Vec<(String, String)> = {
            let state = self.client_state.read(cx);
            guide_resource_channels(state, &self.space_id)
                .into_iter()
                .map(|channel| (channel.id.clone(), channel.name.clone().unwrap_or_default()))
                .collect()
        };
        let channel_valid = self.channel_valid(resource.channel_id.as_deref(), cx);
        let channel_select = self.channel_select(
            "guide-resource-channel",
            channels,
            channel_valid.then(|| resource.channel_id.clone()).flatten(),
            |modal, channel_id, cx| {
                modal.update_resource(cx, |resource| resource.channel_id = channel_id)
            },
            cx,
        );
        let current_url = resource
            .image
            .as_deref()
            .and_then(|hash| self.rest.space_guide_resource_url(&self.space_id, hash));
        let modal = cx.weak_entity();
        let image = space_image_field(
            SpaceImageFieldProps {
                id_prefix: "guide-resource-image".into(),
                current_url,
                draft: ImageDraft {
                    path: resource.file.clone(),
                    remove: false,
                },
                disabled: false,
                width: None,
                height: RESOURCE_IMAGE_HEIGHT,
                fallback_color: None,
                on_change: Rc::new(move |draft, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.update_resource(cx, |resource| {
                            if draft.remove {
                                resource.file = None;
                                resource.image = None;
                            } else {
                                resource.file = draft.path;
                            }
                        })
                    });
                }),
            },
            cx,
        );
        vec![
            modal_field(
                t("space:guide.settings.channel"),
                Some(t("space:guide.settings.resourceChannelHint")),
                channel_select,
                cx,
            ),
            modal_field(
                t("space:guide.settings.resourceTitle"),
                None,
                Input::new(
                    "guide-resource-title",
                    &title,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                cx,
            ),
            modal_field(
                t("space:guide.settings.resourceDescription"),
                None,
                Textarea::new(
                    "guide-resource-description",
                    &description,
                    TextareaProps::default(),
                )
                .into_any_element(),
                cx,
            ),
            modal_field(
                t("space:guide.settings.resourceImage"),
                Some(t("space:guide.settings.resourceImageHint")),
                image,
                cx,
            ),
        ]
    }
}

impl Render for GuideItemModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(focus) = self.pending_focus.take() {
            window.on_next_frame(move |window, cx| window.focus(&focus, cx));
        }
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) * MODAL_MAX_WIDTH_FRACTION).min(MODAL_WIDTH);
        let max_height = f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION;
        let complete = self.complete(cx);
        let (title, fields) = match &self.kind {
            GuideModalKind::Welcome { author_id, message } => (
                t("space:guide.settings.editWelcome"),
                self.welcome_fields(author_id.clone(), message.clone(), cx),
            ),
            GuideModalKind::Todo { todo, title } => (
                if self.is_new {
                    t("space:guide.settings.addTodo")
                } else {
                    t("space:guide.settings.editTodo")
                },
                self.todo_fields(todo.clone(), title.clone(), window, cx),
            ),
            GuideModalKind::Resource {
                resource,
                title,
                description,
            } => (
                if self.is_new {
                    t("space:guide.settings.addResource")
                } else {
                    t("space:guide.settings.editResource")
                },
                self.resource_fields(resource.clone(), title.clone(), description.clone(), cx),
            ),
        };
        let delete = (!self.is_new).then(|| {
            Button::new(
                "guide-item-delete",
                t("common:delete"),
                ButtonProps {
                    color: Color::Danger.into(),
                    variant: Variant::Plain,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(|modal, _event, _window, cx| modal.delete(cx)))
        });
        let card = modal_card(false, window, cx)
            .id("guide-item-card")
            .w(px(width))
            .max_h(px(max_height))
            .overflow_y_scroll()
            .justify_start()
            .gap(theme_spacing(4.0))
            .child(modal_title(title, None))
            .children(fields)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .children(delete)
                    .child(div().flex_1())
                    .child(
                        Button::new(
                            "guide-item-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |_modal, _event, _window, cx| cx.emit(GuideModalEvent::Close),
                        )),
                    )
                    .child(
                        Button::new(
                            "guide-item-save",
                            t("common:save"),
                            ButtonProps {
                                color: Color::Primary.into(),
                                disabled: !complete,
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.save(cx))),
                    ),
            );
        let close = cx.weak_entity();
        Modal::new(
            "guide-item-modal",
            Rc::new(move |_window, cx| {
                let _ = close.update(cx, |_modal, cx| cx.emit(GuideModalEvent::Close));
            }),
            card,
        )
        .show_close_button(false)
    }
}
