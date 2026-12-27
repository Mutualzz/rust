use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{
    VERIFICATION_LEVEL_ACCOUNT_AGE, VERIFICATION_LEVEL_MEMBER_AGE, VERIFICATION_LEVEL_NONE,
    VERIFICATION_LEVEL_VERIFIED_EMAIL,
};
use mutualzz_client::rest_error;
use mutualzz_ui_core::theme_spacing;

use super::SpaceSettingsModal;
use super::profile::space_profile_field::{SpaceProfileFieldProps, space_profile_field};
use crate::components::radio_card::{RadioCardProps, radio_card};
use crate::components::settings::state::register_draft;
use crate::components::settings::types::SettingsDraft;

const SAFETY_MAX_WIDTH: f32 = 640.0;

const VERIFICATION_LEVEL_KEYS: [(u8, &str); 4] = [
    (VERIFICATION_LEVEL_NONE, "none"),
    (VERIFICATION_LEVEL_VERIFIED_EMAIL, "verifiedEmail"),
    (VERIFICATION_LEVEL_ACCOUNT_AGE, "accountAge"),
    (VERIFICATION_LEVEL_MEMBER_AGE, "memberAge"),
];

impl SpaceSettingsModal {
    fn space_verification_level(&self, cx: &gpui::App) -> u8 {
        self.space(cx)
            .and_then(|space| space.verification_level)
            .unwrap_or(VERIFICATION_LEVEL_NONE)
    }

    pub(super) fn reset_safety(&mut self, cx: &mut Context<Self>) {
        self.verification_level_draft = self.space_verification_level(cx);
        cx.notify();
    }

    fn save_safety(&mut self, cx: &mut Context<Self>) {
        if self.saving_safety {
            return;
        }
        self.saving_safety = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let verification_level = self.verification_level_draft;
        let task = Tokio::spawn_result(cx, async move {
            rest.set_space_verification_level(&space_id, verification_level)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_safety = false;
                match result {
                    Ok(space) => {
                        modal.verification_level_draft =
                            space.verification_level.unwrap_or(VERIFICATION_LEVEL_NONE);
                        modal.client_state.update(cx, |state, cx| {
                            state.update_space(space);
                            cx.notify();
                        });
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

    pub(super) fn safety_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saving = self.saving_safety;
        if self.verification_level_draft != self.space_verification_level(cx) {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving,
                    can_save: true,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_safety(cx));
                    }),
                    on_reset: Rc::new(move |_window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_safety(cx));
                    }),
                },
                cx,
            );
        }
        let cards = VERIFICATION_LEVEL_KEYS
            .iter()
            .map(|(level, key)| {
                let level = *level;
                let modal = cx.weak_entity();
                radio_card(
                    format!("space-safety-level-{level}"),
                    RadioCardProps {
                        selected: self.verification_level_draft == level,
                        disabled: saving,
                        icon: None,
                        title: t(&format!("space:safety.levels.{key}.title")),
                        description: Some(t(&format!("space:safety.levels.{key}.description"))),
                    },
                    move |_window, cx| {
                        let _ = modal.update(cx, |modal, cx| {
                            modal.verification_level_draft = level;
                            cx.notify();
                        });
                    },
                    cx,
                )
                .into_any_element()
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .max_w(px(SAFETY_MAX_WIDTH))
            .child(space_profile_field(
                SpaceProfileFieldProps {
                    label: div()
                        .child(t("space:safety.verificationLevel"))
                        .into_any_element(),
                    description: Some(t("space:safety.verificationLevelDescription")),
                    count: None,
                    header_action: None,
                },
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .id("space-safety-levels")
                        .role(gpui::accesskit::Role::RadioGroup)
                        .children(cards)
                        .into_any_element(),
                ],
                cx,
            ))
            .into_any_element()
    }
}
