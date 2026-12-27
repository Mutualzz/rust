use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, MouseButton, Point, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::onboarding_draft::{
    ONBOARDING_MAX_DEFAULT_CHANNELS, ONBOARDING_MAX_OPTIONS, ONBOARDING_MAX_PROMPTS,
    ONBOARDING_MIN_DEFAULT_CHANNELS, ONBOARDING_MIN_SENDABLE_CHANNELS, ONBOARDING_MODE_ADVANCED,
    ONBOARDING_MODE_DEFAULT, ONBOARDING_PROMPT_TITLE_MAX, OnboardingDraft, OnboardingOptionDraft,
    OnboardingPromptDraft, channel_coverage, empty_option, empty_prompt, everyone_can_view,
    group_onboarding_channels, is_prompt_complete, requirement_counts, same_draft,
    to_onboarding_body, to_onboarding_draft,
};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_onboarding::{
    ONBOARDING_STALE_SECS, SpaceOnboarding, onboarding_query_key,
};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Checkbox, CheckboxProps, CircularProgress, CircularProgressProps, IconButton,
    IconButtonProps, Input, InputProps, InputState, InputStateEvent, LinearProgress,
    LinearProgressLength, LinearProgressProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::dashed_add_button::dashed_add_button;
use super::guide::space_guide_settings::{GuideSettingsEvent, SpaceGuideSettings};
use super::onboarding_answer_modal::{OnboardingAnswerEvent, OnboardingAnswerModal};
use super::onboarding_checklists::{
    DefaultChannelsProps, PageAction, back_button, muted_divider, onboarding_channel_summary,
    onboarding_default_channels, page_header, preview_link, requirement_line,
};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::state::{SettingsState, register_draft};
use crate::components::settings::sticky_top::sticky_column;
use crate::components::settings::types::SettingsDraft;
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};
use crate::components::space_onboarding::onboarding_answer_tile::{
    OnboardingAnswerTileProps, onboarding_answer_grid, onboarding_answer_tile,
};
use crate::components::user_settings::settings_field::{
    ActionRowDescription, ActionRowProps, ToggleRowProps, settings_action_row_with,
    settings_section, settings_toggle_row_with,
};
use crate::stores::{onboarding_preview_store, query_client, space_guide_queries};

const SUMMARY_WIDTH: f32 = 240.0;
const PAGE_MAX_WIDTH: f32 = 720.0;
const COVERAGE_LENGTH: f32 = 120.0;
const DRAG_ACTIVATION_DISTANCE: f32 = 4.0;
const DRAGGING_OPACITY: f32 = 0.8;
const HANDLE_OPACITY: f32 = 0.5;
const HANDLE_SIZE: f32 = 18.0;
const ANSWER_EMOJI_SIZE: f32 = 24.0;
const ADD_ANSWER_ICON_SIZE: f32 = 24.0;
const ANSWER_COLUMNS: u16 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OnboardingPage {
    Overview,
    PreJoin,
    PostJoin,
    Guide,
}

pub enum OnboardingSettingsEvent {
    Preview,
}

struct PromptInput {
    input: Entity<InputState>,
    _subscription: Subscription,
}

struct OpenGuide {
    settings: Entity<SpaceGuideSettings>,
    _subscriptions: Vec<Subscription>,
}

struct OpenAnswer {
    modal: Entity<OnboardingAnswerModal>,
    _subscription: Subscription,
}

pub struct SpaceOnboardingSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    settings: Entity<SettingsState>,
    space_id: String,
    draft: Option<OnboardingDraft>,
    page: OnboardingPage,
    saving: bool,
    prompt_inputs: HashMap<String, PromptInput>,
    collapsed: HashSet<String>,
    sortable: SortableList,
    answer: Option<OpenAnswer>,
    guide: Option<OpenGuide>,
}

impl EventEmitter<OnboardingSettingsEvent> for SpaceOnboardingSettings {}

impl SpaceOnboardingSettings {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        settings: Entity<SettingsState>,
        space_id: String,
    ) -> Self {
        Self {
            rest,
            client_state,
            settings,
            space_id,
            draft: None,
            page: OnboardingPage::Overview,
            saving: false,
            prompt_inputs: HashMap::new(),
            collapsed: HashSet::new(),
            sortable: SortableList::new(SortableAxis::Vertical, DRAG_ACTIVATION_DISTANCE),
            answer: None,
            guide: None,
        }
    }

    fn query_options() -> QueryOptions {
        QueryOptions::stale_after(Duration::from_secs(ONBOARDING_STALE_SECS))
    }

    fn saved<'app>(&self, cx: &'app App) -> Option<&'app SpaceOnboarding> {
        query_client::data::<SpaceOnboarding>(&onboarding_query_key(&self.space_id), cx)
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure(
            &onboarding_query_key(&self.space_id),
            Self::query_options(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.space_onboarding(&space_id).await }
            },
            cx,
        );
        space_guide_queries::ensure_space_guide(&self.rest, &self.space_id, cx);
        self.page = OnboardingPage::Overview;
        self.answer = None;
        self.guide = None;
        self.collapsed.clear();
        self.set_draft(None);
        cx.notify();
    }

    fn set_draft(&mut self, draft: Option<OnboardingDraft>) {
        self.draft = draft;
        self.prompt_inputs.clear();
    }

    fn seed(&mut self, cx: &mut Context<Self>) {
        let Some(saved) = self.saved(cx).cloned() else {
            return;
        };
        let draft = onboarding_preview_store::take_return_draft(&self.space_id, cx)
            .unwrap_or_else(|| to_onboarding_draft(Some(&saved)));
        self.set_draft(Some(draft));
    }

    fn baseline(&self, cx: &App) -> Option<OnboardingDraft> {
        self.saved(cx).map(|saved| to_onboarding_draft(Some(saved)))
    }

    fn update_draft(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut OnboardingDraft)) {
        if let Some(draft) = self.draft.as_mut() {
            change(draft);
            cx.notify();
        }
    }

    fn update_prompt(
        &mut self,
        prompt_key: &str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut OnboardingPromptDraft),
    ) {
        self.update_draft(cx, |draft| {
            if let Some(prompt) = draft
                .prompts
                .iter_mut()
                .find(|prompt| prompt.key == prompt_key)
            {
                change(prompt);
            }
        });
    }

    fn sync_prompt_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.as_ref() else {
            return;
        };
        let prompts: Vec<(String, String)> = draft
            .prompts
            .iter()
            .map(|prompt| (prompt.key.clone(), prompt.title.clone()))
            .collect();
        self.prompt_inputs
            .retain(|key, _input| prompts.iter().any(|(prompt_key, _title)| prompt_key == key));
        for (key, title) in prompts {
            if self.prompt_inputs.contains_key(&key) {
                continue;
            }
            let input = cx.new(|cx| {
                InputState::new(cx)
                    .with_max_length(ONBOARDING_PROMPT_TITLE_MAX)
                    .with_placeholder(t("space:onboarding.question.titlePlaceholder"))
            });
            input.update(cx, |input, cx| input.set_content(title, window, cx));
            let prompt_key = key.clone();
            let subscription = cx.subscribe(
                &input,
                move |settings, input, _event: &InputStateEvent, cx| {
                    let title = input.read(cx).text().to_owned();
                    settings.update_prompt(&prompt_key, cx, |prompt| {
                        if prompt.title != title {
                            prompt.title = title;
                        }
                    });
                },
            );
            self.prompt_inputs.insert(
                key,
                PromptInput {
                    input,
                    _subscription: subscription,
                },
            );
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        if let Some(unfinished) = draft
            .prompts
            .iter()
            .find(|prompt| !is_prompt_complete(prompt))
        {
            crate::components::toast::show_error(
                t("space:onboarding.settings.incompleteQuestions"),
                cx,
            );
            self.page = if unfinished.in_onboarding {
                OnboardingPage::PreJoin
            } else {
                OnboardingPage::PostJoin
            };
            cx.notify();
            return;
        }
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let body = to_onboarding_body(&draft);
        let task = Tokio::spawn_result(cx, async move {
            rest.put_space_onboarding(&space_id, &body).await
        });
        cx.spawn(async move |settings, cx| {
            let result = task.await;
            let _ = settings.update(cx, |settings, cx| {
                settings.saving = false;
                match result {
                    Ok(saved) => {
                        let draft = to_onboarding_draft(Some(&saved));
                        query_client::set_data(
                            &onboarding_query_key(&settings.space_id),
                            saved,
                            Self::query_options(),
                            cx,
                        );
                        settings.set_draft(Some(draft));
                        crate::components::toast::show_success(
                            t("space:profile.updatedSuccess"),
                            cx,
                        );
                    }
                    Err(error) => {
                        let message = rest_error(&error)
                            .and_then(|rest_error| {
                                rest_error
                                    .errors
                                    .first()
                                    .map(|field_error| field_error.message.clone())
                                    .or_else(|| Some(rest_error.message.clone()))
                            })
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("space:profile.genericError"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_preview(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.clone() else {
            return;
        };
        onboarding_preview_store::start(&self.space_id, draft, cx);
        cx.emit(OnboardingSettingsEvent::Preview);
    }

    fn set_page(&mut self, page: OnboardingPage, cx: &mut Context<Self>) {
        self.page = page;
        self.guide = None;
        if page == OnboardingPage::Guide {
            let rest = self.rest.clone();
            let client_state = self.client_state.clone();
            let settings = self.settings.clone();
            let space_id = self.space_id.clone();
            let guide =
                cx.new(|cx| SpaceGuideSettings::new(rest, client_state, settings, space_id, cx));
            let subscriptions = vec![
                cx.observe(&guide, |_settings, _guide, cx| cx.notify()),
                cx.subscribe(
                    &guide,
                    |settings, _guide, event: &GuideSettingsEvent, cx| match event {
                        GuideSettingsEvent::Back => settings.set_page(OnboardingPage::Overview, cx),
                    },
                ),
            ];
            self.guide = Some(OpenGuide {
                settings: guide,
                _subscriptions: subscriptions,
            });
        }
        cx.notify();
    }

    fn page_action(&self, page: OnboardingPage, cx: &mut Context<Self>) -> PageAction {
        let settings = cx.weak_entity();
        Rc::new(move |_window, cx| {
            let _ = settings.update(cx, |settings, cx| settings.set_page(page, cx));
        })
    }

    fn preview_action(&self, cx: &mut Context<Self>) -> PageAction {
        let settings = cx.weak_entity();
        Rc::new(move |_window, cx| {
            let _ = settings.update(cx, |settings, cx| settings.start_preview(cx));
        })
    }

    fn open_answer(
        &mut self,
        prompt_key: String,
        option: OnboardingOptionDraft,
        is_new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let modal = cx.new(|cx| {
            OnboardingAnswerModal::new(rest, client_state, space_id, option, is_new, window, cx)
        });
        let event_prompt_key = prompt_key;
        let subscription = cx.subscribe(
            &modal,
            move |settings, _modal, event: &OnboardingAnswerEvent, cx| {
                match event {
                    OnboardingAnswerEvent::Save(option) => {
                        let option = option.as_ref().clone();
                        settings.update_prompt(&event_prompt_key, cx, |prompt| {
                            match prompt
                                .options
                                .iter_mut()
                                .find(|item| item.key == option.key)
                            {
                                Some(existing) => *existing = option,
                                None => prompt.options.push(option),
                            }
                        });
                    }
                    OnboardingAnswerEvent::Delete(option_key) => {
                        let option_key = option_key.clone();
                        settings.update_prompt(&event_prompt_key, cx, |prompt| {
                            prompt.options.retain(|item| item.key != option_key)
                        });
                    }
                    OnboardingAnswerEvent::Close => {}
                }
                settings.answer = None;
                cx.notify();
            },
        );
        self.answer = Some(OpenAnswer {
            modal,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn page_prompt_keys(&self) -> Vec<SharedString> {
        let pre_join = self.page == OnboardingPage::PreJoin;
        self.draft
            .iter()
            .flat_map(|draft| draft.prompts.iter())
            .filter(|prompt| prompt.in_onboarding == pre_join)
            .map(|prompt| SharedString::from(prompt.key.clone()))
            .collect()
    }

    fn begin_drag(
        &mut self,
        prompt_key: &str,
        position: Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.sortable
            .begin(SharedString::from(prompt_key.to_owned()), position);
        cx.notify();
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let keys = self.page_prompt_keys();
        if let Some(drop) = self.sortable.release(&keys, now) {
            let moved = drop.is_move();
            if moved {
                let active_key = keys[drop.old_index].to_string();
                let over_key = keys[drop.new_index].to_string();
                self.update_draft(cx, |draft| {
                    let old_index = draft
                        .prompts
                        .iter()
                        .position(|prompt| prompt.key == active_key);
                    let new_index = draft
                        .prompts
                        .iter()
                        .position(|prompt| prompt.key == over_key);
                    if let (Some(old_index), Some(new_index)) = (old_index, new_index) {
                        let prompt = draft.prompts.remove(old_index);
                        draft.prompts.insert(new_index, prompt);
                    }
                });
            }
            self.sortable
                .settle(drop, moved, DropAnimation::SnapWhenMoved, now);
        }
        cx.notify();
    }

    fn drag_layers(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = Instant::now();
        let mut layers: Vec<AnyElement> = self.sortable.animation_frames(now).into_iter().collect();
        if self.sortable.is_capturing() {
            let move_settings = cx.weak_entity();
            let up_settings = cx.weak_entity();
            layers.push(pointer_capture(
                move |position, _window, cx| {
                    let _ = move_settings.update(cx, |settings, cx| {
                        settings.sortable.move_to(position);
                        cx.notify();
                    });
                },
                move |_window, cx| {
                    let _ = up_settings.update(cx, |settings, cx| settings.end_drag(cx));
                },
            ));
        }
        layers
    }

    fn question_card(
        &self,
        prompt: &OnboardingPromptDraft,
        number: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let key = prompt.key.clone();
        let collapsed = self.collapsed.contains(&key);
        let number_label = t_args("space:onboarding.question.number", &[("number", &number)]);
        let heading = if collapsed && !prompt.title.trim().is_empty() {
            format!("{number_label} · {}", prompt.title)
        } else {
            number_label
        };
        let toggle_label = if collapsed {
            t("space:onboarding.question.expand")
        } else {
            t("space:onboarding.question.collapse")
        };
        let drag_key = key.clone();
        let delete_key = key.clone();
        let collapse_key = key.clone();
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .id(SharedString::from(format!(
                        "onboarding-question-drag-{key}"
                    )))
                    .flex()
                    .cursor_grab()
                    .opacity(HANDLE_OPACITY)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |settings, event: &gpui::MouseDownEvent, _window, cx| {
                            cx.stop_propagation();
                            settings.begin_drag(&drag_key, event.position, cx);
                        }),
                    )
                    .child(Icon::new(IconName::DotsSixVertical).size(px(HANDLE_SIZE))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .child(
                Tooltip::new(
                    SharedString::from(format!("onboarding-question-delete-tip-{key}")),
                    crate::components::tooltip::props(t("space:onboarding.question.delete")),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("onboarding-question-delete-{key}")),
                        Icon::new(IconName::Trash).weight(Weight::Fill),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            color: Color::Danger.into(),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(t("space:onboarding.question.delete"))
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| {
                            let delete_key = delete_key.clone();
                            settings.update_draft(cx, |draft| {
                                draft.prompts.retain(|prompt| prompt.key != delete_key)
                            });
                        },
                    )),
                ),
            )
            .child(
                Tooltip::new(
                    SharedString::from(format!("onboarding-question-collapse-tip-{key}")),
                    crate::components::tooltip::props(toggle_label.clone()),
                )
                .child(
                    IconButton::new(
                        SharedString::from(format!("onboarding-question-collapse-{key}")),
                        Icon::new(if collapsed {
                            IconName::CaretDown
                        } else {
                            IconName::CaretUp
                        })
                        .weight(Weight::Bold),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            color: Color::Neutral.into(),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .aria_label(toggle_label)
                    .on_click(cx.listener(
                        move |settings, _event, _window, cx| {
                            if !settings.collapsed.remove(&collapse_key) {
                                settings.collapsed.insert(collapse_key.clone());
                            }
                            cx.notify();
                        },
                    )),
                ),
            );
        let body = (!collapsed).then(|| {
            let input = self
                .prompt_inputs
                .get(&key)
                .map(|prompt_input| prompt_input.input.clone());
            let mut tiles: Vec<AnyElement> = {
                let state = self.client_state.read(cx);
                prompt
                    .options
                    .iter()
                    .map(|option| {
                        let settings = cx.weak_entity();
                        let prompt_key = key.clone();
                        let edit_option = option.clone();
                        onboarding_answer_tile(
                            SharedString::from(format!("onboarding-answer-{}", option.key)),
                            OnboardingAnswerTileProps {
                                title: option.title.clone().into(),
                                description: (!option.description.is_empty())
                                    .then(|| option.description.clone().into()),
                                icon: forum_tag_emoji(
                                    option.emoji_id.as_deref(),
                                    option.emoji_unicode.as_deref(),
                                    ANSWER_EMOJI_SIZE,
                                    state,
                                    &self.rest,
                                ),
                                selected: false,
                                dashed: false,
                                disabled: false,
                                role: None,
                                on_click: Rc::new(move |window, cx| {
                                    let prompt_key = prompt_key.clone();
                                    let option = edit_option.clone();
                                    let _ = settings.update(cx, |settings, cx| {
                                        settings.open_answer(prompt_key, option, false, window, cx)
                                    });
                                }),
                            },
                            cx,
                        )
                    })
                    .collect()
            };
            if prompt.options.len() < ONBOARDING_MAX_OPTIONS {
                let settings = cx.weak_entity();
                let prompt_key = key.clone();
                tiles.push(onboarding_answer_tile(
                    SharedString::from(format!("onboarding-answer-add-{key}")),
                    OnboardingAnswerTileProps {
                        title: t("space:onboarding.question.addAnswer").into(),
                        description: None,
                        icon: Some(
                            Icon::new(IconName::PlusCircle)
                                .weight(Weight::Fill)
                                .size(px(ADD_ANSWER_ICON_SIZE))
                                .into_any_element(),
                        ),
                        selected: false,
                        dashed: true,
                        disabled: false,
                        role: None,
                        on_click: Rc::new(move |window, cx| {
                            let prompt_key = prompt_key.clone();
                            let _ = settings.update(cx, |settings, cx| {
                                settings.open_answer(prompt_key, empty_option(), true, window, cx)
                            });
                        }),
                    },
                    cx,
                ));
            }
            let multiple_key = key.clone();
            let required_key = key.clone();
            let required = prompt.in_onboarding.then(|| {
                Checkbox::new(
                    SharedString::from(format!("onboarding-question-required-{key}")),
                    CheckboxProps {
                        size: SizeValue::Size(Size::Sm),
                        checked: prompt.required,
                        ..CheckboxProps::default()
                    },
                )
                .label(t("space:onboarding.question.required"))
                .on_change({
                    let settings = cx.weak_entity();
                    move |_checked, _window, cx| {
                        let _ = settings.update(cx, |settings, cx| {
                            settings.update_prompt(&required_key, cx, |prompt| {
                                prompt.required = !prompt.required
                            });
                        });
                    }
                })
            });
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .children(input.map(|input| {
                    Input::new(
                        SharedString::from(format!("onboarding-question-title-{key}")),
                        &input,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                }))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t_args(
                            "space:onboarding.question.availableAnswers",
                            &[
                                ("current", &prompt.options.len()),
                                ("max", &ONBOARDING_MAX_OPTIONS),
                            ],
                        )),
                )
                .child(onboarding_answer_grid(Some(ANSWER_COLUMNS), tiles))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_x(theme_spacing(3.0))
                        .gap_y(theme_spacing(1.5))
                        .child(
                            Checkbox::new(
                                SharedString::from(format!("onboarding-question-multiple-{key}")),
                                CheckboxProps {
                                    size: SizeValue::Size(Size::Sm),
                                    checked: !prompt.single_select,
                                    ..CheckboxProps::default()
                                },
                            )
                            .label(t("space:onboarding.question.allowMultiple"))
                            .on_change({
                                let settings = cx.weak_entity();
                                move |_checked, _window, cx| {
                                    let _ = settings.update(cx, |settings, cx| {
                                        settings.update_prompt(&multiple_key, cx, |prompt| {
                                            prompt.single_select = !prompt.single_select
                                        });
                                    });
                                }
                            }),
                        )
                        .children(required),
                )
        });
        let touched = !prompt.title.trim().is_empty() || !prompt.options.is_empty();
        let incomplete = (touched && !is_prompt_complete(prompt)).then(|| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(danger)
                .child(t("space:onboarding.question.incomplete"))
        });
        settings_card(cx)
            .gap(theme_spacing(2.0))
            .child(header)
            .children(body)
            .children(incomplete)
            .into_any_element()
    }

    fn question_list(
        &self,
        in_onboarding: bool,
        number_offset: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(draft) = self.draft.as_ref() else {
            return div().into_any_element();
        };
        let prompts: Vec<OnboardingPromptDraft> = draft
            .prompts
            .iter()
            .filter(|prompt| prompt.in_onboarding == in_onboarding)
            .cloned()
            .collect();
        let total_prompts = draft.prompts.len();
        let now = Instant::now();
        let keys: Vec<SharedString> = prompts
            .iter()
            .map(|prompt| SharedString::from(prompt.key.clone()))
            .collect();
        let offsets = self.sortable.offsets(&keys, now);
        let dragging = self.sortable.dragging_key().cloned();
        let cards: Vec<AnyElement> = prompts
            .iter()
            .enumerate()
            .map(|(index, prompt)| {
                let card = self.question_card(prompt, number_offset + index + 1, cx);
                div()
                    .relative()
                    .top(offsets.get(index).map_or(px(0.0), |offset| offset.y))
                    .when(dragging.as_ref() == Some(&keys[index]), |row| {
                        row.opacity(DRAGGING_OPACITY)
                    })
                    .child(card)
                    .child(self.sortable.measure(index, keys.len(), now))
                    .into_any_element()
            })
            .collect();
        let add = (total_prompts < ONBOARDING_MAX_PROMPTS).then(|| {
            let settings = cx.weak_entity();
            dashed_add_button(
                SharedString::from(format!("onboarding-add-question-{in_onboarding}")),
                t("space:onboarding.settings.addQuestion"),
                self.saving,
                move |_window, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.update_draft(cx, |draft| {
                            draft.prompts.push(empty_prompt(in_onboarding))
                        });
                    });
                },
                cx,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.0))
                    .children(cards),
            )
            .children(add)
            .into_any_element()
    }

    fn pre_join_page(
        &self,
        draft: &OnboardingDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (counts, groups, viewable) = {
            let state = self.client_state.read(cx);
            let counts = requirement_counts(state, &self.space_id, draft);
            let groups = group_onboarding_channels(state, &self.space_id);
            let viewable: HashSet<String> = state
                .spaces
                .iter()
                .find(|space| space.id == self.space_id)
                .map(|space| {
                    groups
                        .iter()
                        .flat_map(|group| group.channels.iter())
                        .filter(|channel| everyone_can_view(state, space, channel))
                        .map(|channel| channel.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            (counts, groups, viewable)
        };
        let advanced = settings_toggle_row_with(
            "onboarding-advanced-mode",
            ToggleRowProps {
                title: t("space:onboarding.settings.advancedMode").into(),
                description: Some(t("space:onboarding.settings.advancedModeDescription").into()),
                checked: draft.mode == ONBOARDING_MODE_ADVANCED,
                disabled: self.saving,
                before_switch: None,
                description_danger: None,
            },
            {
                let settings = cx.weak_entity();
                move |checked, _window, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.update_draft(cx, |draft| {
                            draft.mode = if checked {
                                ONBOARDING_MODE_ADVANCED
                            } else {
                                ONBOARDING_MODE_DEFAULT
                            };
                        });
                    });
                }
            },
            cx,
        )
        .into_any_element();
        let requirements = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(requirement_line(
                counts.visible_met(),
                t_args(
                    "space:onboarding.settings.requirementVisible",
                    &[
                        ("current", &counts.visible),
                        ("required", &ONBOARDING_MIN_DEFAULT_CHANNELS),
                    ],
                ),
                cx,
            ))
            .child(requirement_line(
                counts.sendable_met(),
                t_args(
                    "space:onboarding.settings.requirementSendable",
                    &[
                        ("current", &counts.sendable),
                        ("required", &ONBOARDING_MIN_SENDABLE_CHANNELS),
                    ],
                ),
                cx,
            ))
            .into_any_element();
        let change_settings = cx.weak_entity();
        let defaults = onboarding_default_channels(
            DefaultChannelsProps {
                groups: groups.clone(),
                viewable,
                selected: draft.default_channel_ids.clone(),
                on_change: Rc::new(move |mut ids, _window, cx| {
                    ids.truncate(ONBOARDING_MAX_DEFAULT_CHANNELS);
                    let _ = change_settings.update(cx, |settings, cx| {
                        settings.update_draft(cx, |draft| draft.default_channel_ids = ids);
                    });
                }),
            },
            window,
            cx,
        );
        let summary = onboarding_channel_summary(
            &groups,
            &draft.default_channel_ids,
            counts.sendable,
            window,
            cx,
        );
        let scroll = self.settings.read(cx).scroll().clone();
        let summary = sticky_column("onboarding-channel-summary", &scroll, summary, window, cx);
        let questions = self.question_list(true, 0, cx);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .child(back_button(self.page_action(OnboardingPage::Overview, cx)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(theme_spacing(4.0))
                            .child(page_header(
                                Some(t("space:onboarding.settings.defaultChannels")),
                                t("space:onboarding.settings.defaultChannelsDescription"),
                                Some(preview_link(self.preview_action(cx))),
                                cx,
                            ))
                            .child(settings_section("", vec![requirements, advanced], cx))
                            .child(defaults)
                            .child(muted_divider(cx))
                            .child(page_header(
                                Some(t("space:onboarding.settings.preJoinQuestions")),
                                t("space:onboarding.settings.preJoinQuestionsDescription"),
                                None,
                                cx,
                            ))
                            .child(questions),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(SUMMARY_WIDTH))
                            .child(summary),
                    ),
            )
            .into_any_element()
    }

    fn post_join_page(&self, draft: &OnboardingDraft, cx: &mut Context<Self>) -> AnyElement {
        let coverage = channel_coverage(self.client_state.read(cx), &self.space_id, draft);
        let pre_join_count = draft
            .prompts
            .iter()
            .filter(|prompt| prompt.in_onboarding)
            .count();
        let muted = cx.theme().typography.colors.muted;
        let coverage_section = (coverage.total > 0).then(|| {
            let missing = coverage.missing();
            let row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(3.0))
                .child(
                    div()
                        .flex_1()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(if missing == 0 {
                            t("space:onboarding.settings.coverageDone")
                        } else {
                            t_args(
                                "space:onboarding.settings.coverageMissing",
                                &[("number", &missing)],
                            )
                        }),
                )
                .child(LinearProgress::determinate(LinearProgressProps {
                    length: LinearProgressLength::Size(SizeValue::Pixels(COVERAGE_LENGTH)),
                    color: if missing == 0 {
                        Color::Success.into()
                    } else {
                        Color::Warning.into()
                    },
                    value: coverage.covered as f32 / coverage.total as f32 * 100.0,
                    ..LinearProgressProps::default()
                }))
                .into_any_element();
            settings_section("", vec![row], cx)
        });
        let questions = self.question_list(false, pre_join_count, cx);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .max_w(px(PAGE_MAX_WIDTH))
            .child(back_button(self.page_action(OnboardingPage::Overview, cx)))
            .child(page_header(
                Some(t("space:onboarding.settings.postJoinQuestions")),
                t("space:onboarding.settings.postJoinQuestionsDescription"),
                Some(preview_link(self.preview_action(cx))),
                cx,
            ))
            .children(coverage_section)
            .child(questions)
            .into_any_element()
    }

    fn overview_page(&self, draft: &OnboardingDraft, cx: &mut Context<Self>) -> AnyElement {
        let (counts, coverage) = {
            let state = self.client_state.read(cx);
            (
                requirement_counts(state, &self.space_id, draft),
                channel_coverage(state, &self.space_id, draft),
            )
        };
        let channels_ready = counts.channels_ready();
        let questions_ready = draft.prompts.iter().all(is_prompt_complete);
        let can_enable = channels_ready && questions_ready;
        let pre_join_count = draft
            .prompts
            .iter()
            .filter(|prompt| prompt.in_onboarding)
            .count();
        let warning = cx.theme().colors.warning;
        let enable = settings_toggle_row_with(
            "onboarding-enable",
            ToggleRowProps {
                title: t("space:onboarding.settings.enable").into(),
                description: Some(
                    if !draft.enabled && !can_enable {
                        t("space:onboarding.settings.requirementsNotMet")
                    } else {
                        t("space:onboarding.settings.enableDescription")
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
        let pre_join_action = self.page_action(OnboardingPage::PreJoin, cx);
        let pre_join = settings_action_row_with(
            ActionRowProps {
                id: "onboarding-pre-join".into(),
                title: t("space:onboarding.settings.preJoinTitle").into(),
                description: Some(ActionRowDescription::Text(
                    if channels_ready {
                        t_args(
                            "space:onboarding.settings.preJoinStatus",
                            &[
                                ("channels", &draft.default_channel_ids.len()),
                                ("questions", &pre_join_count),
                            ],
                        )
                    } else {
                        t("space:onboarding.settings.requirementsNotMet")
                    }
                    .into(),
                )),
                action_label: t("space:onboarding.settings.edit").into(),
                action_color: Some(Color::Neutral),
                action_disabled: false,
            },
            move |window, cx| pre_join_action(window, cx),
            cx,
        );
        let post_join_action = self.page_action(OnboardingPage::PostJoin, cx);
        let post_join = settings_action_row_with(
            ActionRowProps {
                id: "onboarding-post-join".into(),
                title: t("space:onboarding.settings.postJoinQuestions").into(),
                description: Some(ActionRowDescription::Text(
                    t_args(
                        "space:onboarding.settings.postJoinStatus",
                        &[("covered", &coverage.covered), ("total", &coverage.total)],
                    )
                    .into(),
                )),
                action_label: t("space:onboarding.settings.edit").into(),
                action_color: Some(Color::Neutral),
                action_disabled: false,
            },
            move |window, cx| post_join_action(window, cx),
            cx,
        );
        let guide_status = match space_guide_queries::space_guide(&self.space_id, cx) {
            Some(guide) if guide.enabled => t_args(
                "space:guide.settings.status",
                &[
                    ("todos", &guide.todos.len()),
                    ("resources", &guide.resources.len()),
                ],
            ),
            _ => t("space:guide.settings.statusOff"),
        };
        let guide_action = self.page_action(OnboardingPage::Guide, cx);
        let guide = settings_action_row_with(
            ActionRowProps {
                id: "onboarding-guide".into(),
                title: t("space:guide.title").into(),
                description: Some(ActionRowDescription::Text(guide_status.into())),
                action_label: t("space:onboarding.settings.edit").into(),
                action_color: Some(Color::Neutral),
                action_disabled: false,
            },
            move |window, cx| guide_action(window, cx),
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .max_w(px(PAGE_MAX_WIDTH))
            .child(page_header(
                None,
                t("space:onboarding.settings.intro"),
                Some(preview_link(self.preview_action(cx))),
                cx,
            ))
            .child(settings_section(
                "",
                vec![enable, pre_join, post_join, guide],
                cx,
            ))
            .children((!questions_ready).then(|| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(warning)
                    .child(t("space:onboarding.settings.incompleteQuestions"))
            }))
            .into_any_element()
    }

    pub fn render_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.draft.is_none() {
            self.seed(cx);
        }
        let Some(draft) = self.draft.clone() else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .p(theme_spacing(6.0))
                .child(CircularProgress::new(
                    "onboarding-settings-loading",
                    CircularProgressProps::default(),
                ))
                .into_any_element();
        };
        self.sync_prompt_inputs(window, cx);
        let dirty = self
            .baseline(cx)
            .is_some_and(|baseline| !same_draft(&draft, &baseline));
        if dirty {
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
                        let _ = reset.update(cx, |settings, cx| {
                            let baseline = settings.baseline(cx);
                            settings.set_draft(baseline);
                            cx.notify();
                        });
                    }),
                },
                cx,
            );
        }
        let page = match self.page {
            OnboardingPage::Overview => self.overview_page(&draft, cx),
            OnboardingPage::PreJoin => self.pre_join_page(&draft, window, cx),
            OnboardingPage::PostJoin => self.post_join_page(&draft, cx),
            OnboardingPage::Guide => {
                let onboarding_enabled = self.saved(cx).is_some_and(|saved| saved.enabled);
                match self.guide.as_ref().map(|guide| guide.settings.clone()) {
                    Some(guide) => guide.update(cx, |guide, cx| {
                        guide.render_page(onboarding_enabled, window, cx)
                    }),
                    None => div().into_any_element(),
                }
            }
        };
        let answer = self.answer.as_ref().map(|answer| answer.modal.clone());
        div()
            .flex()
            .flex_col()
            .child(page)
            .children(self.drag_layers(cx))
            .children(answer)
            .into_any_element()
    }
}
