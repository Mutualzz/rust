use std::rc::Rc;
use std::time::Duration;

use super::*;
use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::sticky_top::sticky_column;
use crate::components::space_onboarding::onboarding_prompt_answers::{
    OnboardingPromptAnswersProps, PromptAnswerOption, onboarding_prompt_answers,
};
use gpui::FontWeight;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_onboarding::{
    ONBOARDING_STALE_SECS, SpaceOnboarding, changed_responses, onboarding_query_key,
    prompt_responses,
};
use mutualzz_i18n::t;
use mutualzz_ui::StyledTypography;
use mutualzz_ui_core::TypographyLevel;

const ANSWER_EMOJI_SIZE: f32 = 24.0;
const ANSWER_COLUMNS: u16 = 3;
const CONTENT_MAX_WIDTH_REMS: f32 = 80.0;
const POPOUT_WIDTH: f32 = crate::components::profile::popout::POPOUT_WIDTH;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChannelsRolesTab {
    Customize,
    Browse,
}

#[derive(Default)]
pub(super) struct ChannelsRolesSave {
    pending: Option<(String, Vec<String>)>,
    saving: bool,
    confirmed: Option<SpaceOnboarding>,
}

fn onboarding_options() -> QueryOptions {
    QueryOptions::stale_after(Duration::from_secs(ONBOARDING_STALE_SECS))
}

impl ChatView {
    pub(super) fn set_channels_roles_tab(&mut self, tab: ChannelsRolesTab, cx: &mut Context<Self>) {
        self.channels_roles_tab = tab;
        if tab != ChannelsRolesTab::Customize {
            self.inline_profile = None;
        }
        cx.notify();
    }

    fn ensure_inline_profile(&mut self, space_id: &str, cx: &mut Context<Self>) {
        let Some(user) = self.state.read(cx).current_user.clone() else {
            return;
        };
        let current = self.inline_profile.as_ref().is_some_and(|profile| {
            profile.user.id == user.id && profile.space_id.as_deref() == Some(space_id)
        });
        if current {
            return;
        }
        crate::stores::profile_store::resolve_space_view(
            space_id,
            &user.id,
            &self.state,
            &self.rest,
            cx,
        );
        crate::stores::profile_store::resolve(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_connections(&user.id, &self.rest, cx);
        crate::stores::profile_store::resolve_recent_activities(&user.id, &self.rest, cx);
        let tick = cx.spawn(async move |chat, cx| {
            loop {
                cx.background_executor().timer(POPOUT_TICK).await;
                if chat.update(cx, |_chat, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        self.inline_profile = Some(ProfilePopoutState {
            display_name: user.display_name().to_owned(),
            user,
            anchor: gpui::Bounds::default(),
            placement: PopoverPlacement::Right,
            composer: None,
            _composer_subscription: None,
            opened_at: std::time::Instant::now(),
            expanded: false,
            recent_expanded: false,
            sending: false,
            space_id: Some(space_id.to_owned()),
            show_main: false,
            view_switch_focus: cx.focus_handle().tab_stop(true),
            roles_expanded: false,
            role_picker_open: false,
            role_search: cx.new(|cx| {
                mutualzz_ui::InputState::new(cx)
                    .with_placeholder(t("space:roles.searchPlaceholder"))
            }),
            role_search_focused: false,
            role_overrides: HashMap::new(),
            _tick: tick,
        });
    }

    fn save_channels_roles_answers(
        &mut self,
        space_id: String,
        option_ids: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let key = onboarding_query_key(&space_id);
        let Some(current) = crate::stores::query_client::data::<SpaceOnboarding>(&key, cx).cloned()
        else {
            return;
        };
        if !self.channels_roles_save.saving && self.channels_roles_save.pending.is_none() {
            self.channels_roles_save.confirmed = Some(current.clone());
        }
        crate::stores::query_client::set_data(
            &key,
            SpaceOnboarding {
                responses: option_ids.clone(),
                ..current
            },
            onboarding_options(),
            cx,
        );
        self.channels_roles_save.pending = Some((space_id, option_ids));
        self.flush_channels_roles_answers(cx);
        cx.notify();
    }

    fn flush_channels_roles_answers(&mut self, cx: &mut Context<Self>) {
        if self.channels_roles_save.saving {
            return;
        }
        let Some((space_id, option_ids)) = self.channels_roles_save.pending.take() else {
            if let Some(confirmed) = self.channels_roles_save.confirmed.take() {
                crate::stores::query_client::set_data(
                    &onboarding_query_key(&confirmed.space_id),
                    confirmed,
                    onboarding_options(),
                    cx,
                );
            }
            return;
        };
        self.channels_roles_save.saving = true;
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.put_member_onboarding(&request_space_id, &option_ids)
                .await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.channels_roles_save.saving = false;
                match result {
                    Ok(mut saved) => {
                        if saved.space_id.is_empty() {
                            saved.space_id = space_id;
                        }
                        chat.channels_roles_save.confirmed = Some(saved);
                    }
                    Err(error) => {
                        chat.channels_roles_save.pending = None;
                        if let Some(confirmed) = chat.channels_roles_save.confirmed.as_mut()
                            && confirmed.space_id.is_empty()
                        {
                            confirmed.space_id = space_id;
                        }
                        let message = mutualzz_client::rest_error(&error)
                            .and_then(|rest_error| {
                                rest_error
                                    .errors
                                    .first()
                                    .map(|field_error| field_error.message.clone())
                                    .or_else(|| Some(rest_error.message.clone()))
                            })
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("space:channelsRoles.saveFailed"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                chat.flush_channels_roles_answers(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn channels_roles_customize(
        &mut self,
        space_id: &str,
        onboarding: &SpaceOnboarding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let danger = theme.colors.danger;
        let mut cards: Vec<AnyElement> = Vec::new();
        for prompt in &onboarding.prompts {
            let options: Vec<PromptAnswerOption> = {
                let state = self.state.read(cx);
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
            let chat = cx.weak_entity();
            let change_space_id = space_id.to_owned();
            let change_prompt = prompt.clone();
            let answers = onboarding_prompt_answers(
                OnboardingPromptAnswersProps {
                    id: SharedString::from(format!("channels-roles-prompt-{}", prompt.id)),
                    title: prompt.title.clone(),
                    dropdown: prompt.is_dropdown(),
                    single_select: prompt.single_select,
                    options,
                    selected: prompt_responses(onboarding, prompt),
                    disabled: false,
                    columns: Some(ANSWER_COLUMNS),
                    on_change: Rc::new(move |selected, _window, cx| {
                        let space_id = change_space_id.clone();
                        let prompt = change_prompt.clone();
                        let _ = chat.update(cx, |chat, cx| {
                            let key = onboarding_query_key(&space_id);
                            let Some(current) =
                                crate::stores::query_client::data::<SpaceOnboarding>(&key, cx)
                                    .cloned()
                            else {
                                return;
                            };
                            if let Some(option_ids) =
                                changed_responses(&current, &prompt, &selected)
                            {
                                chat.save_channels_roles_answers(space_id, option_ids, cx);
                            }
                        });
                    }),
                },
                cx,
            );
            let required = prompt.required && prompt.in_onboarding;
            cards.push(
                settings_card(cx)
                    .gap(theme_spacing(2.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(prompt.title.clone())
                            .when(required, |title| {
                                title.child(div().text_color(danger).child("\u{a0}*"))
                            }),
                    )
                    .child(answers)
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(if prompt.single_select {
                                t("space:onboarding.flow.pickOne")
                            } else {
                                t("space:onboarding.flow.pickMany")
                            }),
                    )
                    .into_any_element(),
            );
        }
        self.ensure_inline_profile(space_id, cx);
        let profile_card = self.profile_popout_card(PopoutSlot::Inline, window, cx);
        let profile_column = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme_spacing(2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:channelsRoles.profileTitle")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(muted)
                            .child(t("space:channelsRoles.profileDescription")),
                    ),
            )
            .children(profile_card.map(|card| div().flex().child(card)))
            .into_any_element();
        let scroll = self.space_page_scroll.clone();
        let profile_column = sticky_column(
            "channels-roles-profile",
            &scroll,
            profile_column,
            window,
            cx,
        );
        div()
            .flex()
            .w_full()
            .max_w(gpui::rems(CONTENT_MAX_WIDTH_REMS))
            .mx_auto()
            .px(theme_spacing(5.0))
            .py(theme_spacing(5.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(theme_spacing(6.0))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(3.0))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.5))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .font_weight(FontWeight::BOLD)
                                            .child(t("space:channelsRoles.questionsTitle")),
                                    )
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .text_color(muted)
                                            .child(t("space:channelsRoles.questionsDescription")),
                                    ),
                            )
                            .children(cards),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(POPOUT_WIDTH))
                            .child(profile_column),
                    ),
            )
            .into_any_element()
    }
}
