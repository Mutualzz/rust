use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, EventEmitter, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_tokio::Tokio;
use mutualzz_client::automod::{
    ACTION_TIMEOUT, AUTOMOD_CUSTOM_MESSAGE_MAX_LENGTH, AUTOMOD_EXEMPT_CHANNELS_MAX,
    AUTOMOD_EXEMPT_ROLES_MAX, AUTOMOD_KEYWORD_MAX_COUNT, AUTOMOD_MENTION_LIMIT_MAX,
    AUTOMOD_REGEX_MAX_COUNT, AUTOMOD_RULE_NAME_MAX_LENGTH, AUTOMOD_TIMEOUT_OPTIONS, AutoModRule,
    AutoModRuleDraft, LINK_FLOOD_PER_MESSAGE, PRESETS, SPAM_CHECK_KEYS, TRIGGER_KEYWORD,
    TRIGGER_KEYWORD_PRESET, TRIGGER_MEMBER_PROFILE, TRIGGER_MENTION_SPAM, TRIGGER_SPAM,
    allowed_actions, draft_body, draft_from_rule, is_draft_complete, preset_key, spam_threshold,
    split_keywords, split_lines, trigger_type_key,
};
use mutualzz_client::onboarding_draft::group_onboarding_channels;
use mutualzz_client::permissions::{PERMISSION_MODERATE_MEMBERS, has_permission};
use mutualzz_client::{ClientState, RestClient, format_rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, InputType,
    Modal, Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps, Tooltip,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::channel::channel_name::{channel_name_option_content, channel_name_plain};
use crate::components::modals::delete_confirm::{DeleteRequest, confirm_delete};
use crate::components::modals::modal_form::{modal_card, modal_title};
use crate::components::space_settings::onboarding::onboarding_answer_modal::modal_field;
use crate::components::space_settings::onboarding::onboarding_checklists::{
    muted_divider, onboarding_channel_items, onboarding_role_items,
};
use crate::components::space_settings::onboarding::onboarding_chip_picker::{
    ChipPickerProps, ChipPickerState, onboarding_chip_picker,
};
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};
use crate::stores::query_client;

const MODAL_WIDTH: f32 = 560.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.85;
const KEYWORD_ROWS: usize = 4;
const REGEX_ROWS: usize = 3;
const ALLOW_ROWS: usize = 2;

pub enum AutoModRuleEditorEvent {
    Close,
}

#[derive(Clone, Copy)]
enum PickerKind {
    Channels,
    Roles,
}

pub struct AutoModRuleEditor {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    trigger_type: u8,
    rule: Option<AutoModRule>,
    draft: AutoModRuleDraft,
    name: Entity<InputState>,
    keywords: Entity<InputState>,
    regex: Entity<InputState>,
    allow: Entity<InputState>,
    mention_limit: Entity<InputState>,
    custom_message: Entity<InputState>,
    channel_picker: ChipPickerState,
    role_picker: ChipPickerState,
    saving: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<AutoModRuleEditorEvent> for AutoModRuleEditor {}

impl AutoModRuleEditor {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        trigger_type: u8,
        rule: Option<AutoModRule>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let type_key = trigger_type_key(trigger_type);
        let draft = draft_from_rule(
            rule.as_ref(),
            t(&format!("space:automod.types.{type_key}.defaultName")),
        );
        let name = cx.new(|cx| InputState::new(cx).with_max_length(AUTOMOD_RULE_NAME_MAX_LENGTH));
        let keywords = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(KEYWORD_ROWS, None)
                .with_placeholder(t("space:automod.editor.keywordsPlaceholder"))
        });
        let regex = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(REGEX_ROWS, None)
                .with_placeholder(t("space:automod.editor.regexPlaceholder"))
        });
        let allow = cx.new(|cx| InputState::new(cx).with_multiline(ALLOW_ROWS, None));
        let mention_limit = cx.new(|cx| InputState::new(cx).with_type(InputType::Number));
        let custom_message = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(AUTOMOD_CUSTOM_MESSAGE_MAX_LENGTH)
                .with_placeholder(t("space:automod.editor.customMessagePlaceholder"))
        });
        name.update(cx, |input, cx| {
            input.set_content(draft.name.clone(), window, cx)
        });
        keywords.update(cx, |input, cx| {
            input.set_content(draft.keywords_text.clone(), window, cx)
        });
        regex.update(cx, |input, cx| {
            input.set_content(draft.regex_text.clone(), window, cx)
        });
        allow.update(cx, |input, cx| {
            input.set_content(draft.allow_text.clone(), window, cx)
        });
        mention_limit.update(cx, |input, cx| {
            input.set_content(draft.mention_limit.to_string(), window, cx)
        });
        custom_message.update(cx, |input, cx| {
            input.set_content(draft.custom_message.clone(), window, cx)
        });
        let subscriptions = vec![
            cx.subscribe(&name, |editor, input, _event: &InputStateEvent, cx| {
                editor.draft.name = input.read(cx).text().to_owned();
                cx.notify();
            }),
            cx.subscribe(&keywords, |editor, input, _event: &InputStateEvent, cx| {
                editor.draft.keywords_text = input.read(cx).text().to_owned();
                cx.notify();
            }),
            cx.subscribe(&regex, |editor, input, _event: &InputStateEvent, cx| {
                editor.draft.regex_text = input.read(cx).text().to_owned();
                cx.notify();
            }),
            cx.subscribe(&allow, |editor, input, _event: &InputStateEvent, cx| {
                editor.draft.allow_text = input.read(cx).text().to_owned();
                cx.notify();
            }),
            cx.subscribe(
                &mention_limit,
                |editor, input, _event: &InputStateEvent, cx| {
                    let value = input.read(cx).text().trim().parse::<u32>().unwrap_or(1);
                    editor.draft.mention_limit = value.clamp(1, AUTOMOD_MENTION_LIMIT_MAX);
                    cx.notify();
                },
            ),
            cx.subscribe(
                &custom_message,
                |editor, input, _event: &InputStateEvent, cx| {
                    editor.draft.custom_message = input.read(cx).text().to_owned();
                    cx.notify();
                },
            ),
        ];
        let channel_picker = ChipPickerState::new(t("space:automod.editor.searchChannels"), cx);
        let role_picker = ChipPickerState::new(t("space:automod.editor.searchRoles"), cx);
        Self {
            rest,
            client_state,
            space_id,
            trigger_type,
            rule,
            draft,
            name,
            keywords,
            regex,
            allow,
            mention_limit,
            custom_message,
            channel_picker,
            role_picker,
            saving: false,
            _subscriptions: subscriptions,
        }
    }

    fn refresh(space_id: &str, cx: &mut Context<Self>) {
        query_client::invalidate(&["space", space_id, "automod-rules"], cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving || !is_draft_complete(self.trigger_type, &self.draft) {
            return;
        }
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let rule_id = self.rule.as_ref().map(|rule| rule.id.clone());
        let trigger_type = self.trigger_type;
        let body = draft_body(trigger_type, &self.draft);
        let task = Tokio::spawn_result(cx, async move {
            match rule_id {
                Some(rule_id) => rest.update_automod_rule(&space_id, &rule_id, &body).await,
                None => {
                    rest.create_automod_rule(&space_id, trigger_type, &body)
                        .await
                }
            }
        });
        cx.spawn(async move |editor, cx| {
            let result = task.await;
            let _ = editor.update(cx, |editor, cx| {
                editor.saving = false;
                match result {
                    Ok(_rule) => {
                        Self::refresh(&editor.space_id, cx);
                        crate::components::toast::show_success(t("space:automod.editor.saved"), cx);
                        cx.emit(AutoModRuleEditorEvent::Close);
                    }
                    Err(error) => crate::components::toast::show_error(
                        format_rest_error(&error, &t("space:profile.genericError")),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn request_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rule) = self.rule.clone() else {
            return;
        };
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let editor = cx.weak_entity();
        confirm_delete(
            DeleteRequest {
                modal_id: format!("automod-rule-delete-{}", rule.id),
                title: t("space:automod.editor.delete").into(),
                description: t_args("space:automod.editor.deleteBody", &[("name", &rule.name)])
                    .into(),
                on_confirm: Rc::new(move |_window, cx| {
                    let rest = rest.clone();
                    let space_id = space_id.clone();
                    let rule_id = rule.id.clone();
                    let editor = editor.clone();
                    let request = Tokio::spawn_result(cx, async move {
                        rest.delete_automod_rule(&space_id, &rule_id).await
                    });
                    cx.spawn(async move |cx| {
                        let result = request.await;
                        cx.update(|cx| match result {
                            Ok(()) => {
                                let _ = editor.update(cx, |editor, cx| {
                                    Self::refresh(&editor.space_id, cx);
                                    crate::components::toast::show_success(
                                        t("space:automod.editor.deleted"),
                                        cx,
                                    );
                                    cx.emit(AutoModRuleEditorEvent::Close);
                                });
                                true
                            }
                            Err(error) => {
                                crate::components::toast::show_error(
                                    format_rest_error(&error, &t("space:profile.genericError")),
                                    cx,
                                );
                                false
                            }
                        })
                    })
                }),
            },
            window,
            cx,
        );
    }

    fn update_draft(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut AutoModRuleDraft)) {
        change(&mut self.draft);
        cx.notify();
    }

    fn toggle_row(
        &self,
        id: String,
        props: ToggleRowProps,
        change: impl Fn(&mut AutoModRuleDraft, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editor = cx.weak_entity();
        settings_toggle_row_with(
            SharedString::from(id),
            props,
            move |checked, _window, cx| {
                let _ = editor.update(cx, |editor, cx| {
                    change(&mut editor.draft, checked);
                    cx.notify();
                });
            },
            cx,
        )
        .into_any_element()
    }

    fn counter(&self, count: usize, max: usize, cx: &mut Context<Self>) -> AnyElement {
        let over = count > max;
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(if over {
                cx.theme().colors.danger
            } else {
                cx.theme().typography.colors.muted
            })
            .child(t_args(
                "space:automod.editor.count",
                &[("count", &count.to_string()), ("max", &max.to_string())],
            ))
            .into_any_element()
    }

    fn textarea(&self, id: &str, input: &Entity<InputState>) -> AnyElement {
        Textarea::new(
            SharedString::from(id.to_owned()),
            input,
            TextareaProps::default(),
        )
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
                        &t("space:automod.editor.categoryHint"),
                    ),
                    self.draft.exempt_channel_ids.clone(),
                    AUTOMOD_EXEMPT_CHANNELS_MAX,
                    t("space:automod.editor.addChannel"),
                    "automod-editor-exempt-channels",
                ),
                PickerKind::Roles => (
                    state
                        .spaces
                        .iter()
                        .find(|space| space.id == self.space_id)
                        .map(|space| {
                            onboarding_role_items(state, space)
                                .into_iter()
                                .filter(|item| item.id != self.space_id)
                                .map(|mut item| {
                                    item.disabled_reason = None;
                                    item
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    self.draft.exempt_role_ids.clone(),
                    AUTOMOD_EXEMPT_ROLES_MAX,
                    t("space:automod.editor.addRole"),
                    "automod-editor-exempt-roles",
                ),
            }
        };
        let open_editor = cx.weak_entity();
        let change_editor = cx.weak_entity();
        let props = ChipPickerProps {
            id: SharedString::from(id),
            items,
            selected,
            max,
            add_label,
            empty_label: t("space:automod.editor.noMatches"),
            on_open_change: Rc::new(move |open, window, cx| {
                let _ = open_editor.update(cx, |editor, cx| {
                    editor.picker_state(kind).set_open(open, window, cx);
                    cx.notify();
                });
            }),
            on_change: Rc::new(move |ids, _window, cx| {
                let _ = change_editor.update(cx, |editor, cx| {
                    match kind {
                        PickerKind::Channels => editor.draft.exempt_channel_ids = ids,
                        PickerKind::Roles => editor.draft.exempt_role_ids = ids,
                    }
                    cx.notify();
                });
            }),
        };
        let state = self.picker_state(kind);
        onboarding_chip_picker(props, state, window, cx)
    }

    fn keyword_fields(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let keyword_count = split_keywords(&self.draft.keywords_text).len();
        let regex_count = split_lines(&self.draft.regex_text).len();
        vec![
            modal_field(
                t("space:automod.editor.keywords"),
                Some(t("space:automod.editor.keywordsDescription")),
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(self.textarea("automod-editor-keywords", &self.keywords))
                    .child(self.counter(keyword_count, AUTOMOD_KEYWORD_MAX_COUNT, cx))
                    .into_any_element(),
                cx,
            ),
            modal_field(
                t("space:automod.editor.regex"),
                Some(t("space:automod.editor.regexDescription")),
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .font_family(crate::fonts::monospace_font())
                            .child(self.textarea("automod-editor-regex", &self.regex)),
                    )
                    .child(self.counter(regex_count, AUTOMOD_REGEX_MAX_COUNT, cx))
                    .into_any_element(),
                cx,
            ),
        ]
    }

    fn preset_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = PRESETS
            .iter()
            .map(|preset| {
                let preset = *preset;
                let key = preset_key(preset);
                self.toggle_row(
                    format!("automod-editor-preset-{key}"),
                    ToggleRowProps {
                        title: t(&format!("space:automod.editor.presetNames.{key}.title")).into(),
                        description: Some(
                            t(&format!(
                                "space:automod.editor.presetNames.{key}.description"
                            ))
                            .into(),
                        ),
                        checked: self.draft.presets.contains(&preset),
                        disabled: false,
                        before_switch: None,
                        description_danger: None,
                    },
                    move |draft, checked| {
                        if checked {
                            if !draft.presets.contains(&preset) {
                                draft.presets.push(preset);
                            }
                        } else {
                            draft.presets.retain(|entry| *entry != preset);
                        }
                    },
                    cx,
                )
            })
            .collect();
        modal_field(
            t("space:automod.editor.presets"),
            None,
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .children(rows)
                .into_any_element(),
            cx,
        )
    }

    fn spam_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let fast_flooding_seconds = spam_threshold("fastFlooding").window_seconds.to_string();
        let per_message = LINK_FLOOD_PER_MESSAGE.to_string();
        let rows: Vec<AnyElement> = SPAM_CHECK_KEYS
            .iter()
            .map(|check| {
                let check = *check;
                let count = spam_threshold(check).count.to_string();
                self.toggle_row(
                    format!("automod-editor-spam-{check}"),
                    ToggleRowProps {
                        title: t(&format!("space:automod.editor.spamCheck.{check}.title")).into(),
                        description: Some(
                            t_args(
                                &format!("space:automod.editor.spamCheck.{check}.description"),
                                &[
                                    ("count", &count),
                                    ("perMessage", &per_message),
                                    ("seconds", &fast_flooding_seconds),
                                ],
                            )
                            .into(),
                        ),
                        checked: self.draft.spam.get(check),
                        disabled: false,
                        before_switch: None,
                        description_danger: None,
                    },
                    move |draft, checked| draft.spam.set(check, checked),
                    cx,
                )
            })
            .collect();
        modal_field(
            t("space:automod.editor.spamChecks"),
            None,
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .children(rows)
                .into_any_element(),
            cx,
        )
    }

    fn alert_channel_select(&self, cx: &mut Context<Self>) -> AnyElement {
        let options: Vec<SelectOption> = self
            .client_state
            .read(cx)
            .flattened_space_channels(&self.space_id, &Default::default())
            .into_iter()
            .filter(|channel| channel.channel_type == ChannelType::Text)
            .map(|channel| {
                let raw_name = channel.name.clone().unwrap_or_default();
                SelectOption {
                    value: channel.id.clone().into(),
                    label: format!("#{}", channel_name_plain(&raw_name)).into(),
                    variant: None,
                    content: Some(channel_name_option_content(
                        format!("automod-alert-channel-{}", channel.id),
                        raw_name,
                        true,
                    )),
                }
            })
            .collect();
        let editor = cx.weak_entity();
        Select::new(
            "automod-editor-alert-channel",
            SelectProps {
                color: Color::Neutral.into(),
                ..SelectProps::default()
            },
            options,
            self.draft.alert_channel_id.clone().map(SharedString::from),
        )
        .placeholder(t("space:automod.editor.pickChannel"))
        .on_change(move |value, _window, cx| {
            let _ = editor.update(cx, |editor, cx| {
                editor.update_draft(cx, |draft| draft.alert_channel_id = Some(value.to_string()))
            });
        })
        .into_any_element()
    }

    fn timeout_select(&self, cx: &mut Context<Self>) -> AnyElement {
        let options: Vec<SelectOption> = AUTOMOD_TIMEOUT_OPTIONS
            .iter()
            .map(|(key, seconds)| SelectOption {
                value: seconds.to_string().into(),
                label: t(&format!("space:moderation.timeoutDurations.{key}")).into(),
                variant: None,
                content: None,
            })
            .collect();
        let editor = cx.weak_entity();
        Select::new(
            "automod-editor-timeout-duration",
            SelectProps {
                color: Color::Neutral.into(),
                ..SelectProps::default()
            },
            options,
            Some(self.draft.timeout_seconds.to_string().into()),
        )
        .on_change(move |value, _window, cx| {
            let Ok(seconds) = value.parse::<u64>() else {
                return;
            };
            let _ = editor.update(cx, |editor, cx| {
                editor.update_draft(cx, |draft| draft.timeout_seconds = seconds)
            });
        })
        .into_any_element()
    }

    fn actions_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_profile = self.trigger_type == TRIGGER_MEMBER_PROFILE;
        let can_timeout = has_permission(
            self.client_state
                .read(cx)
                .own_space_permissions(&self.space_id),
            PERMISSION_MODERATE_MEMBERS,
        );
        let block = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(
                self.toggle_row(
                    "automod-editor-block".to_owned(),
                    ToggleRowProps {
                        title: t("space:automod.editor.blockMessage.title").into(),
                        description: Some(
                            if is_profile {
                                t("space:automod.editor.blockMessage.profileDescription")
                            } else {
                                t("space:automod.editor.blockMessage.description")
                            }
                            .into(),
                        ),
                        checked: self.draft.block,
                        disabled: false,
                        before_switch: None,
                        description_danger: None,
                    },
                    |draft, checked| draft.block = checked,
                    cx,
                ),
            )
            .when(self.draft.block, |column| {
                column.child(Input::new(
                    "automod-editor-custom-message",
                    &self.custom_message,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                ))
            });
        let alert_select = self.draft.alert.then(|| self.alert_channel_select(cx));
        let alert = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(self.toggle_row(
                "automod-editor-alert".to_owned(),
                ToggleRowProps {
                    title: t("space:automod.editor.sendAlert.title").into(),
                    description: Some(t("space:automod.editor.sendAlert.description").into()),
                    checked: self.draft.alert,
                    disabled: false,
                    before_switch: None,
                    description_danger: None,
                },
                |draft, checked| draft.alert = checked,
                cx,
            ))
            .children(alert_select);
        let timeout = allowed_actions(self.trigger_type)
            .contains(&ACTION_TIMEOUT)
            .then(|| {
                let duration = self.draft.timeout.then(|| self.timeout_select(cx));
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .child(
                        self.toggle_row(
                            "automod-editor-timeout".to_owned(),
                            ToggleRowProps {
                                title: t("space:automod.editor.timeout.title").into(),
                                description: Some(
                                    if can_timeout {
                                        t("space:automod.editor.timeout.description")
                                    } else {
                                        t("space:automod.editor.timeoutNeedsPermission")
                                    }
                                    .into(),
                                ),
                                checked: self.draft.timeout,
                                disabled: !can_timeout && !self.draft.timeout,
                                before_switch: None,
                                description_danger: None,
                            },
                            |draft, checked| draft.timeout = checked,
                            cx,
                        ),
                    )
                    .children(duration)
            });
        modal_field(
            t("space:automod.editor.actions"),
            Some(t("space:automod.editor.actionsDescription")),
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .child(block)
                .child(alert)
                .children(timeout)
                .into_any_element(),
            cx,
        )
    }
}

impl Render for AutoModRuleEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) * MODAL_MAX_WIDTH_FRACTION).min(MODAL_WIDTH);
        let max_height = f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION;
        let trigger_type = self.trigger_type;
        let type_key = trigger_type_key(trigger_type);
        let uses_keywords =
            trigger_type == TRIGGER_KEYWORD || trigger_type == TRIGGER_MEMBER_PROFILE;
        let is_profile = trigger_type == TRIGGER_MEMBER_PROFILE;
        let complete = is_draft_complete(trigger_type, &self.draft);
        let text_colors = cx.theme().typography.colors;

        let keyword_fields = if uses_keywords {
            self.keyword_fields(cx)
        } else {
            Vec::new()
        };
        let preset_field = (trigger_type == TRIGGER_KEYWORD_PRESET).then(|| self.preset_field(cx));
        let allow_field = (uses_keywords || trigger_type == TRIGGER_KEYWORD_PRESET).then(|| {
            modal_field(
                t("space:automod.editor.allowList"),
                Some(t("space:automod.editor.allowListDescription")),
                self.textarea("automod-editor-allow", &self.allow),
                cx,
            )
        });
        let mention_field = (trigger_type == TRIGGER_MENTION_SPAM).then(|| {
            modal_field(
                t("space:automod.editor.mentionLimit"),
                Some(t("space:automod.editor.mentionLimitDescription")),
                Input::new(
                    "automod-editor-mention-limit",
                    &self.mention_limit,
                    InputProps::default(),
                )
                .into_any_element(),
                cx,
            )
        });
        let spam_field = (trigger_type == TRIGGER_SPAM).then(|| self.spam_field(cx));
        let actions_field = self.actions_field(cx);
        let roles = self.chip_picker(PickerKind::Roles, window, cx);
        let channels = (!is_profile).then(|| self.chip_picker(PickerKind::Channels, window, cx));

        let delete = self.rule.is_some().then(|| {
            Button::new(
                "automod-editor-delete",
                t("space:automod.editor.delete"),
                ButtonProps {
                    color: Color::Danger.into(),
                    variant: Variant::Plain,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(|editor, _event, window, cx| editor.request_delete(window, cx)))
        });
        let save_button = Button::new(
            "automod-editor-save",
            t("common:save"),
            ButtonProps {
                color: Color::Primary.into(),
                disabled: !complete || self.saving,
                loading: self.saving,
                ..button::default_props()
            },
        )
        .on_click(cx.listener(|editor, _event, _window, cx| editor.save(cx)));
        let save = if complete {
            save_button.into_any_element()
        } else {
            Tooltip::new(
                "automod-editor-save-tooltip",
                crate::components::tooltip::props(t("space:automod.editor.incomplete")),
            )
            .child(save_button)
            .into_any_element()
        };

        let card = modal_card(false, window, cx)
            .id("automod-editor-card")
            .w(px(width))
            .max_h(px(max_height))
            .overflow_y_scroll()
            .justify_start()
            .gap(theme_spacing(4.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(modal_title(
                        if self.rule.is_some() {
                            t("space:automod.editor.editTitle")
                        } else {
                            t("space:automod.editor.createTitle")
                        },
                        None,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.muted)
                            .child(t(&format!("space:automod.types.{type_key}.title"))),
                    ),
            )
            .child(modal_field(
                t("space:automod.editor.name"),
                None,
                Input::new(
                    "automod-editor-name",
                    &self.name,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                cx,
            ))
            .children(keyword_fields)
            .children(preset_field)
            .children(allow_field)
            .children(mention_field)
            .children(spam_field)
            .child(muted_divider(cx))
            .child(actions_field)
            .child(muted_divider(cx))
            .child(modal_field(
                t("space:automod.editor.exemptRoles"),
                Some(t("space:automod.editor.exemptRolesDescription")),
                roles,
                cx,
            ))
            .children(channels.map(|channels| {
                modal_field(
                    t("space:automod.editor.exemptChannels"),
                    Some(t("space:automod.editor.exemptChannelsDescription")),
                    channels,
                    cx,
                )
            }))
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
                            "automod-editor-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                ..button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |_editor, _event, _window, cx| cx.emit(AutoModRuleEditorEvent::Close),
                        )),
                    )
                    .child(save),
            );
        let close = cx.weak_entity();
        Modal::new(
            "automod-editor-modal",
            Rc::new(move |_window, cx| {
                let _ = close.update(cx, |_editor, cx| cx.emit(AutoModRuleEditorEvent::Close));
            }),
            card,
        )
        .show_close_button(false)
    }
}
