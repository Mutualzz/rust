use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::onboarding_draft::{
    ONBOARDING_MAX_OPTION_CHANNELS, ONBOARDING_MAX_OPTION_ROLES, ONBOARDING_OPTION_DESCRIPTION_MAX,
    ONBOARDING_OPTION_TITLE_MAX, OnboardingOptionDraft, group_onboarding_channels,
    is_option_complete,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::EXPRESSION_TYPE_EMOJI;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, InputState,
    InputStateEvent, Modal, Popover, PopoverPlacement, PopoverProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::onboarding_checklists::{onboarding_channel_items, onboarding_role_items};
use super::onboarding_chip_picker::{ChipPickerProps, ChipPickerState, onboarding_chip_picker};
use crate::components::button;
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::utils::emojis::{unified_for, unified_to_emoji};

const MODAL_WIDTH: f32 = 480.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const EMOJI_SIZE: f32 = 20.0;

pub enum OnboardingAnswerEvent {
    Save(Box<OnboardingOptionDraft>),
    Delete(String),
    Close,
}

#[derive(Clone, Copy)]
enum PickerKind {
    Channels,
    Roles,
}

pub struct OnboardingAnswerModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    option: OnboardingOptionDraft,
    is_new: bool,
    title: Entity<InputState>,
    description: Entity<InputState>,
    emoji_picker: Option<(Entity<EmojiPicker>, Subscription)>,
    channel_picker: ChipPickerState,
    role_picker: ChipPickerState,
    focus_title: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OnboardingAnswerEvent> for OnboardingAnswerModal {}

impl OnboardingAnswerModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        option: OnboardingOptionDraft,
        is_new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(ONBOARDING_OPTION_TITLE_MAX)
                .with_placeholder(t("space:onboarding.answer.titlePlaceholder"))
        });
        title.update(cx, |input, cx| {
            input.set_content(option.title.clone(), window, cx)
        });
        let description = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(ONBOARDING_OPTION_DESCRIPTION_MAX)
                .with_placeholder(t("space:onboarding.answer.descriptionPlaceholder"))
        });
        description.update(cx, |input, cx| {
            input.set_content(option.description.clone(), window, cx)
        });
        let subscriptions = vec![
            cx.subscribe(&title, |modal, input, _event: &InputStateEvent, cx| {
                modal.option.title = input.read(cx).text().to_owned();
                cx.notify();
            }),
            cx.subscribe(
                &description,
                |modal, input, _event: &InputStateEvent, cx| {
                    modal.option.description = input.read(cx).text().to_owned();
                    cx.notify();
                },
            ),
        ];
        let channel_picker = ChipPickerState::new(t("space:onboarding.answer.searchChannels"), cx);
        let role_picker = ChipPickerState::new(t("space:onboarding.answer.searchRoles"), cx);
        Self {
            rest,
            client_state,
            space_id,
            option,
            is_new,
            title,
            description,
            emoji_picker: None,
            channel_picker,
            role_picker,
            focus_title: true,
            _subscriptions: subscriptions,
        }
    }

    fn set_emoji(
        &mut self,
        emoji_id: Option<String>,
        emoji_unicode: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.option.emoji_id = emoji_id;
        self.option.emoji_unicode = emoji_unicode;
        self.emoji_picker = None;
        cx.notify();
    }

    fn open_emoji_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let picker = cx.new(|cx| {
            EmojiPicker::new(PickerTab::Emoji, window, cx)
                .emoji_only()
                .with_custom_emojis(rest, client_state, None, cx)
                .with_custom_emoji_filter(Rc::new(move |expression, _state| {
                    expression.expression_type == EXPRESSION_TYPE_EMOJI
                        && expression.space_id.as_deref() == Some(space_id.as_str())
                }))
        });
        let subscription =
            cx.subscribe(
                &picker,
                |modal, _picker, event: &EmojiPickerEvent, cx| match event {
                    EmojiPickerEvent::Selected { emoji, tone } => {
                        modal.set_emoji(None, Some(unified_to_emoji(unified_for(emoji, *tone))), cx)
                    }
                    EmojiPickerEvent::SelectedCustom(expression) => {
                        modal.set_emoji(Some(expression.id.clone()), None, cx)
                    }
                    EmojiPickerEvent::Dismissed => {
                        modal.emoji_picker = None;
                        cx.notify();
                    }
                    _ => {}
                },
            );
        self.emoji_picker = Some((picker, subscription));
        cx.notify();
    }

    fn emoji_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = t("space:onboarding.answer.emoji");
        let has_value = self.option.emoji_id.is_some() || self.option.emoji_unicode.is_some();
        let emoji = {
            let state = self.client_state.read(cx);
            forum_tag_emoji(
                self.option.emoji_id.as_deref(),
                self.option.emoji_unicode.as_deref(),
                EMOJI_SIZE,
                state,
                &self.rest,
            )
        };
        let props = IconButtonProps {
            variant: Variant::Plain,
            color: if has_value {
                Color::Primary.into()
            } else {
                icon_button::default_props(cx).color
            },
            ..icon_button::default_props(cx)
        };
        let trigger = match emoji.filter(|_emoji| has_value) {
            Some(emoji) => {
                IconButton::with_content("onboarding-answer-emoji-trigger", emoji, props)
            }
            None => IconButton::new(
                "onboarding-answer-emoji-trigger",
                Icon::new(IconName::Smiley).weight(Weight::Fill),
                props,
            ),
        }
        .aria_label(label.clone());
        let picker_content = self
            .emoji_picker
            .as_ref()
            .map(|(picker, _subscription)| picker.clone());
        let modal = cx.weak_entity();
        Popover::new(
            "onboarding-answer-emoji-popover",
            PopoverProps {
                placement: Some(PopoverPlacement::Left),
                ..PopoverProps::default()
            },
        )
        .trigger(
            Tooltip::new(
                "onboarding-answer-emoji-tooltip",
                crate::components::tooltip::props(label),
            )
            .child(trigger),
        )
        .open(picker_content.is_some())
        .on_open_change(move |open, window, cx| {
            let _ = modal.update(cx, |modal, cx| {
                if open {
                    modal.open_emoji_picker(window, cx);
                } else {
                    modal.emoji_picker = None;
                    cx.notify();
                }
            });
        })
        .children(picker_content)
        .into_any_element()
    }

    fn picker_state(&mut self, kind: PickerKind) -> &mut ChipPickerState {
        match kind {
            PickerKind::Channels => &mut self.channel_picker,
            PickerKind::Roles => &mut self.role_picker,
        }
    }

    fn chip_picker(
        &mut self,
        kind: PickerKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (items, selected, max, add_label, id) = {
            let state = self.client_state.read(cx);
            match kind {
                PickerKind::Channels => (
                    onboarding_channel_items(
                        &group_onboarding_channels(state, &self.space_id),
                        &t("space:onboarding.answer.categoryHint"),
                    ),
                    self.option.channel_ids.clone(),
                    ONBOARDING_MAX_OPTION_CHANNELS,
                    t("space:onboarding.answer.addChannel"),
                    "onboarding-answer-channels",
                ),
                PickerKind::Roles => (
                    state
                        .spaces
                        .iter()
                        .find(|space| space.id == self.space_id)
                        .map(|space| onboarding_role_items(state, space))
                        .unwrap_or_default(),
                    self.option.role_ids.clone(),
                    ONBOARDING_MAX_OPTION_ROLES,
                    t("space:onboarding.answer.addRole"),
                    "onboarding-answer-roles",
                ),
            }
        };
        let open_modal = cx.weak_entity();
        let change_modal = cx.weak_entity();
        let props = ChipPickerProps {
            id: SharedString::from(id),
            items,
            selected,
            max,
            add_label,
            empty_label: t("space:onboarding.answer.noMatches"),
            on_open_change: Rc::new(move |open, window, cx| {
                let _ = open_modal.update(cx, |modal, cx| {
                    modal.picker_state(kind).set_open(open, window, cx);
                    cx.notify();
                });
            }),
            on_change: Rc::new(move |ids, _window, cx| {
                let _ = change_modal.update(cx, |modal, cx| {
                    match kind {
                        PickerKind::Channels => modal.option.channel_ids = ids,
                        PickerKind::Roles => modal.option.role_ids = ids,
                    }
                    cx.notify();
                });
            }),
        };
        let state = self.picker_state(kind);
        onboarding_chip_picker(props, state, window, cx)
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if !is_option_complete(&self.option) {
            return;
        }
        cx.emit(OnboardingAnswerEvent::Save(Box::new(self.option.clone())));
    }
}

pub(crate) fn modal_field(
    label: String,
    description: Option<String>,
    child: AnyElement,
    cx: &App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::BOLD)
                        .text_color(text_colors.secondary)
                        .child(label.to_uppercase()),
                )
                .children(description.map(|description| {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .child(description)
                })),
        )
        .child(child)
        .into_any_element()
}

impl Render for OnboardingAnswerModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_title {
            self.focus_title = false;
            let focus = self.title.read(cx).focus_handle(cx);
            window.on_next_frame(move |window, cx| window.focus(&focus, cx));
        }
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) * MODAL_MAX_WIDTH_FRACTION).min(MODAL_WIDTH);
        let max_height = f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION;
        let complete = is_option_complete(&self.option);
        let emoji = self.emoji_field(cx);
        let channels = self.chip_picker(PickerKind::Channels, window, cx);
        let roles = self.chip_picker(PickerKind::Roles, window, cx);
        let delete_key = self.option.key.clone();
        let delete = (!self.is_new).then(|| {
            Button::new(
                "onboarding-answer-delete",
                t("space:onboarding.answer.delete"),
                ButtonProps {
                    color: Color::Danger.into(),
                    variant: Variant::Plain,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |_modal, _event, _window, cx| {
                cx.emit(OnboardingAnswerEvent::Delete(delete_key.clone()))
            }))
        });
        let save_button = Button::new(
            "onboarding-answer-save",
            t("common:save"),
            ButtonProps {
                color: Color::Primary.into(),
                disabled: !complete,
                ..button::default_props()
            },
        )
        .on_click(cx.listener(|modal, _event, _window, cx| modal.save(cx)));
        let save = if complete {
            save_button.into_any_element()
        } else {
            Tooltip::new(
                "onboarding-answer-save-tooltip",
                crate::components::tooltip::props(t("space:onboarding.answer.incomplete")),
            )
            .child(save_button)
            .into_any_element()
        };
        let card = modal_card(false, window, cx)
            .id("onboarding-answer-card")
            .w(px(width))
            .max_h(px(max_height))
            .overflow_y_scroll()
            .justify_start()
            .gap(theme_spacing(4.0))
            .child(modal_title(
                if self.is_new {
                    t("space:onboarding.answer.addTitle")
                } else {
                    t("space:onboarding.answer.editTitle")
                },
                None,
            ))
            .child(modal_field(
                t("space:onboarding.answer.title"),
                None,
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(emoji)
                    .child(div().flex_1().min_w_0().child(Input::new(
                        "onboarding-answer-title",
                        &self.title,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )))
                    .into_any_element(),
                cx,
            ))
            .child(modal_field(
                t("space:onboarding.answer.description"),
                None,
                Input::new(
                    "onboarding-answer-description",
                    &self.description,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                cx,
            ))
            .child(modal_field(
                t("space:onboarding.answer.channels"),
                Some(t("space:onboarding.answer.channelsDescription")),
                channels,
                cx,
            ))
            .child(modal_field(
                t("space:onboarding.answer.roles"),
                Some(t("space:onboarding.answer.rolesDescription")),
                roles,
                cx,
            ))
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
                            "onboarding-answer-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |_modal, _event, _window, cx| cx.emit(OnboardingAnswerEvent::Close),
                        )),
                    )
                    .child(save),
            );
        let close = cx.weak_entity();
        Modal::new(
            "onboarding-answer-modal",
            Rc::new(move |_window, cx| {
                let _ = close.update(cx, |_modal, cx| cx.emit(OnboardingAnswerEvent::Close));
            }),
            card,
        )
        .show_close_button(false)
    }
}
