use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_tokio::Tokio;
use mutualzz_client::automod::{
    AUTOMOD_STALE_SECS, AutoModRule, SINGLE_RULE_TYPES, TRIGGER_KEYWORD, action_summary_key,
    automod_rules_query_key, rule_action_types, rule_limit, trigger_type_key,
};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::{ClientState, RestClient, format_rest_error};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, CircularProgress, CircularProgressProps, StyledTypography,
    Switch, SwitchProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::automod_rule_editor::{AutoModRuleEditor, AutoModRuleEditorEvent};
use crate::components::button;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::settings::state::SettingsState;
use crate::components::space_settings::onboarding::dashed_add_button::dashed_add_button;
use crate::components::space_settings::onboarding::onboarding_checklists::muted_divider;
use crate::stores::query_client;

const PAGE_MAX_WIDTH: f32 = 720.0;

struct OpenEditor {
    editor: Entity<AutoModRuleEditor>,
    _subscription: Subscription,
}

pub struct SpaceAutoModSettings {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    toggling: Option<String>,
    editor: Option<OpenEditor>,
}

impl SpaceAutoModSettings {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        _settings: Entity<SettingsState>,
        space_id: String,
    ) -> Self {
        Self {
            rest,
            client_state,
            space_id,
            toggling: None,
            editor: None,
        }
    }

    fn query_options() -> QueryOptions {
        QueryOptions::stale_after(Duration::from_secs(AUTOMOD_STALE_SECS))
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure(
            &automod_rules_query_key(&self.space_id),
            Self::query_options(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.automod_rules(&space_id).await }
            },
            cx,
        );
        self.editor = None;
        cx.notify();
    }

    fn toggle_rule(&mut self, rule_id: String, enabled: bool, cx: &mut Context<Self>) {
        if self.toggling.is_some() {
            return;
        }
        self.toggling = Some(rule_id.clone());
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.set_automod_rule_enabled(&space_id, &rule_id, enabled)
                .await
        });
        cx.spawn(async move |settings, cx| {
            let result = task.await;
            let _ = settings.update(cx, |settings, cx| {
                settings.toggling = None;
                match result {
                    Ok(updated) => {
                        let key = automod_rules_query_key(&settings.space_id);
                        if let Some(mut rules) =
                            query_client::data::<Vec<AutoModRule>>(&key, cx).cloned()
                        {
                            for rule in rules.iter_mut() {
                                if rule.id == updated.id {
                                    *rule = updated.clone();
                                }
                            }
                            query_client::set_data(&key, rules, Self::query_options(), cx);
                        }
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

    fn open_editor(
        &mut self,
        trigger_type: u8,
        rule: Option<AutoModRule>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let editor = cx.new(|cx| {
            AutoModRuleEditor::new(rest, client_state, space_id, trigger_type, rule, window, cx)
        });
        let subscription = cx.subscribe(
            &editor,
            |settings, _editor, _event: &AutoModRuleEditorEvent, cx| {
                settings.editor = None;
                cx.notify();
            },
        );
        self.editor = Some(OpenEditor {
            editor,
            _subscription: subscription,
        });
        cx.notify();
    }

    fn summary(rule: &AutoModRule) -> String {
        rule_action_types(rule)
            .into_iter()
            .map(|action_type| t(action_summary_key(action_type)))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn rule_controls(&self, rule: &AutoModRule, cx: &mut Context<Self>) -> AnyElement {
        let toggle_id = rule.id.clone();
        let edit_rule = rule.clone();
        let trigger_type = rule.trigger_type;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .flex_none()
            .child(
                Switch::new(
                    SharedString::from(format!("automod-rule-toggle-{}", rule.id)),
                    SwitchProps {
                        checked: rule.enabled,
                        disabled: self.toggling.as_deref() == Some(rule.id.as_str()),
                        ..SwitchProps::default()
                    },
                )
                .on_change({
                    let settings = cx.weak_entity();
                    move |checked, _window, cx| {
                        let toggle_id = toggle_id.clone();
                        let _ = settings.update(cx, |settings, cx| {
                            settings.toggle_rule(toggle_id, checked, cx)
                        });
                    }
                }),
            )
            .child(
                Button::new(
                    SharedString::from(format!("automod-rule-edit-{}", rule.id)),
                    t("space:automod.edit"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..button::default_props()
                    },
                )
                .on_click(cx.listener(move |settings, _event, window, cx| {
                    settings.open_editor(trigger_type, Some(edit_rule.clone()), window, cx)
                })),
            )
            .into_any_element()
    }

    fn rule_row(&self, rule: &AutoModRule, cx: &mut Context<Self>) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0))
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
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(rule.name.clone()),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(text_colors.muted)
                            .child(Self::summary(rule)),
                    ),
            )
            .child(self.rule_controls(rule, cx))
            .into_any_element()
    }

    fn keyword_card(&self, rules: &[AutoModRule], cx: &mut Context<Self>) -> AnyElement {
        let keyword_rules: Vec<&AutoModRule> = rules
            .iter()
            .filter(|rule| rule.trigger_type == TRIGGER_KEYWORD)
            .collect();
        let at_limit = keyword_rules.len() >= rule_limit(TRIGGER_KEYWORD);
        let settings = cx.weak_entity();
        let mut card = settings_card(cx).children(card_heading(
            Some(t("space:automod.types.keyword.title").into()),
            Some(t("space:automod.types.keyword.description").into()),
            cx,
        ));
        for rule in keyword_rules {
            card = card.child(muted_divider(cx)).child(self.rule_row(rule, cx));
        }
        card.child(dashed_add_button(
            "automod-add-keyword-rule",
            if at_limit {
                t("space:automod.keywordLimit")
            } else {
                t("space:automod.addKeywordRule")
            },
            at_limit,
            move |window, cx| {
                let _ = settings.update(cx, |settings, cx| {
                    settings.open_editor(TRIGGER_KEYWORD, None, window, cx)
                });
            },
            cx,
        ))
        .into_any_element()
    }

    fn single_rule_card(
        &self,
        trigger_type: u8,
        rules: &[AutoModRule],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let type_key = trigger_type_key(trigger_type);
        let rule = rules.iter().find(|rule| rule.trigger_type == trigger_type);
        let controls = match rule {
            Some(rule) => self.rule_controls(rule, cx),
            None => Button::new(
                SharedString::from(format!("automod-set-up-{type_key}")),
                t("space:automod.setUp"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Primary.into(),
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |settings, _event, window, cx| {
                settings.open_editor(trigger_type, None, window, cx)
            }))
            .into_any_element(),
        };
        settings_card(cx)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t(&format!("space:automod.types.{type_key}.title"))),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(text_colors.muted)
                                    .child(t(&format!(
                                        "space:automod.types.{type_key}.description"
                                    ))),
                            )
                            .children(rule.map(|rule| {
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(text_colors.muted)
                                    .child(Self::summary(rule))
                            })),
                    )
                    .child(controls),
            )
            .into_any_element()
    }

    pub fn render_page(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let key = automod_rules_query_key(&self.space_id);
        let state = query_client::state(&key, cx);
        let rules = query_client::data::<Vec<AutoModRule>>(&key, cx).cloned();
        let editor = self.editor.as_ref().map(|open| open.editor.clone());
        let content = match rules {
            None if state.error.is_none() => div()
                .flex()
                .justify_center()
                .py(theme_spacing(6.0))
                .child(CircularProgress::new(
                    "automod-settings-loading",
                    CircularProgressProps {
                        size: SizeValue::Size(Size::Sm),
                        ..CircularProgressProps::default()
                    },
                ))
                .into_any_element(),
            None => div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().colors.danger)
                .child(t("space:automod.loadError"))
                .into_any_element(),
            Some(rules) => {
                let keyword_card = self.keyword_card(&rules, cx);
                let single_cards: Vec<AnyElement> = SINGLE_RULE_TYPES
                    .iter()
                    .map(|trigger_type| self.single_rule_card(*trigger_type, &rules, cx))
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.0))
                    .max_w(px(PAGE_MAX_WIDTH))
                    .child(keyword_card)
                    .children(single_cards)
                    .into_any_element()
            }
        };
        div()
            .flex()
            .flex_col()
            .child(content)
            .children(editor)
            .into_any_element()
    }
}
