use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, Hsla, SharedString, Subscription,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::guide_draft::{
    GuideDraft, GuideResourceDraft, GuideTodoDraft, empty_resource, empty_todo,
    guide_resource_channels, is_welcome_ready, resource_image_files, same_guide_draft,
    to_guide_body, to_guide_draft,
};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_guide::{
    SPACE_GUIDE_MAX_RESOURCES, SPACE_GUIDE_MAX_TODOS, SPACE_GUIDE_STALE_SECS, SpaceGuide,
    space_guide_query_key,
};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{Channel, Space};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, CircularProgress, CircularProgressProps, IconButton,
    IconButtonProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, parse_css_color, theme_spacing, with_alpha,
};

use super::guide_item_modals::{GuideItemModal, GuideModalEvent};
use super::guide_preview::{GUIDE_PREVIEW_WIDTH, GuidePreviewProps, PreviewView, guide_preview};
use crate::components::button;
use crate::components::channel::channel_icon::channel_entity_icon;
use crate::components::channel::channel_name::{
    ChannelNameInTextLook, ChannelNameLook, channel_name, channel_name_in_text,
};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::components::settings::state::{SettingsState, register_draft};
use crate::components::settings::sticky_top::sticky_column;
use crate::components::settings::types::SettingsDraft;
use crate::components::space::space_banner::url_resource;
use crate::components::space_guide::guide_welcome_card::{
    GuideWelcomeCardProps, guide_welcome_card, welcome_author, welcome_viewer_name,
};
use crate::components::space_settings::onboarding::dashed_add_button::dashed_add_button;
use crate::components::space_settings::onboarding::onboarding_checklists::{
    back_button, muted_divider,
};
use crate::components::space_settings::profile::space_image_field::{
    ImageDraft, SpaceImageFieldProps, read_image_change, read_image_file, space_image_field,
};
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_toggle_row_with,
};
use crate::stores::query_client;

const ITEM_ICON_SIZE: f32 = 40.0;
const ITEM_ICON_ALPHA: u8 = 12;
const ITEM_RADIUS: f32 = 10.0;
const ITEM_BACKGROUND_ALPHA: u8 = 6;
const ITEM_OUTLINE_ALPHA: u8 = 20;
const CHANNEL_ICON_SIZE: f32 = 18.0;
const TODO_EMOJI_SIZE: f32 = 20.0;
const BANNER_PREVIEW_HEIGHT: f32 = 120.0;

pub enum GuideSettingsEvent {
    Back,
}

struct OpenModal {
    modal: Entity<GuideItemModal>,
    _subscription: Subscription,
}

pub struct SpaceGuideSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    settings: Entity<SettingsState>,
    space_id: String,
    draft: Option<GuideDraft>,
    banner: ImageDraft,
    dismissed_recommendations: bool,
    saving: bool,
    view: PreviewView,
    modal: Option<OpenModal>,
}

impl EventEmitter<GuideSettingsEvent> for SpaceGuideSettings {}

enum ModalTarget {
    Welcome,
    Todo(GuideTodoDraft, bool),
    Resource(GuideResourceDraft, bool),
}

struct ItemCardProps {
    leading: Option<AnyElement>,
    title: AnyElement,
    subtitle: Option<AnyElement>,
    trailing: Option<AnyElement>,
    outlined: bool,
}

fn item_card(props: ItemCardProps, cx: &App) -> AnyElement {
    let neutral = cx.theme().colors.neutral;
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(3.0))
        .px(theme_spacing(3.0))
        .py(theme_spacing(2.5))
        .rounded(px(ITEM_RADIUS))
        .border_1()
        .map(|card| {
            if props.outlined {
                card.border_color(with_alpha(neutral, ITEM_OUTLINE_ALPHA))
            } else {
                card.border_color(gpui::transparent_black())
                    .bg(with_alpha(neutral, ITEM_BACKGROUND_ALPHA))
            }
        })
        .children(props.leading)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(props.title),
                )
                .children(props.subtitle.map(|subtitle| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(subtitle)
                })),
        )
        .children(props.trailing)
        .into_any_element()
}

fn item_icon(child: AnyElement, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(ITEM_ICON_SIZE))
        .rounded_full()
        .bg(with_alpha(cx.theme().colors.neutral, ITEM_ICON_ALPHA))
        .child(child)
        .into_any_element()
}

fn section_header(title: String, description: String, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::H6)
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .child(description),
        )
        .into_any_element()
}

fn error_message(error: &anyhow::Error) -> String {
    rest_error(error)
        .and_then(|rest_error| {
            rest_error
                .errors
                .first()
                .map(|field_error| field_error.message.clone())
                .or_else(|| Some(rest_error.message.clone()))
        })
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| t("space:profile.genericError"))
}

impl SpaceGuideSettings {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        settings: Entity<SettingsState>,
        space_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_space_id = space_id.clone();
        query_client::ensure(
            &space_guide_query_key(&space_id),
            Self::query_options(),
            move || {
                let rest = fetch_rest.clone();
                let space_id = fetch_space_id.clone();
                async move { rest.space_guide(&space_id).await }
            },
            cx,
        );
        Self {
            rest,
            client_state,
            settings,
            space_id,
            draft: None,
            banner: ImageDraft::default(),
            dismissed_recommendations: false,
            saving: false,
            view: PreviewView::Joiner,
            modal: None,
        }
    }

    fn query_options() -> QueryOptions {
        QueryOptions::stale_after(Duration::from_secs(SPACE_GUIDE_STALE_SECS))
    }

    fn saved<'app>(&self, cx: &'app App) -> Option<&'app SpaceGuide> {
        query_client::data::<SpaceGuide>(&space_guide_query_key(&self.space_id), cx)
    }

    fn baseline(&self, cx: &App) -> Option<GuideDraft> {
        self.saved(cx).map(to_guide_draft)
    }

    fn space(&self, cx: &App) -> Option<Space> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .cloned()
    }

    fn update_draft(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut GuideDraft)) {
        if let Some(draft) = self.draft.as_mut() {
            change(draft);
            cx.notify();
        }
    }

    fn guide_dirty(&self, cx: &App) -> bool {
        match (self.draft.as_ref(), self.baseline(cx)) {
            (Some(draft), Some(baseline)) => !same_guide_draft(draft, &baseline),
            _ => false,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        if draft.enabled && !is_welcome_ready(&draft) {
            crate::components::toast::show_error(t("space:guide.settings.welcomeRequired"), cx);
            return;
        }
        let guide_dirty = self.guide_dirty(cx);
        let banner_change = self.banner.change();
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let body = to_guide_body(&draft);
        let images = resource_image_files(&draft);
        let task = Tokio::spawn_result(cx, async move {
            let saved_guide = if guide_dirty {
                let files = images
                    .iter()
                    .map(|(index, path)| read_image_file(path).map(|file| (*index, file)))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                Some(rest.put_space_guide(&space_id, &body, files).await?)
            } else {
                None
            };
            let saved_space = match banner_change {
                Some(change) => Some(
                    rest.update_space_guide_banner(&space_id, read_image_change(Some(change))?)
                        .await?,
                ),
                None => None,
            };
            anyhow::Ok((saved_guide, saved_space))
        });
        cx.spawn(async move |settings, cx| {
            let result = task.await;
            let _ = settings.update(cx, |settings, cx| {
                settings.saving = false;
                match result {
                    Ok((saved_guide, saved_space)) => {
                        if let Some(saved_guide) = saved_guide {
                            settings.draft = Some(to_guide_draft(&saved_guide));
                            query_client::set_data(
                                &space_guide_query_key(&settings.space_id),
                                saved_guide,
                                Self::query_options(),
                                cx,
                            );
                        }
                        if let Some(saved_space) = saved_space {
                            settings.client_state.update(cx, |state, cx| {
                                state.update_space(saved_space);
                                cx.notify();
                            });
                            settings.banner = ImageDraft::default();
                        }
                        crate::components::toast::show_success(
                            t("space:profile.updatedSuccess"),
                            cx,
                        );
                    }
                    Err(error) => {
                        crate::components::toast::show_error(error_message(&error), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn reset_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(baseline) = self.baseline(cx) {
            self.draft = Some(baseline);
        }
        self.banner = ImageDraft::default();
        cx.notify();
    }

    fn open_modal(&mut self, target: ModalTarget, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.as_ref() else {
            return;
        };
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let modal = match target {
            ModalTarget::Welcome => {
                let author_id = draft.welcome_author_id.clone();
                let message = draft.welcome_message.clone();
                cx.new(|cx| {
                    GuideItemModal::welcome(
                        rest,
                        client_state,
                        space_id,
                        author_id,
                        &message,
                        window,
                        cx,
                    )
                })
            }
            ModalTarget::Todo(todo, is_new) => cx.new(|cx| {
                GuideItemModal::todo(rest, client_state, space_id, todo, is_new, window, cx)
            }),
            ModalTarget::Resource(resource, is_new) => cx.new(|cx| {
                GuideItemModal::resource(rest, client_state, space_id, resource, is_new, window, cx)
            }),
        };
        let subscription = cx.subscribe(&modal, |settings, _modal, event: &GuideModalEvent, cx| {
            settings.modal = None;
            match event {
                GuideModalEvent::SaveWelcome { author_id, message } => {
                    let author_id = author_id.clone();
                    let message = message.clone();
                    settings.update_draft(cx, |draft| {
                        draft.welcome_author_id = author_id;
                        draft.welcome_message = message;
                    });
                }
                GuideModalEvent::SaveTodo(saved) => {
                    let saved = (**saved).clone();
                    settings.update_draft(cx, |draft| {
                        match draft.todos.iter_mut().find(|todo| todo.key == saved.key) {
                            Some(existing) => *existing = saved,
                            None => draft.todos.push(saved),
                        }
                    });
                }
                GuideModalEvent::DeleteTodo(key) => {
                    let key = key.clone();
                    settings.update_draft(cx, |draft| draft.todos.retain(|todo| todo.key != key));
                }
                GuideModalEvent::SaveResource(saved) => {
                    let saved = (**saved).clone();
                    settings.update_draft(cx, |draft| {
                        match draft
                            .resources
                            .iter_mut()
                            .find(|resource| resource.key == saved.key)
                        {
                            Some(existing) => *existing = saved,
                            None => draft.resources.push(saved),
                        }
                    });
                }
                GuideModalEvent::DeleteResource(key) => {
                    let key = key.clone();
                    settings.update_draft(cx, |draft| {
                        draft.resources.retain(|resource| resource.key != key)
                    });
                }
                GuideModalEvent::Close => {}
            }
            cx.notify();
        });
        self.modal = Some(OpenModal {
            modal,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn modal_action(
        &self,
        target: impl Fn() -> ModalTarget + 'static,
        cx: &mut Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let settings = cx.weak_entity();
        move |window, cx| {
            let target = target();
            let _ = settings.update(cx, |settings, cx| settings.open_modal(target, window, cx));
        }
    }

    fn edit_button(
        &self,
        id: SharedString,
        label: String,
        target: impl Fn() -> ModalTarget + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let action = self.modal_action(target, cx);
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            crate::components::tooltip::props(label.clone()),
        )
        .child(
            IconButton::new(
                id,
                Icon::new(IconName::PencilSimple).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Solid,
                    color: Color::Primary.into(),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(label)
            .on_click(move |_event, window, cx| action(window, cx)),
        )
        .into_any_element()
    }

    fn channel_of(&self, channel_id: Option<&str>, cx: &App) -> Option<Channel> {
        channel_id.and_then(|channel_id| {
            self.client_state
                .read(cx)
                .channels
                .get(channel_id)
                .filter(|channel| channel.space_id.as_deref() == Some(self.space_id.as_str()))
                .cloned()
        })
    }

    fn in_channel(
        &self,
        key: &str,
        channel_id: Option<&str>,
        muted: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(channel) = self.channel_of(channel_id, cx) else {
            return div()
                .child(t("space:guide.settings.channelMissing"))
                .into_any_element();
        };
        let in_channel = t("space:guide.settings.inChannel");
        channel_name_in_text(
            key,
            move |name| format!("{in_channel} #{name}"),
            channel.name.as_deref().unwrap_or_default(),
            ChannelNameInTextLook {
                level: Some(TypographyLevel::BodyXs),
                text_color: muted,
                bold: false,
            },
            window,
            cx,
        )
    }

    fn channel_icon(&self, channel_id: Option<&str>, cx: &App) -> AnyElement {
        self.channel_of(channel_id, cx)
            .and_then(|channel| channel_entity_icon(&channel, CHANNEL_ICON_SIZE, cx))
            .unwrap_or_else(|| {
                Icon::new(IconName::Hash)
                    .size(px(CHANNEL_ICON_SIZE))
                    .into_any_element()
            })
    }

    fn welcome_section(&self, draft: &GuideDraft, cx: &mut Context<Self>) -> AnyElement {
        let body = if draft.welcome_message.trim().is_empty() {
            let action = self.modal_action(|| ModalTarget::Welcome, cx);
            dashed_add_button(
                "guide-add-welcome",
                t("space:guide.settings.addWelcome"),
                false,
                action,
                cx,
            )
            .into_any_element()
        } else {
            let (author, viewer_name) = {
                let state = self.client_state.read(cx);
                (
                    draft
                        .welcome_author_id
                        .as_deref()
                        .and_then(|author_id| welcome_author(state, &self.space_id, author_id)),
                    welcome_viewer_name(state, &self.space_id),
                )
            };
            let trailing = self.edit_button(
                "guide-edit-welcome".into(),
                t("space:guide.settings.editWelcome"),
                || ModalTarget::Welcome,
                cx,
            );
            guide_welcome_card(
                GuideWelcomeCardProps {
                    author,
                    viewer_name,
                    message: draft.welcome_message.clone(),
                    compact: false,
                    trailing: Some(trailing),
                },
                &self.rest,
                cx,
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(section_header(
                t("space:guide.settings.welcomeTitle"),
                t("space:guide.settings.welcomeSignDescription"),
                cx,
            ))
            .child(body)
            .into_any_element()
    }

    fn todos_section(
        &self,
        draft: &GuideDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let muted = cx.theme().typography.colors.muted;
        let bad_example = item_card(
            ItemCardProps {
                leading: Some(item_icon(
                    div()
                        .flex()
                        .text_color(danger)
                        .child(
                            Icon::new(IconName::X)
                                .weight(Weight::Bold)
                                .size(px(CHANNEL_ICON_SIZE)),
                        )
                        .into_any_element(),
                    cx,
                )),
                title: div()
                    .child(t("space:guide.settings.badExampleTitle"))
                    .into_any_element(),
                subtitle: Some(
                    div()
                        .child(t("space:guide.settings.badExampleChannel"))
                        .into_any_element(),
                ),
                trailing: None,
                outlined: true,
            },
            cx,
        );
        let mut rows: Vec<AnyElement> = Vec::new();
        for todo in &draft.todos {
            let emoji = (todo.emoji_id.is_some() || todo.emoji_unicode.is_some())
                .then(|| {
                    forum_tag_emoji(
                        todo.emoji_id.as_deref(),
                        todo.emoji_unicode.as_deref(),
                        TODO_EMOJI_SIZE,
                        self.client_state.read(cx),
                        &self.rest,
                    )
                })
                .flatten();
            let leading =
                emoji.unwrap_or_else(|| self.channel_icon(todo.channel_id.as_deref(), cx));
            let subtitle = self.in_channel(
                &format!("guide-settings-todo-channel-{}", todo.key),
                todo.channel_id.as_deref(),
                muted,
                window,
                cx,
            );
            let edited = todo.clone();
            let trailing = self.edit_button(
                SharedString::from(format!("guide-edit-todo-{}", todo.key)),
                t("space:guide.settings.editTodo"),
                move || ModalTarget::Todo(edited.clone(), false),
                cx,
            );
            rows.push(item_card(
                ItemCardProps {
                    leading: Some(item_icon(leading, cx)),
                    title: div().child(todo.title.clone()).into_any_element(),
                    subtitle: Some(subtitle),
                    trailing: Some(trailing),
                    outlined: false,
                },
                cx,
            ));
        }
        let add = (draft.todos.len() < SPACE_GUIDE_MAX_TODOS).then(|| {
            let action = self.modal_action(|| ModalTarget::Todo(empty_todo(), true), cx);
            dashed_add_button(
                "guide-add-todo",
                t("space:guide.settings.addTodo"),
                self.saving,
                action,
                cx,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(section_header(
                t("space:guide.settings.todosTitle"),
                t_args(
                    "space:guide.settings.todosDescription",
                    &[("number", &SPACE_GUIDE_MAX_TODOS)],
                ),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("space:guide.settings.badExample")),
                    )
                    .child(bad_example),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .children(rows)
                    .children(add),
            )
            .into_any_element()
    }

    fn resources_section(
        &self,
        draft: &GuideDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let can_add = draft.resources.len() < SPACE_GUIDE_MAX_RESOURCES;
        let recommended: Vec<Channel> = if self.dismissed_recommendations || !can_add {
            Vec::new()
        } else {
            let state = self.client_state.read(cx);
            guide_resource_channels(state, &self.space_id)
                .into_iter()
                .filter(|channel| {
                    !draft
                        .resources
                        .iter()
                        .any(|resource| resource.channel_id.as_deref() == Some(channel.id.as_str()))
                })
                .cloned()
                .collect()
        };
        let recommendations = (!recommended.is_empty()).then(|| {
            let mut cards: Vec<AnyElement> = Vec::new();
            for channel in &recommended {
                let primary_text = cx.theme().typography.colors.primary;
                let title = channel_name(
                    &format!("guide-recommended-name-{}", channel.id),
                    channel.name.as_deref().unwrap_or_default(),
                    ChannelNameLook {
                        level: Some(TypographyLevel::BodyMd),
                        text_color: primary_text,
                        hash: false,
                    },
                    window,
                    cx,
                );
                let channel_id = channel.id.clone();
                let channel_title = channel.name.clone().unwrap_or_default();
                let action = self.modal_action(
                    move || {
                        let mut resource = empty_resource();
                        resource.channel_id = Some(channel_id.clone());
                        resource.title = channel_title.clone();
                        ModalTarget::Resource(resource, true)
                    },
                    cx,
                );
                let add = Button::new(
                    SharedString::from(format!("guide-recommended-add-{}", channel.id)),
                    t("space:guide.settings.add"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Primary.into(),
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| action(window, cx))
                .into_any_element();
                cards.push(item_card(
                    ItemCardProps {
                        leading: channel_entity_icon(channel, CHANNEL_ICON_SIZE, cx),
                        title,
                        subtitle: None,
                        trailing: Some(add),
                        outlined: false,
                    },
                    cx,
                ));
            }
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(theme_spacing(2.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap(theme_spacing(0.25))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t("space:guide.settings.recommended")),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(t("space:guide.settings.recommendedDescription")),
                                ),
                        )
                        .child(
                            Button::new(
                                "guide-dismiss-recommended",
                                t("space:guide.settings.dismissAll"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Plain,
                                    color: Color::Primary.into(),
                                    ..button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Check).weight(Weight::Bold))
                            .on_click(cx.listener(
                                |settings, _event, _window, cx| {
                                    settings.dismissed_recommendations = true;
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .children(cards)
        });
        let mut rows: Vec<AnyElement> = Vec::new();
        for resource in &draft.resources {
            let leading = item_icon(self.channel_icon(resource.channel_id.as_deref(), cx), cx);
            let subtitle = self.in_channel(
                &format!("guide-settings-resource-channel-{}", resource.key),
                resource.channel_id.as_deref(),
                muted,
                window,
                cx,
            );
            let edited = resource.clone();
            let trailing = self.edit_button(
                SharedString::from(format!("guide-edit-resource-{}", resource.key)),
                t("space:guide.settings.editResource"),
                move || ModalTarget::Resource(edited.clone(), false),
                cx,
            );
            rows.push(item_card(
                ItemCardProps {
                    leading: Some(leading),
                    title: div().child(resource.title.clone()).into_any_element(),
                    subtitle: Some(subtitle),
                    trailing: Some(trailing),
                    outlined: false,
                },
                cx,
            ));
        }
        let add = can_add.then(|| {
            let action = self.modal_action(|| ModalTarget::Resource(empty_resource(), true), cx);
            dashed_add_button(
                "guide-add-resource",
                t("space:guide.settings.addResource"),
                self.saving,
                action,
                cx,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(section_header(
                t("space:guide.settings.resourcesTitle"),
                t_args(
                    "space:guide.settings.resourcesDescription",
                    &[("number", &SPACE_GUIDE_MAX_RESOURCES)],
                ),
                cx,
            ))
            .children(recommendations)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .children(rows)
                    .children(add),
            )
            .into_any_element()
    }

    fn banner_section(&self, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let settings = cx.weak_entity();
        let field = space_image_field(
            SpaceImageFieldProps {
                id_prefix: "guide-banner".into(),
                current_url: self
                    .rest
                    .space_guide_banner_url(&space.id, space.guide_banner.as_deref()),
                draft: self.banner.clone(),
                disabled: self.saving,
                width: None,
                height: BANNER_PREVIEW_HEIGHT,
                fallback_color: space.banner_color.as_deref().and_then(parse_css_color),
                on_change: Rc::new(move |draft, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.banner = draft;
                        cx.notify();
                    });
                }),
            },
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(3.0))
            .child(section_header(
                t("space:guide.settings.banner"),
                t("space:guide.settings.bannerHint"),
                cx,
            ))
            .child(field)
            .into_any_element()
    }

    pub fn render_page(
        &mut self,
        onboarding_enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.draft.is_none() {
            self.draft = self.baseline(cx);
        }
        let (Some(draft), Some(space)) = (self.draft.clone(), self.space(cx)) else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .p(theme_spacing(6.0))
                .child(CircularProgress::new(
                    "guide-settings-loading",
                    CircularProgressProps::default(),
                ))
                .into_any_element();
        };
        if self.guide_dirty(cx) || self.banner.is_dirty() {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving: self.saving,
                    can_save: true,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |settings, cx| settings.save(cx));
                    }),
                    on_reset: Rc::new(move |_window, cx| {
                        let _ = reset.update(cx, |settings, cx| settings.reset_draft(cx));
                    }),
                },
                cx,
            );
        }
        let welcome_ready = is_welcome_ready(&draft);
        let can_enable = onboarding_enabled && welcome_ready;
        let enable = settings_toggle_row_with(
            "guide-enable",
            ToggleRowProps {
                title: t("space:guide.settings.enable").into(),
                description: Some(
                    if !onboarding_enabled {
                        t("space:guide.settings.needsOnboarding")
                    } else if !welcome_ready {
                        t("space:guide.settings.welcomeRequired")
                    } else {
                        t("space:guide.settings.enableDescription")
                    }
                    .into(),
                ),
                checked: draft.enabled,
                disabled: self.saving || (!draft.enabled && !can_enable),
                before_switch: None,
                description_danger: None,
            },
            {
                let settings = cx.weak_entity();
                move |checked, _window, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.update_draft(cx, |draft| draft.enabled = checked);
                    });
                }
            },
            cx,
        )
        .into_any_element();
        let back = {
            let settings = cx.weak_entity();
            back_button(Rc::new(move |_window, cx| {
                let _ = settings.update(cx, |_settings, cx| cx.emit(GuideSettingsEvent::Back));
            }))
        };
        let welcome = self.welcome_section(&draft, cx);
        let todos = self.todos_section(&draft, window, cx);
        let resources = self.resources_section(&draft, window, cx);
        let banner = self.banner_section(&space, cx);
        let banner_preview = self
            .banner
            .preview(
                self.rest
                    .space_guide_banner_url(&space.id, space.guide_banner.as_deref())
                    .as_deref()
                    .map(url_resource),
            )
            .or_else(|| {
                self.rest
                    .space_banner_url_for(&space.id, space.banner.as_deref())
                    .as_deref()
                    .map(url_resource)
            });
        let view_settings = cx.weak_entity();
        let preview = guide_preview(
            GuidePreviewProps {
                space: &space,
                draft: &draft,
                banner: banner_preview,
                view: self.view,
                on_view_change: Rc::new(move |view, _window, cx| {
                    let _ = view_settings.update(cx, |settings, cx| {
                        settings.view = view;
                        cx.notify();
                    });
                }),
            },
            &self.client_state,
            &self.rest,
            window,
            cx,
        );
        let scroll = self.settings.read(cx).scroll().clone();
        let preview = sticky_column(
            "guide-settings-preview",
            &scroll,
            div()
                .w(px(GUIDE_PREVIEW_WIDTH))
                .flex_none()
                .child(preview)
                .into_any_element(),
            window,
            cx,
        );
        let modal = self.modal.as_ref().map(|open| open.modal.clone());
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(back)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(theme_spacing(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(5.0))
                            .flex_1()
                            .min_w_0()
                            .child(settings_section("", vec![enable], cx))
                            .child(welcome)
                            .child(muted_divider(cx))
                            .child(todos)
                            .child(muted_divider(cx))
                            .child(resources)
                            .child(muted_divider(cx))
                            .child(banner),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(GUIDE_PREVIEW_WIDTH))
                            .child(preview),
                    ),
            )
            .children(modal)
            .into_any_element()
    }
}
