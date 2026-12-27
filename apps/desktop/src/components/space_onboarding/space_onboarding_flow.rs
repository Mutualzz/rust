use mutualzz_i18n::{t, t_args};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Context, Entity, EventEmitter, FontWeight, ObjectFit,
    SharedString, StyledImage, Task, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_guide::{SPACE_GUIDE_STALE_SECS, space_guide_query_key};
use mutualzz_client::space_onboarding::{
    ONBOARDING_STALE_SECS, OnboardingSession, SpaceOnboarding, first_onboarding_channel,
    onboarding_query_key, onboarding_role_names,
};
use mutualzz_client::space_rules::{SpaceRules, space_rules_query_key};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    parse_css_color, theme_spacing, with_alpha,
};

use super::onboarding_prompt_answers::{
    OnboardingPromptAnswersProps, PromptAnswerOption, onboarding_prompt_answers,
};
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::paper::{self, paper};
use crate::components::space::space_icon::space_icon;
use crate::components::space_rules::space_rules_list::space_rules_list;
use crate::components::space_rules::space_rules_modal::ensure_space_rules;
use crate::stores::query_client;

const CARD_WIDTH: f32 = 800.0;
const CARD_HEIGHT: f32 = 640.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 4;
const SPLASH_DURATION: Duration = Duration::from_millis(2200);
const SPLASH_ICON_SIZE: f32 = 160.0;
const SPLASH_FADE: Duration = Duration::from_millis(500);
const CARD_FADE: Duration = Duration::from_millis(400);
const FADE_DISTANCE: f32 = 12.0;
const BANNER_BLUR: f32 = 48.0;
const BANNER_SCALE: f32 = 1.2;
const BANNER_OPACITY: f32 = 0.7;
const BACKDROP_ALPHA: u8 = 35;
const PREVIEW_BAR_ALPHA: u8 = 22;
const FOOTER_ALPHA: u8 = 8;
const ANSWER_EMOJI_SIZE: f32 = 24.0;
const ANSWER_COLUMNS: u16 = 2;

pub enum SpaceOnboardingEvent {
    Finished {
        channel_id: Option<String>,
        show_guide: bool,
    },
    ExitPreview,
}

pub struct SpaceOnboardingFlow {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    onboarding: SpaceOnboarding,
    session: OnboardingSession,
    preview: bool,
    splash_visible: bool,
    agreed_to_rules: bool,
    finishing: bool,
    rules_requested: bool,
    _splash_timer: Option<Task<()>>,
}

impl EventEmitter<SpaceOnboardingEvent> for SpaceOnboardingFlow {}

impl SpaceOnboardingFlow {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        onboarding: SpaceOnboarding,
        preview: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut flow = Self {
            rest,
            client_state,
            space_id,
            onboarding,
            session: OnboardingSession::default(),
            preview,
            splash_visible: false,
            agreed_to_rules: false,
            finishing: false,
            rules_requested: false,
            _splash_timer: None,
        };
        flow.start_splash(cx);
        flow
    }

    pub fn set_onboarding(&mut self, onboarding: &SpaceOnboarding) {
        if self.onboarding != *onboarding {
            self.onboarding = onboarding.clone();
        }
    }

    fn start_splash(&mut self, cx: &mut Context<Self>) {
        if self.total_steps(cx) == 0 || !self.session.is_fresh() {
            return;
        }
        self.splash_visible = true;
        self._splash_timer = Some(cx.spawn(async move |flow, cx| {
            cx.background_executor().timer(SPLASH_DURATION).await;
            let _ = flow.update(cx, |flow, cx| flow.hide_splash(cx));
        }));
    }

    fn hide_splash(&mut self, cx: &mut Context<Self>) {
        if !self.splash_visible {
            return;
        }
        self.splash_visible = false;
        self._splash_timer = None;
        cx.notify();
    }

    fn has_rules_step(&self, cx: &gpui::App) -> bool {
        let state = self.client_state.read(cx);
        let screening = state
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .and_then(|space| space.rules_screening_enabled)
            .unwrap_or(false);
        screening
            && (self.preview
                || state
                    .own_space_member(&self.space_id)
                    .is_some_and(|member| {
                        member.has_flag(mutualzz_protocol::MEMBER_FLAG_PENDING_RULES)
                    }))
    }

    fn total_steps(&self, cx: &gpui::App) -> usize {
        self.onboarding.join_prompts().len() + usize::from(self.has_rules_step(cx))
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.finishing {
            return;
        }
        let accept_rules = self.has_rules_step(cx);
        self.finishing = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let option_ids = self.session.selected_option_ids();
        let task = Tokio::spawn_result(cx, async move {
            let updated = rest.put_member_onboarding(&space_id, &option_ids).await?;
            if accept_rules {
                rest.accept_space_rules(&space_id).await?;
            }
            let guide = if updated.enabled {
                rest.space_guide(&space_id).await.ok()
            } else {
                None
            };
            anyhow::Ok((updated, guide))
        });
        cx.spawn(async move |flow, cx| {
            let result = task.await;
            let _ = flow.update(cx, |flow, cx| {
                flow.finishing = false;
                match result {
                    Ok((updated, guide)) => {
                        let space_id = flow.space_id.clone();
                        let channel_id = flow.client_state.update(cx, |state, cx| {
                            state.mark_onboarding_completed(&space_id, accept_rules);
                            cx.notify();
                            first_onboarding_channel(state, &updated)
                        });
                        query_client::set_data(
                            &onboarding_query_key(&space_id),
                            updated,
                            QueryOptions::stale_after(Duration::from_secs(ONBOARDING_STALE_SECS)),
                            cx,
                        );
                        let show_guide = guide.as_ref().is_some_and(|guide| guide.enabled);
                        if let Some(guide) = guide {
                            query_client::set_data(
                                &space_guide_query_key(&space_id),
                                guide,
                                QueryOptions::stale_after(Duration::from_secs(
                                    SPACE_GUIDE_STALE_SECS,
                                )),
                                cx,
                            );
                        }
                        cx.emit(SpaceOnboardingEvent::Finished {
                            channel_id,
                            show_guide,
                        });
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
                            .unwrap_or_else(|| t("space:onboarding.flow.finishFailed"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn go_next(&mut self, can_continue: bool, is_last: bool, cx: &mut Context<Self>) {
        if !can_continue || self.finishing {
            return;
        }
        if !is_last {
            self.session.step_index += 1;
            cx.notify();
            return;
        }
        if self.preview {
            cx.emit(SpaceOnboardingEvent::ExitPreview);
        } else {
            self.finish(cx);
        }
    }

    fn preview_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let primary = cx.theme().colors.primary;
        div()
            .flex()
            .flex_row()
            .items_center()
            .px(theme_spacing(3.0))
            .py(theme_spacing(1.0))
            .flex_none()
            .bg(with_alpha(primary, PREVIEW_BAR_ALPHA))
            .child(
                div().flex().flex_row().flex_1().child(
                    Button::new(
                        "onboarding-preview-back",
                        t("space:onboarding.flow.backToSettings"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Outlined,
                            color: Color::Neutral.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ArrowLeft).weight(Weight::Bold))
                    .on_click(cx.listener(|_flow, _event, _window, cx| {
                        cx.emit(SpaceOnboardingEvent::ExitPreview)
                    })),
                ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_center()
                    .child(t("space:onboarding.flow.previewing")),
            )
            .child(div().flex_1())
            .into_any_element()
    }

    fn splash(&self, name: &str, icon_url: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let splash = div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme_spacing(2.0))
            .child(match icon_url {
                Some(icon_url) => img(icon_url)
                    .size(px(SPLASH_ICON_SIZE))
                    .rounded_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => space_icon(
                    "onboarding-splash-icon",
                    name,
                    None,
                    false,
                    SPLASH_ICON_SIZE,
                    cx,
                )
                .into_any_element(),
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .mt(theme_spacing(3.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyLg)
                            .child(t_args("space:onboarding.flow.welcome", &[("name", &name)])),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::H3)
                            .font_weight(FontWeight::BOLD)
                            .text_center()
                            .child(t("space:onboarding.flow.splashTitle")),
                    ),
            );
        fade_up(
            "onboarding-splash",
            SPLASH_FADE,
            false,
            splash.into_any_element(),
        )
    }

    fn step_header(&self, progress: String, required: bool, title: String, cx: &App) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .typography(TypographyLevel::BodySm)
                    .text_color(theme.typography.colors.muted)
                    .child(progress)
                    .when(required, |row| {
                        row.child(" · ").child(
                            div()
                                .text_color(theme.colors.primary)
                                .child(t("space:onboarding.flow.required")),
                        )
                    }),
            )
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .into_any_element()
    }
}

type App = gpui::App;

fn fade_up(id: &'static str, duration: Duration, fill: bool, element: AnyElement) -> AnyElement {
    if mutualzz_ui::reduced_motion() {
        return element;
    }
    div()
        .relative()
        .when(fill, |wrapper| wrapper.size_full())
        .child(element)
        .with_animation(
            SharedString::from(id),
            Animation::new(duration).with_easing(gpui::css_ease),
            |element, delta| {
                element
                    .opacity(delta)
                    .top(px(FADE_DISTANCE * (1.0 - delta)))
            },
        )
        .into_any_element()
}

impl Render for SpaceOnboardingFlow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let text_colors = theme.typography.colors;
        let has_rules_step = self.has_rules_step(cx);
        if has_rules_step && !self.rules_requested {
            self.rules_requested = true;
            ensure_space_rules(&self.rest, &self.space_id, cx);
        }
        let (space_name, icon_url, banner_url, banner_color, description) = {
            let state = self.client_state.read(cx);
            let space = state.spaces.iter().find(|space| space.id == self.space_id);
            (
                space.map(|space| space.name.clone()).unwrap_or_default(),
                space.and_then(|space| self.rest.space_icon_url(space)),
                space.and_then(|space| {
                    self.rest
                        .space_guide_banner_url(&space.id, space.guide_banner.as_deref())
                        .or_else(|| {
                            self.rest
                                .space_banner_url_for(&space.id, space.banner.as_deref())
                        })
                }),
                space.and_then(|space| space.banner_color.as_deref().and_then(parse_css_color)),
                space
                    .and_then(|space| space.description.clone())
                    .map(|description| description.trim().to_owned())
                    .filter(|description| !description.is_empty()),
            )
        };
        let prompts: Vec<_> = self
            .onboarding
            .join_prompts()
            .into_iter()
            .cloned()
            .collect();
        let total_steps = prompts.len() + usize::from(has_rules_step);
        let last_index = total_steps.saturating_sub(1);
        let step_index = self.session.step_index.min(last_index);
        let prompt = prompts.get(step_index).cloned();
        let on_rules_step = has_rules_step && step_index == prompts.len();
        let is_last = step_index == last_index;
        let prompt_answers: Vec<String> = prompt
            .as_ref()
            .map(|prompt| self.session.answers_for(&prompt.id).to_vec())
            .unwrap_or_default();
        let has_answer = if on_rules_step {
            self.agreed_to_rules
        } else {
            !prompt_answers.is_empty()
        };
        let can_continue = if on_rules_step {
            self.agreed_to_rules
        } else {
            prompt
                .as_ref()
                .is_none_or(|prompt| !prompt.required || has_answer)
        };
        let finishing = self.finishing;
        let progress = t_args(
            "space:onboarding.flow.progress",
            &[("current", &(step_index + 1)), ("total", &total_steps)],
        );
        let hint = if on_rules_step {
            None
        } else {
            prompt.as_ref().map(|prompt| {
                let role_names = onboarding_role_names(
                    self.client_state.read(cx),
                    &self.space_id,
                    prompt,
                    &prompt_answers,
                );
                match role_names.len() {
                    1 => t_args(
                        "space:onboarding.flow.receiveRole",
                        &[("role", &role_names[0])],
                    ),
                    0 if prompt.single_select => t("space:onboarding.flow.pickOne"),
                    0 => t("space:onboarding.flow.pickMany"),
                    _ => t_args(
                        "space:onboarding.flow.receiveRoles",
                        &[("roles", &role_names.join(", "))],
                    ),
                }
            })
        };
        let next_label = if is_last {
            format!("{} 🎉", t("common:finish"))
        } else if has_answer || prompt.as_ref().is_some_and(|prompt| prompt.required) {
            t("space:onboarding.flow.next")
        } else {
            t("space:onboarding.flow.skip")
        };

        let body: AnyElement = if on_rules_step {
            let rules =
                query_client::data::<SpaceRules>(&space_rules_query_key(&self.space_id), cx)
                    .map(|rules| rules.rules.clone())
                    .unwrap_or_default();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(3.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.muted)
                                .child(progress.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::H5)
                                .font_weight(FontWeight::BOLD)
                                .child(t("space:rules.stepTitle")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(text_colors.secondary)
                                .child(t("space:rules.stepBody")),
                        ),
                )
                .child(space_rules_list(&rules, cx))
                .child(
                    Checkbox::new(
                        "onboarding-rules-agree",
                        CheckboxProps {
                            checked: self.agreed_to_rules,
                            disabled: finishing,
                            ..CheckboxProps::default()
                        },
                    )
                    .label(t("space:rules.agree"))
                    .on_change({
                        let flow = cx.weak_entity();
                        move |checked, _window, cx| {
                            let _ = flow.update(cx, |flow, cx| {
                                flow.agreed_to_rules = checked;
                                cx.notify();
                            });
                        }
                    }),
                )
                .into_any_element()
        } else if let Some(prompt) = prompt.as_ref() {
            let header =
                self.step_header(progress.clone(), prompt.required, prompt.title.clone(), cx);
            let options = {
                let state = self.client_state.read(cx);
                prompt
                    .options
                    .iter()
                    .map(|option| PromptAnswerOption {
                        key: option.id.clone(),
                        title: option.title.clone(),
                        description: option.description.clone(),
                        icon: forum_tag_emoji(
                            option.emoji_id.as_deref(),
                            option.emoji_unicode.as_deref(),
                            ANSWER_EMOJI_SIZE,
                            state,
                            &self.rest,
                        ),
                    })
                    .collect()
            };
            let prompt_id = prompt.id.clone();
            let flow = cx.weak_entity();
            let answers = onboarding_prompt_answers(
                OnboardingPromptAnswersProps {
                    id: SharedString::from(format!("onboarding-prompt-{}", prompt.id)),
                    title: prompt.title.clone(),
                    dropdown: prompt.is_dropdown(),
                    single_select: prompt.single_select,
                    options,
                    selected: prompt_answers.clone(),
                    disabled: finishing,
                    columns: Some(ANSWER_COLUMNS),
                    on_change: Rc::new(move |selected, _window, cx| {
                        let _ = flow.update(cx, |flow, cx| {
                            flow.session.set_answer(&prompt_id, selected);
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
                .child(header)
                .child(answers)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(t_args(
                            "space:onboarding.flow.welcome",
                            &[("name", &space_name)],
                        )),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .text_color(text_colors.muted)
                        .child(
                            description
                                .unwrap_or_else(|| t("space:onboarding.flow.welcomeDescription")),
                        ),
                )
                .into_any_element()
        };

        let footer = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
            .px(theme_spacing(2.5))
            .py(theme_spacing(2.5))
            .flex_none()
            .bg(with_alpha(colors.neutral, FOOTER_ALPHA))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .when(step_index > 0, |row| {
                        row.child(
                            Button::new(
                                "onboarding-back",
                                t("common:back"),
                                ButtonProps {
                                    variant: Variant::Outlined,
                                    color: Color::Neutral.into(),
                                    disabled: finishing,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::ArrowLeft).weight(Weight::Bold))
                            .on_click(cx.listener(
                                move |flow, _event, _window, cx| {
                                    flow.session.step_index = step_index.saturating_sub(1);
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .children(hint.map(|hint| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(text_colors.muted)
                    .child(hint)
            }))
            .child({
                let button = Button::new(
                    "onboarding-next",
                    next_label,
                    ButtonProps {
                        color: if has_answer {
                            Color::Primary.into()
                        } else {
                            Color::Neutral.into()
                        },
                        variant: if has_answer {
                            Variant::Solid
                        } else {
                            Variant::Outlined
                        },
                        loading: finishing,
                        disabled: !can_continue || finishing,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(move |flow, _event, _window, cx| {
                    flow.go_next(can_continue, is_last, cx)
                }));
                if is_last {
                    button
                } else {
                    button.end_decorator(Icon::new(IconName::ArrowRight).weight(Weight::Bold))
                }
            });

        let card = paper(
            PaperProps {
                elevation: CARD_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .relative()
        .flex_col()
        .w_full()
        .max_w(px(CARD_WIDTH))
        .h_full()
        .max_h(px(CARD_HEIGHT))
        .rounded(px(CARD_RADIUS))
        .overflow_hidden()
        .child(
            div()
                .id("onboarding-card-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(theme_spacing(12.0))
                .pt(theme_spacing(10.0))
                .pb(theme_spacing(4.0))
                .gap(theme_spacing(3.0))
                .child(body),
        )
        .child(footer);

        let splash_visible = self.splash_visible;
        let content = if splash_visible {
            self.splash(&space_name, icon_url, cx)
        } else {
            fade_up(
                "onboarding-card",
                CARD_FADE,
                true,
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .child(card)
                    .into_any_element(),
            )
        };

        let stage = div()
            .id("onboarding-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .p(theme_spacing(4.0))
            .bg(banner_color.unwrap_or_else(|| with_alpha(colors.primary, BACKDROP_ALPHA)))
            .when(splash_visible, |stage| {
                stage.on_click(cx.listener(|flow, _event, _window, cx| flow.hide_splash(cx)))
            })
            .children(banner_url.map(|banner_url| {
                img(banner_url)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .filter_blur(px(BANNER_BLUR))
                    .scale(BANNER_SCALE)
                    .opacity(BANNER_OPACITY)
            }))
            .child(content);

        paper(
            PaperProps {
                elevation: 0,
                surface_role: mutualzz_ui::has_wallpaper()
                    .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Content)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .flex_1()
        .size_full()
        .min_w_0()
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .rounded_none()
        .when(self.preview, |root| root.child(self.preview_bar(cx)))
        .child(stage)
    }
}
