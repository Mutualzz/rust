use std::rc::Rc;

use gpui::{AnyElement, Context, EventEmitter, FontWeight, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{
    BridgeDetail, ModerationResult, PlayerModerationAction, bridge_server_label,
};
use mutualzz_client::{RestClient, rest_message};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, Modal, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::modals::modal_form::modal_card;
use crate::stores::bridge_queries::bridge_key;
use crate::stores::query_client;

const REASON_MAX_LENGTH: usize = 200;
const MODAL_MIN_WIDTH: f32 = 380.0;
const MODAL_MAX_WIDTH: f32 = 480.0;

pub enum PlayerModerationEvent {
    Close,
}

pub struct PlayerModerationTarget {
    pub space_id: String,
    pub bridge_id: String,
    pub action: PlayerModerationAction,
    pub minecraft_uuid: String,
    pub minecraft_name: String,
}

pub struct PlayerModerationModal {
    rest: RestClient,
    target: PlayerModerationTarget,
    reason: gpui::Entity<InputState>,
    pending: bool,
    results: Option<Vec<ModerationResult>>,
    error: Option<String>,
    _subscription: gpui::Subscription,
}

impl EventEmitter<PlayerModerationEvent> for PlayerModerationModal {}

impl PlayerModerationModal {
    pub fn new(rest: RestClient, target: PlayerModerationTarget, cx: &mut Context<Self>) -> Self {
        crate::components::views::bridge_chat_view::ensure_detail(&rest, &target.bridge_id, cx);
        let reason = cx.new(|cx| {
            InputState::new(cx)
                .with_placeholder(t("settings:minecraftBridge.moderationReasonPlaceholder"))
                .with_max_length(REASON_MAX_LENGTH)
        });
        let subscription = cx.subscribe(&reason, |_modal, _input, _event: &InputStateEvent, cx| {
            cx.notify()
        });
        Self {
            rest,
            target,
            reason,
            pending: false,
            results: None,
            error: None,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.pending = true;
        self.error = None;
        let rest = self.rest.clone();
        let space_id = self.target.space_id.clone();
        let uuid = self.target.minecraft_uuid.clone();
        let action = self.target.action;
        let reason =
            Some(self.reason.read(cx).text().trim().to_owned()).filter(|reason| !reason.is_empty());
        let request = Tokio::spawn_result(cx, async move {
            rest.moderate_bridge_player(&space_id, &uuid, action, reason.as_deref())
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(moderated) => {
                        modal.results = Some(moderated.results);
                        if modal.target.action == PlayerModerationAction::Ban {
                            query_client::invalidate(
                                &["space", &modal.target.space_id, "bridge"],
                                cx,
                            );
                        }
                    }
                    Err(error) => modal.error = Some(rest_message(&error)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn result_list(&self, results: &[ModerationResult], cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let muted = cx.theme().typography.colors.muted;
        let detail = query_client::data::<BridgeDetail>(&bridge_key(&self.target.bridge_id), cx);
        let line = |text: String, color| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(color)
                .child(text)
                .into_any_element()
        };
        let mut lines: Vec<AnyElement> = Vec::new();
        if self.target.action == PlayerModerationAction::Ban {
            lines.push(line(
                format!("✓ {}", t("settings:minecraftBridge.removedFromBridge")),
                colors.success,
            ));
        }
        if results.is_empty() {
            lines.push(line(
                t("settings:minecraftBridge.noServersConnected"),
                muted,
            ));
        }
        for result in results {
            lines.push(line(
                format!(
                    "{} {}: {}",
                    if result.ok { "✓" } else { "✗" },
                    bridge_server_label(detail, &result.server_id),
                    result.message
                ),
                if result.ok {
                    colors.success
                } else {
                    colors.danger
                },
            ));
        }
        if self.target.action == PlayerModerationAction::Ban
            && !results.iter().any(|result| result.ok)
        {
            lines.push(line(t("settings:minecraftBridge.banInGameLater"), muted));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .children(lines)
            .into_any_element()
    }
}

impl Render for PlayerModerationModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().typography.colors.muted;
        let danger = cx.theme().colors.danger;
        let is_ban = self.target.action == PlayerModerationAction::Ban;
        let name = self.target.minecraft_name.clone();
        let in_game_ban_later = is_ban
            && self.results.is_none()
            && query_client::data::<BridgeDetail>(&bridge_key(&self.target.bridge_id), cx)
                .is_some_and(|detail| detail.moderation_servers.is_empty());
        let small = |props: ButtonProps| ButtonProps {
            size: SizeValue::Size(Size::Sm),
            ..props
        };
        let body = match self.results.clone() {
            Some(results) => self.result_list(&results, cx),
            None => input_with_label(
                InputWithLabelProps {
                    id: "moderation-reason".into(),
                    label: t("settings:minecraftBridge.moderationReason").into(),
                    description: None,
                    required: false,
                    api_error: None,
                    disabled: false,
                    end_decorator: None,
                },
                &self.reason,
                window,
                cx,
            ),
        };
        let buttons =
            if self.results.is_some() {
                div().child(
                    Button::new(
                        "moderation-done",
                        t("settings:minecraftBridge.done"),
                        small(button::default_props()),
                    )
                    .on_click(cx.listener(|_modal, _event, _window, cx| {
                        cx.emit(PlayerModerationEvent::Close)
                    })),
                )
            } else {
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .child(
                        Button::new(
                            "moderation-cancel",
                            t("settings:minecraftBridge.cancel"),
                            small(ButtonProps {
                                variant: Variant::Plain,
                                ..button::default_props()
                            }),
                        )
                        .on_click(cx.listener(
                            |_modal, _event, _window, cx| cx.emit(PlayerModerationEvent::Close),
                        )),
                    )
                    .child(
                        Button::new(
                            "moderation-confirm",
                            if is_ban {
                                t("settings:minecraftBridge.ban")
                            } else {
                                t("settings:minecraftBridge.kickFromServer")
                            },
                            small(ButtonProps {
                                color: Color::Danger.into(),
                                disabled: self.pending,
                                ..button::default_props()
                            }),
                        )
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.submit(cx))),
                    )
            };
        let weak = cx.weak_entity();
        let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = weak.update(cx, |_modal, cx| cx.emit(PlayerModerationEvent::Close));
        });
        Modal::new(
            "player-moderation-modal",
            on_close,
            modal_card(false, window, cx)
                .gap(theme_spacing(4.0))
                .min_w(px(MODAL_MIN_WIDTH))
                .max_w(px(MODAL_MAX_WIDTH))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::H5)
                                .font_weight(FontWeight::BOLD)
                                .child(t_args(
                                    if is_ban {
                                        "settings:minecraftBridge.banTitle"
                                    } else {
                                        "settings:minecraftBridge.kickTitle"
                                    },
                                    &[("name", &name)],
                                )),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(if is_ban {
                                    t("settings:minecraftBridge.banDescription")
                                } else {
                                    t("settings:minecraftBridge.kickDescription")
                                }),
                        )
                        .when(in_game_ban_later, |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(muted)
                                    .child(t("settings:minecraftBridge.banInGameLater")),
                            )
                        }),
                )
                .child(body)
                .when_some(self.error.clone(), |card, error| {
                    card.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error),
                    )
                })
                .child(div().flex().flex_row().justify_end().child(buttons)),
        )
    }
}
