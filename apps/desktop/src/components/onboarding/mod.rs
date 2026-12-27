pub mod discord_button;
pub mod language_select;
pub mod legal_consent;
pub mod onboarding_frame;
pub mod onboarding_heading;
pub mod onboarding_progress;
pub mod profile_nudge;
pub mod steps;
pub mod suggested_space_row;

use std::collections::HashSet;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, Entity, EventEmitter, FocusHandle,
    Focusable, KeyDownEvent, SharedString, Subscription, Task, WeakEntity, Window, div, prelude::*,
    px,
};
use mutualzz_client::onboarding::{OnboardingStep, onboarding_steps};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{Opcode, User};
use mutualzz_ui::{Button, ButtonProps, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::profile::editor::utils::profile_editor::ProfileDraft;
use crate::components::user_settings::pages::user::discord_import_settings::has_pending_guild;
use crate::routes::authenticated::ChatView;
use onboarding_frame::{DEFAULT_WIDTH, OnboardingFrameProps, content_width, onboarding_frame};
use onboarding_progress::{ProgressStep, onboarding_progress};

pub const CODE_LENGTH: usize = 6;
pub const DISPLAY_NAME_MAX_LENGTH: usize = 32;
pub const PRONOUNS_MAX_LENGTH: usize = 32;
const STEP_TRANSITION: Duration = Duration::from_millis(150);
const STEP_OFFSET: f32 = 24.0;
const CONTENT_OVERHANG: f32 = 3.0;
const CONTENT_PADDING_BLOCK: f32 = 1.0;

pub struct OnboardingClosed;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarModal {
    Upload,
    Draw,
    Avatars,
}

pub struct StepContent {
    pub description: Option<String>,
    pub content: Option<AnyElement>,
    pub can_save: bool,
}

pub struct OnboardingView {
    pub(crate) rest: RestClient,
    pub(crate) chat: WeakEntity<ChatView>,
    pub(crate) client_state: Entity<ClientState>,
    steps: Vec<OnboardingStep>,
    step_index: usize,
    exiting_index: Option<usize>,
    has_moved: bool,
    exit_task: Task<()>,
    direction: f32,
    is_rerun: bool,
    moving: bool,
    saving: bool,
    focus_handle: FocusHandle,
    pub(crate) error: Option<SharedString>,
    pub(crate) code: Entity<InputState>,
    pub(crate) new_email: Entity<InputState>,
    pub(crate) editing_email: bool,
    pub(crate) cooldown: u32,
    pub(crate) sending_code: bool,
    pub(crate) changing_email: bool,
    pub(crate) cooldown_task: Task<()>,
    pub(crate) draft: Option<ProfileDraft>,
    pub(crate) display_name: Entity<InputState>,
    pub(crate) pronouns: Entity<InputState>,
    pub(crate) opened_at: std::time::Instant,
    pub(crate) uploading_banner: bool,
    pub(crate) avatar_modal: Option<AvatarModal>,
    pub(crate) importing: bool,
    pub(crate) discovery_requested: bool,
    pub(crate) joining_spaces: HashSet<String>,
    pub(crate) joined_spaces: HashSet<String>,
    pub(crate) bio_focus_request: u64,
    pub(crate) privacy_viewer: steps::privacy_step::PreviewViewer,
    pub(crate) privacy_composer:
        Option<Entity<crate::components::profile::popout_composer::PopoutComposer>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OnboardingClosed> for OnboardingView {}

impl Focusable for OnboardingView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl OnboardingView {
    pub fn new(
        rest: RestClient,
        chat: WeakEntity<ChatView>,
        client_state: Entity<ClientState>,
        user: &User,
        is_rerun: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let steps = onboarding_steps(user);
        let step_index = client_state
            .read(cx)
            .onboarding_step()
            .and_then(|current| steps.iter().position(|step| *step == current))
            .unwrap_or(0);
        let code = cx.new(|cx| InputState::new(cx).with_max_length(CODE_LENGTH));
        let new_email = cx.new(InputState::new);
        let display_name = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(DISPLAY_NAME_MAX_LENGTH)
                .with_placeholder(user.username.clone())
        });
        let pronouns = cx.new(|cx| {
            InputState::new(cx)
                .with_max_length(PRONOUNS_MAX_LENGTH)
                .with_placeholder(t("settings:profile.editor.pronounsPlaceholder"))
        });
        let mut subscriptions = Vec::new();
        for input in [&code, &new_email] {
            subscriptions.push(cx.subscribe(
                input,
                |view, _input, _event: &InputStateEvent, cx| {
                    view.error = None;
                    cx.notify();
                },
            ));
        }
        for input in [&display_name, &pronouns] {
            subscriptions.push(cx.subscribe(
                input,
                |view, _input, _event: &InputStateEvent, cx| {
                    let pronouns = view.pronouns.read(cx).text().to_owned();
                    if let Some(draft) = view.draft.as_mut() {
                        draft.pronouns = pronouns;
                    }
                    cx.notify();
                },
            ));
        }
        subscriptions.push(cx.observe(&client_state, |_view, _state, cx| cx.notify()));
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            rest,
            chat,
            client_state,
            steps,
            step_index,
            exiting_index: None,
            has_moved: false,
            exit_task: Task::ready(()),
            direction: 1.0,
            is_rerun,
            moving: false,
            saving: false,
            focus_handle,
            error: None,
            code,
            new_email,
            editing_email: false,
            cooldown: 0,
            sending_code: false,
            changing_email: false,
            cooldown_task: Task::ready(()),
            draft: None,
            display_name,
            pronouns,
            opened_at: std::time::Instant::now(),
            uploading_banner: false,
            avatar_modal: None,
            importing: has_pending_guild(cx),
            discovery_requested: false,
            joining_spaces: HashSet::new(),
            joined_spaces: HashSet::new(),
            bio_focus_request: 0,
            privacy_viewer: steps::privacy_step::PreviewViewer::default(),
            privacy_composer: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn is_rerun(&self) -> bool {
        self.is_rerun
    }

    pub fn show_import(&mut self, cx: &mut Context<Self>) {
        self.importing = true;
        cx.notify();
    }

    pub(crate) fn account(&self, cx: &App) -> Option<User> {
        self.client_state.read(cx).current_user.clone()
    }

    fn current_step(&self) -> OnboardingStep {
        self.steps
            .get(self.step_index)
            .copied()
            .unwrap_or(OnboardingStep::Profile)
    }

    fn shown_index(&self) -> usize {
        self.exiting_index.unwrap_or(self.step_index)
    }

    fn shown_step(&self) -> OnboardingStep {
        self.steps
            .get(self.shown_index())
            .copied()
            .unwrap_or(OnboardingStep::Profile)
    }

    fn is_busy(&self) -> bool {
        self.moving || self.saving
    }

    fn is_locked(&self) -> bool {
        self.is_busy() || self.exiting_index.is_some()
    }

    fn show_step(&mut self, step: OnboardingStep, window: &mut Window, cx: &mut Context<Self>) {
        let Some(next_index) = self.steps.iter().position(|option| *option == step) else {
            return;
        };
        self.direction = if next_index > self.step_index {
            1.0
        } else {
            -1.0
        };
        let previous_index = std::mem::replace(&mut self.step_index, next_index);
        self.has_moved = true;
        if mutualzz_ui::reduced_motion() {
            self.enter_step(window, cx);
            return;
        }
        self.exiting_index = Some(previous_index);
        self.exit_task = cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(STEP_TRANSITION).await;
            let _ = view.update_in(cx, |view, window, cx| view.enter_step(window, cx));
        });
        cx.notify();
    }

    fn enter_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.exiting_index = None;
        self.error = None;
        self.draft = None;
        self.editing_email = false;
        window.focus(&self.focus_handle.clone(), cx);
        cx.notify();
    }

    fn move_to(
        &mut self,
        step: Option<OnboardingStep>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.moving || self.exiting_index.is_some() {
            return;
        }
        if self.is_rerun {
            match step {
                Some(step) => self.show_step(step, window, cx),
                None => cx.emit(OnboardingClosed),
            }
            return;
        }
        self.moving = true;
        cx.notify();
        let request = crate::stores::gateway_requests::request(
            Opcode::OnboardingUpdate,
            serde_json::json!({ "step": step.map(OnboardingStep::as_str) }),
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.moving = false;
                match result {
                    Ok(ack) => {
                        let acked = ack
                            .get("step")
                            .and_then(serde_json::Value::as_str)
                            .and_then(OnboardingStep::parse);
                        view.client_state.update(cx, |state, cx| {
                            state.set_onboarding_step(acked);
                            cx.notify();
                        });
                        if let Some(step) = step {
                            view.show_step(step, window, cx);
                        }
                    }
                    Err(_message) => crate::components::toast::show_error(
                        t("settings:onboarding.saveFailed"),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let previous = self
            .step_index
            .checked_sub(1)
            .and_then(|index| self.steps.get(index))
            .copied();
        if let Some(previous) = previous {
            self.move_to(Some(previous), window, cx);
        }
    }

    fn go_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.steps.get(self.step_index + 1).copied();
        self.move_to(next, window, cx);
    }

    fn can_save(&self, cx: &App) -> bool {
        match self.current_step() {
            OnboardingStep::Verify => self.can_verify(cx),
            OnboardingStep::Profile => self.draft.is_some() && !self.uploading_banner,
            _ => true,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_locked() || !self.can_save(cx) {
            return;
        }
        let save = match self.current_step() {
            OnboardingStep::Verify => self.save_verify(cx),
            OnboardingStep::Profile => self.save_profile(cx),
            _ => None,
        };
        let Some(save) = save else {
            self.go_next(window, cx);
            return;
        };
        self.saving = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            let result = save.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.saving = false;
                match result {
                    Ok(()) => view.go_next(window, cx),
                    Err(message) => view.error = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn handle_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = |input: &Entity<InputState>, window: &Window, cx: &App| {
            input.focus_handle(cx).is_focused(window)
        };
        if focused(&self.new_email, window, cx) {
            self.change_email(cx);
            return;
        }
        let submits = [&self.code, &self.display_name, &self.pronouns]
            .into_iter()
            .any(|input| focused(input, window, cx));
        if submits {
            self.submit(window, cx);
        }
    }

    fn step_content(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StepContent {
        match self.shown_step() {
            OnboardingStep::Verify => self.verify_step(window, cx),
            OnboardingStep::Profile => self.profile_step(window, cx),
            OnboardingStep::Look => self.look_step(width, window, cx),
            OnboardingStep::Spaces => self.spaces_step(window, cx),
            OnboardingStep::Privacy => self.privacy_step(window, cx),
        }
    }

    fn step_width(&self) -> f32 {
        match self.current_step() {
            OnboardingStep::Profile | OnboardingStep::Privacy => 960.0,
            OnboardingStep::Look | OnboardingStep::Spaces => 760.0,
            OnboardingStep::Verify => DEFAULT_WIDTH,
        }
    }

    fn footer_buttons(&self, can_save: bool, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.is_busy();
        let is_last = self.shown_index() + 1 == self.steps.len();
        let plain = |id: &'static str, label: String| {
            Button::new(
                id,
                label,
                ButtonProps {
                    variant: Variant::Plain,
                    disabled: busy,
                    ..button::default_props()
                },
            )
        };
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_between()
            .child(if self.shown_index() == 0 {
                div().into_any_element()
            } else {
                plain("onboarding-back", t("common:back"))
                    .on_click(cx.listener(|view, _event, window, cx| view.go_back(window, cx)))
                    .into_any_element()
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.5))
                    .child(
                        plain("onboarding-skip", t("settings:onboarding.skip")).on_click(
                            cx.listener(|view, _event, window, cx| {
                                if !view.is_locked() {
                                    view.go_next(window, cx);
                                }
                            }),
                        ),
                    )
                    .child(
                        Button::new(
                            "onboarding-next",
                            if is_last {
                                t("common:finish")
                            } else {
                                t("settings:onboarding.next")
                            },
                            ButtonProps {
                                color: Color::Primary.into(),
                                variant: Variant::Solid,
                                loading: busy,
                                disabled: busy || !can_save,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|view, _event, window, cx| view.submit(window, cx))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for OnboardingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = self.current_step();
        let shown_step = self.shown_step();
        let width = self.step_width();
        let inner_width = content_width(width, window);
        let StepContent {
            description,
            content,
            can_save,
        } = self.step_content(inner_width, window, cx);
        let buttons = self.footer_buttons(can_save, cx);
        let scroll_id = SharedString::from(format!("onboarding-step-{}", shown_step.as_str()));
        let column = div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_shrink(1.0)
            .gap(theme_spacing(6.0))
            .children(description.map(|description| {
                div()
                    .flex_none()
                    .typography(TypographyLevel::BodyMd)
                    .child(description)
            }))
            .children(content.map(|content| {
                div()
                    .id(scroll_id)
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .flex_shrink(1.0)
                    .mx(-theme_spacing(CONTENT_OVERHANG))
                    .px(theme_spacing(CONTENT_OVERHANG))
                    .py(theme_spacing(CONTENT_PADDING_BLOCK))
                    .overflow_y_scroll()
                    .child(content)
            }))
            .child(buttons);
        let offset = STEP_OFFSET * self.direction;
        let animated = if mutualzz_ui::reduced_motion() || !self.has_moved {
            column.into_any_element()
        } else if self.exiting_index.is_some() {
            column
                .with_animation(
                    SharedString::from(format!("onboarding-exit-{}", shown_step.as_str())),
                    Animation::new(STEP_TRANSITION).with_easing(mutualzz_ui::css_ease_out),
                    |column, progress| column.opacity(1.0 - progress),
                )
                .into_any_element()
        } else {
            column
                .with_animation(
                    SharedString::from(format!("onboarding-enter-{}", step.as_str())),
                    Animation::new(STEP_TRANSITION).with_easing(mutualzz_ui::css_ease_out),
                    move |column, progress| {
                        column.opacity(progress).left(px(offset * (1.0 - progress)))
                    },
                )
                .into_any_element()
        };
        let progress_steps: Vec<ProgressStep> = (!self.is_rerun)
            .then_some(ProgressStep::Account)
            .into_iter()
            .chain(self.steps.iter().copied().map(ProgressStep::Step))
            .collect();
        let header = onboarding_progress(&progress_steps, ProgressStep::Step(step), cx);
        let footer = Button::new(
            "onboarding-finish-later",
            if self.is_rerun {
                t("common:close")
            } else {
                t("settings:onboarding.finishLater")
            },
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Plain,
                disabled: self.moving,
                ..button::default_props()
            },
        )
        .on_click(cx.listener(|view, _event, window, cx| view.move_to(None, window, cx)))
        .into_any_element();
        let frame = onboarding_frame(
            OnboardingFrameProps {
                header: Some(header),
                footer: Some(footer),
                width,
                scrollable: false,
                signed_in: true,
            },
            animated,
            window,
            cx,
        );
        let avatar_modal = self.avatar_modal_element(window, cx);
        div()
            .relative()
            .flex()
            .flex_1()
            .size_full()
            .min_w_0()
            .min_h_0()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" {
                    view.handle_enter(window, cx);
                }
            }))
            .child(frame)
            .children(avatar_modal)
    }
}
