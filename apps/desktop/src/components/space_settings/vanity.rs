use std::collections::HashSet;
use std::rc::Rc;

use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryKey;
use mutualzz_client::rest_error;
use mutualzz_client::space_flags::can_space_use_vanity;
use mutualzz_client::staff::SpaceVanityInfo;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ChannelType, Opcode};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, Input, InputProps, Select,
    SelectOption, SelectProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, theme_spacing,
};

use super::SpaceSettingsModal;
use crate::components::channel::channel_name::channel_name_option_content;
use crate::components::channel::channel_name::channel_name_plain;
use crate::components::icon_button;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::components::settings::state::register_draft;
use crate::components::settings::types::SettingsDraft;
use crate::components::space::coded_link_preview::group_thousands;
use crate::components::space::vanity_url_prefix::vanity_url_prefix;
use crate::components::staff::staff_requests::ensure_staff_query;
use crate::stores::query_client;

const LANDING_MIN_WIDTH: f32 = 200.0;
const AUTOMATIC: &str = "automatic";

impl SpaceSettingsModal {
    fn normalized_vanity(&self, cx: &Context<Self>) -> String {
        self.vanity_input.read(cx).text().trim().to_lowercase()
    }

    fn sync_vanity_input(
        &mut self,
        vanity_code: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vanity_base == vanity_code {
            return;
        }
        self.vanity_base = vanity_code.clone();
        self.vanity_error = None;
        self.vanity_input.update(cx, |input, cx| {
            input.set_content(vanity_code.unwrap_or_default(), window, cx)
        });
    }

    pub(super) fn reset_vanity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.vanity_error = None;
        let code = self
            .space(cx)
            .and_then(|space| space.vanity_code.clone())
            .unwrap_or_default();
        self.vanity_input
            .update(cx, |input, cx| input.set_content(code, window, cx));
        cx.notify();
    }

    fn save_vanity(&mut self, vanity_code: String, cx: &mut Context<Self>) {
        if self.saving_vanity {
            return;
        }
        self.saving_vanity = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.set_space_vanity(&space_id, &vanity_code).await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_vanity = false;
                match result {
                    Ok(space) => {
                        modal.client_state.update(cx, |state, cx| {
                            state.update_space(space);
                            cx.notify();
                        });
                        modal.vanity_error = None;
                        query_client::invalidate(&["space-vanity-info", &modal.space_id], cx);
                        crate::components::toast::show_success(t("space:vanity.updated"), cx);
                    }
                    Err(error) => {
                        modal.vanity_error = Some(
                            rest_error(&error)
                                .map(|rest_error| {
                                    rest_error
                                        .errors
                                        .first()
                                        .map(|field_error| field_error.message.clone())
                                        .unwrap_or_else(|| rest_error.message.clone())
                                })
                                .filter(|message| !message.is_empty())
                                .unwrap_or_else(|| t("space:profile.genericError")),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn submit_vanity(&mut self, cx: &mut Context<Self>) {
        let code = self.normalized_vanity(cx);
        let active = self
            .space(cx)
            .is_some_and(|space| can_space_use_vanity(space.flag_bits()));
        if active && !code.is_empty() && self.vanity_base.as_deref() != Some(code.as_str()) {
            self.save_vanity(code, cx);
        }
    }

    pub(super) fn vanity_info_key(&self) -> QueryKey {
        QueryKey::new(["space-vanity-info".to_owned(), self.space_id.clone()])
    }

    pub(super) fn ensure_vanity_info(&self, cx: &mut Context<Self>) {
        ensure_staff_query::<SpaceVanityInfo, _>(
            &self.vanity_info_key(),
            Opcode::SpaceVanityGet,
            serde_json::json!({ "spaceId": self.space_id }),
            "space:profile.genericError",
            |info| info,
            cx,
        );
    }

    fn save_vanity_channel(&mut self, channel_id: String, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.set_space_vanity_channel(&space_id, &channel_id).await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                match result {
                    Ok(space) => {
                        modal.client_state.update(cx, |state, cx| {
                            state.update_space(space);
                            cx.notify();
                        });
                        crate::components::toast::show_success(t("space:vanity.updated"), cx);
                    }
                    Err(error) => crate::components::toast::show_error(
                        mutualzz_client::rest_message(&error),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn vanity_landing(&self, vanity_channel_id: Option<String>, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().typography.colors.muted;
        let options: Vec<SelectOption> = std::iter::once((
            SharedString::new_static(AUTOMATIC),
            SharedString::from(t("space:vanity.landingAutomatic")),
            None,
        ))
        .chain(
            self.client_state
                .read(cx)
                .flattened_space_channels(&self.space_id, &HashSet::new())
                .into_iter()
                .filter(|channel| channel.channel_type == ChannelType::Text)
                .map(|channel| {
                    let raw_name = channel.name.clone().unwrap_or_default();
                    (
                        SharedString::from(channel.id.clone()),
                        SharedString::from(format!("#{}", channel_name_plain(&raw_name))),
                        Some(channel_name_option_content(
                            format!("vanity-landing-{}", channel.id),
                            raw_name,
                            true,
                        )),
                    )
                }),
        )
        .map(|(value, label, content)| SelectOption {
            value,
            label,
            variant: None,
            content,
        })
        .collect();
        let uses = query_client::data::<SpaceVanityInfo>(&self.vanity_info_key(), cx)
            .map(|info| group_thousands(info.uses));
        let modal = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .gap(theme_spacing(0.25))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .child(t("space:vanity.landingChannel")),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(t("space:vanity.landingHint")),
                            ),
                    )
                    .child(
                        div().flex().flex_col().min_w(px(LANDING_MIN_WIDTH)).child(
                            Select::new(
                                "space-vanity-landing",
                                SelectProps {
                                    color: ColorValue::Theme(Color::Neutral),
                                    ..SelectProps::default()
                                },
                                options,
                                Some(vanity_channel_id.map_or(
                                    SharedString::new_static(AUTOMATIC),
                                    SharedString::from,
                                )),
                            )
                            .on_change(move |value, _window, cx| {
                                let channel_id = if value.as_ref() == AUTOMATIC {
                                    String::new()
                                } else {
                                    value.to_string()
                                };
                                let _ = modal.update(cx, |modal, cx| {
                                    modal.save_vanity_channel(channel_id, cx)
                                });
                            }),
                        ),
                    ),
            )
            .children(uses.map(|uses| {
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t_args("space:vanity.joins", &[("total", &uses)]))
            }))
    }

    pub(super) fn vanity_section(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let space = self.space(cx)?;
        let active = can_space_use_vanity(space.flag_bits());
        let vanity_code = space.vanity_code.clone();
        let vanity_channel_id = space.vanity_channel_id.clone();
        if !active && vanity_code.is_none() {
            return None;
        }
        self.sync_vanity_input(vanity_code.clone(), window, cx);
        let landing =
            (active && vanity_code.is_some()).then(|| self.vanity_landing(vanity_channel_id, cx));

        let colors = &cx.theme().colors;
        let danger = colors.danger;
        let saving = self.saving_vanity;
        let normalized = self.normalized_vanity(cx);
        if active && vanity_code.as_deref().unwrap_or_default() != normalized {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            let can_save = !normalized.is_empty();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving,
                    can_save,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.submit_vanity(cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_vanity(window, cx));
                    }),
                },
                cx,
            );
        }
        let copied = vanity_code.is_some() && self.copied_invite == vanity_code;

        let copy_button = vanity_code.clone().filter(|_| active).map(|code| {
            Tooltip::new(
                "space-vanity-copy-tooltip",
                crate::components::tooltip::props(if copied {
                    t("space:invites.copiedToClipboard")
                } else {
                    t("space:invites.copyInviteUrl")
                }),
            )
            .child(
                IconButton::new(
                    "space-vanity-copy",
                    Icon::new(IconName::Clipboard).weight(Weight::Fill),
                    IconButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("space:invites.copyInviteUrl"))
                .on_click(cx.listener(move |modal, _event, _window, cx| {
                    modal.copy_space_invite(code.clone(), cx)
                })),
            )
        });
        let remove_button = vanity_code.is_some().then(|| {
            Button::new(
                "space-vanity-remove",
                t("space:vanity.remove"),
                ButtonProps {
                    color: Color::Danger.into(),
                    variant: Variant::Soft,
                    disabled: saving,
                    ..ButtonProps::default()
                },
            )
            .on_click(
                cx.listener(|modal, _event, _window, cx| modal.save_vanity(String::new(), cx)),
            )
        });
        Some(
            settings_card(cx)
                .children(card_heading(
                    Some(t("space:vanity.title").into()),
                    Some(
                        if active {
                            t("space:vanity.description")
                        } else {
                            t("space:vanity.inactive")
                        }
                        .into(),
                    ),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .on_key_down(cx.listener(
                                    |modal, event: &gpui::KeyDownEvent, _window, cx| {
                                        if event.keystroke.key == "enter" {
                                            modal.submit_vanity(cx);
                                        }
                                    },
                                ))
                                .child(
                                    Input::new(
                                        "space-vanity-input",
                                        &self.vanity_input,
                                        InputProps {
                                            full_width: true,
                                            disabled: saving || !active,
                                            ..InputProps::default()
                                        },
                                    )
                                    .start_decorator(vanity_url_prefix(cx)),
                                ),
                        )
                        .children(copy_button)
                        .children(remove_button),
                )
                .children(self.vanity_error.clone().map(|error| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error)
                }))
                .children(landing)
                .into_any_element(),
        )
    }
}
