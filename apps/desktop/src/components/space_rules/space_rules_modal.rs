use mutualzz_i18n::{t, t_args};
use std::time::Duration;

use gpui::{Context, Entity, EventEmitter, FontWeight, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::space_rules::{SPACE_RULES_STALE_SECS, SpaceRules, space_rules_query_key};
use mutualzz_client::{ClientState, RestClient, rest_error};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, CircularProgress,
    CircularProgressProps, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use super::space_rules_list::space_rules_list;
use crate::components::paper::{self, paper};
use crate::stores::query_client;

const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_WIDTH: f32 = 520.0;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.8;

pub struct SpaceRulesClosed;

pub struct SpaceRulesModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    agreed: bool,
    accepting: bool,
}

impl EventEmitter<SpaceRulesClosed> for SpaceRulesModal {}

pub fn ensure_space_rules(rest: &RestClient, space_id: &str, cx: &mut gpui::App) {
    let rest = rest.clone();
    let fetch_space_id = space_id.to_owned();
    query_client::ensure(
        &space_rules_query_key(space_id),
        QueryOptions::stale_after(Duration::from_secs(SPACE_RULES_STALE_SECS)),
        move || {
            let rest = rest.clone();
            let space_id = fetch_space_id.clone();
            async move { rest.space_rules(&space_id).await }
        },
        cx,
    );
}

impl SpaceRulesModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_space_rules(&rest, &space_id, cx);
        Self {
            rest,
            client_state,
            space_id,
            agreed: false,
            accepting: false,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.accepting || !self.agreed {
            return;
        }
        self.accepting = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move { rest.accept_space_rules(&space_id).await });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.accepting = false;
                match result {
                    Ok(_) => {
                        let space_id = modal.space_id.clone();
                        modal.client_state.update(cx, |state, cx| {
                            state.mark_rules_accepted(&space_id);
                            cx.notify();
                        });
                        crate::components::toast::show_success(t("space:rules.accepted"), cx);
                        cx.emit(SpaceRulesClosed);
                    }
                    Err(error) => {
                        let message = rest_error(&error)
                            .map(|rest_error| rest_error.message.clone())
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("space:rules.acceptFailed"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for SpaceRulesModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let secondary = cx.theme().typography.colors.secondary;
        let state = self.client_state.read(cx);
        let space_name = state
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
            .map(|space| space.name.clone())
            .unwrap_or_default();
        let pending = state
            .own_space_member(&self.space_id)
            .is_some_and(|member| member.has_flag(mutualzz_protocol::MEMBER_FLAG_PENDING_RULES));
        let rules = query_client::data::<SpaceRules>(&space_rules_query_key(&self.space_id), cx)
            .map(|rules| rules.rules.clone());
        let loading = rules.is_none();
        let accepting = self.accepting;
        let max_height = f32::from(window.viewport_size().height) * MODAL_MAX_HEIGHT_FRACTION;
        let body = match rules {
            Some(rules) => space_rules_list(&rules, cx),
            None => div()
                .flex()
                .flex_row()
                .justify_center()
                .py(theme_spacing(4.0))
                .child(CircularProgress::new(
                    "space-rules-loading",
                    CircularProgressProps {
                        size: SizeValue::Size(Size::Sm),
                        ..CircularProgressProps::default()
                    },
                ))
                .into_any_element(),
        };
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(4.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(MODAL_WIDTH))
        .max_w_full()
        .max_h(px(max_height))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(if pending {
                            t("space:rules.modalTitle")
                        } else {
                            t("space:rules.title")
                        }),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(secondary)
                        .child(t_args(
                            if pending {
                                "space:rules.modalBody"
                            } else {
                                "space:rules.acceptedBody"
                            },
                            &[("name", &space_name)],
                        )),
                ),
        )
        .child(
            div()
                .id("space-rules-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
        .when(pending, |modal| {
            modal
                .child(
                    Checkbox::new(
                        "space-rules-agree",
                        CheckboxProps {
                            checked: self.agreed,
                            disabled: accepting,
                            ..CheckboxProps::default()
                        },
                    )
                    .label(t("space:rules.agree"))
                    .on_change({
                        let modal = cx.weak_entity();
                        move |checked, _window, cx| {
                            let _ = modal.update(cx, |modal, cx| {
                                modal.agreed = checked;
                                cx.notify();
                            });
                        }
                    }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.25))
                        .child(
                            Button::new(
                                "space-rules-cancel",
                                t("common:cancel"),
                                ButtonProps {
                                    color: Color::Neutral.into(),
                                    expand: true,
                                    disabled: accepting,
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(
                                cx.listener(|_modal, _event, _window, cx| {
                                    cx.emit(SpaceRulesClosed)
                                }),
                            ),
                        )
                        .child(
                            Button::new(
                                "space-rules-submit",
                                t("space:rules.submit"),
                                ButtonProps {
                                    color: Color::Primary.into(),
                                    expand: true,
                                    loading: accepting,
                                    disabled: !self.agreed || accepting || loading,
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(cx.listener(|modal, _event, _window, cx| modal.submit(cx))),
                        ),
                )
        })
        .when(!pending, |modal| {
            modal.child(
                Button::new(
                    "space-rules-close",
                    t("common:close"),
                    ButtonProps {
                        color: Color::Neutral.into(),
                        expand: true,
                        ..ButtonProps::default()
                    },
                )
                .on_click(cx.listener(|_modal, _event, _window, cx| cx.emit(SpaceRulesClosed))),
            )
        })
    }
}
