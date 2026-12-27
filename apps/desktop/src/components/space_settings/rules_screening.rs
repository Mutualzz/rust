use mutualzz_i18n::{t, t_args};
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, Context, Entity, FontWeight, Subscription, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_rules::{
    SPACE_RULE_MAX_LENGTH, SPACE_RULES_MAX, SPACE_RULES_STALE_SECS, SpaceRules, can_enable_rules,
    can_save_rules, enabled_after_removing, space_rules_query_key, trimmed_rules,
};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, InputState, InputStateEvent, PaperProps,
    StyledTypography, Textarea, TextareaProps, Tooltip,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::onboarding::dashed_add_button::dashed_add_button;
use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::settings::state::{SettingsState, register_draft};
use crate::components::settings::types::SettingsDraft;
use crate::components::user_settings::settings_field::{
    ToggleRowProps, settings_section, settings_toggle_row_with,
};
use crate::stores::query_client;

const RULE_ROWS: usize = 2;
const RULE_RADIUS: f32 = 8.0;

struct RuleInput {
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub struct RulesScreeningSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    settings: Entity<SettingsState>,
    space_id: String,
    enabled: bool,
    rules: Vec<RuleInput>,
    seeded: bool,
    saving: bool,
}

impl RulesScreeningSettings {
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
            enabled: false,
            rules: Vec::new(),
            seeded: false,
            saving: false,
        }
    }

    fn query_options() -> QueryOptions {
        QueryOptions::stale_after(Duration::from_secs(SPACE_RULES_STALE_SECS))
    }

    fn saved<'app>(&self, cx: &'app gpui::App) -> Option<&'app SpaceRules> {
        query_client::data::<SpaceRules>(&space_rules_query_key(&self.space_id), cx)
    }

    fn ensure(&self, cx: &mut Context<Self>) {
        crate::components::space_rules::space_rules_modal::ensure_space_rules(
            &self.rest,
            &self.space_id,
            cx,
        );
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure(cx);
        self.seeded = false;
        self.seed(window, cx);
    }

    fn seed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self.saved(cx).cloned() else {
            return;
        };
        self.seeded = true;
        self.enabled = saved.enabled;
        self.rules = saved
            .rules
            .into_iter()
            .map(|rule| self.rule_input(rule, window, cx))
            .collect();
        cx.notify();
    }

    fn rule_input(&self, value: String, window: &mut Window, cx: &mut Context<Self>) -> RuleInput {
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(RULE_ROWS, None)
                .with_max_length(SPACE_RULE_MAX_LENGTH)
                .with_placeholder(t("space:rules.settings.rulePlaceholder"))
        });
        input.update(cx, |input, cx| input.set_content(value, window, cx));
        let subscription = cx
            .subscribe(&input, |_settings, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        RuleInput {
            input,
            _subscription: subscription,
        }
    }

    fn rule_texts(&self, cx: &gpui::App) -> Vec<String> {
        self.rules
            .iter()
            .map(|rule| rule.input.read(cx).text().to_owned())
            .collect()
    }

    fn is_dirty(&self, cx: &gpui::App) -> bool {
        let Some(saved) = self.saved(cx) else {
            return false;
        };
        self.enabled != saved.enabled || self.rule_texts(cx) != saved.rules
    }

    fn add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules.len() >= SPACE_RULES_MAX {
            return;
        }
        let rule = self.rule_input(String::new(), window, cx);
        self.rules.push(rule);
        cx.notify();
    }

    fn remove_rule(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.rules.len() {
            return;
        }
        self.rules.remove(index);
        self.enabled = enabled_after_removing(self.enabled, self.rules.len());
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let request = SpaceRules {
            enabled: self.enabled,
            rules: trimmed_rules(&self.rule_texts(cx)),
        };
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.put_space_rules(&space_id, &request).await
        });
        cx.spawn_in(window, async move |settings, cx| {
            let result = task.await;
            let _ = settings.update_in(cx, |settings, window, cx| {
                settings.saving = false;
                match result {
                    Ok(updated) => {
                        let space_id = settings.space_id.clone();
                        let enabled = updated.enabled;
                        settings.client_state.update(cx, |state, cx| {
                            if let Some(space) =
                                state.spaces.iter_mut().find(|space| space.id == space_id)
                            {
                                space.rules_screening_enabled = Some(enabled);
                            }
                            cx.notify();
                        });
                        query_client::set_data(
                            &space_rules_query_key(&space_id),
                            updated,
                            Self::query_options(),
                            cx,
                        );
                        settings.seed(window, cx);
                        crate::components::toast::show_success(t("space:rules.settings.saved"), cx);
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
                            .unwrap_or_else(|| t("space:rules.settings.saveFailed"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn rule_row(&self, index: usize, rule: &RuleInput, cx: &mut Context<Self>) -> AnyElement {
        let saving = self.saving;
        paper(
            PaperProps {
                elevation: 2,
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.5))
        .p(theme_spacing(1.5))
        .rounded(px(RULE_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::BOLD)
                .pt(theme_spacing(1.0))
                .flex_none()
                .child(format!("{}.", index + 1)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(Textarea::new(
                    ("space-rule", index),
                    &rule.input,
                    TextareaProps {
                        disabled: saving,
                        ..TextareaProps::default()
                    },
                )),
        )
        .child(
            Tooltip::new(
                ("space-rule-remove-tooltip", index),
                crate::components::tooltip::props(t("space:rules.settings.removeRule")),
            )
            .child(
                IconButton::new(
                    ("space-rule-remove", index),
                    Icon::new(IconName::Trash),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        color: Color::Danger.into(),
                        disabled: saving,
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("space:rules.settings.removeRule"))
                .on_click(
                    cx.listener(move |settings, _event, _window, cx| {
                        settings.remove_rule(index, cx)
                    }),
                ),
            ),
        )
        .into_any_element()
    }

    pub fn render_section(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.seeded {
            self.seed(window, cx);
        }
        let loading = !self.seeded;
        let saving = self.saving;
        let texts = self.rule_texts(cx);
        let can_enable = can_enable_rules(&texts);
        if !loading && self.is_dirty(cx) {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving,
                    can_save: can_save_rules(self.enabled, &texts),
                    on_save: Rc::new(move |window, cx| {
                        let _ = save.update(cx, |settings, cx| settings.save(window, cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |settings, cx| {
                            settings.seeded = false;
                            settings.seed(window, cx);
                        });
                    }),
                },
                cx,
            );
        }
        let muted = cx.theme().typography.colors.muted;
        let toggle = settings_toggle_row_with(
            "space-rules-enable",
            ToggleRowProps {
                title: t("space:rules.settings.enable").into(),
                description: Some(
                    if can_enable {
                        t("space:rules.settings.enableDescription")
                    } else {
                        t("space:rules.settings.needsRule")
                    }
                    .into(),
                ),
                checked: self.enabled,
                disabled: saving || loading || (!self.enabled && !can_enable),
                before_switch: None,
                description_danger: None,
            },
            {
                let settings = cx.weak_entity();
                move |enabled, _window, cx| {
                    let _ = settings.update(cx, |settings, cx| {
                        settings.enabled = enabled;
                        cx.notify();
                    });
                }
            },
            cx,
        )
        .into_any_element();
        let rows: Vec<AnyElement> = self
            .rules
            .iter()
            .enumerate()
            .map(|(index, rule)| self.rule_row(index, rule, cx))
            .collect();
        let add_button = (self.rules.len() < SPACE_RULES_MAX).then(|| {
            let settings = cx.weak_entity();
            dashed_add_button(
                "space-rules-add",
                t_args(
                    "space:rules.settings.addRule",
                    &[("count", &self.rules.len()), ("max", &SPACE_RULES_MAX)],
                ),
                saving || loading,
                move |window, cx| {
                    let _ = settings.update(cx, |settings, cx| settings.add_rule(window, cx));
                },
                cx,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::H6)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:rules.settings.title")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("space:rules.settings.description")),
                    ),
            )
            .child(settings_section("", vec![toggle], cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .children(rows)
                    .children(add_button),
            )
            .into_any_element()
    }
}
