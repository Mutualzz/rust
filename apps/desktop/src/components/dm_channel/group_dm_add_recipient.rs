use gpui::{
    Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_tokio::Tokio;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, Input, InputProps, InputState,
    InputStateEvent, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use super::GROUP_DM_MAX_RECIPIENTS;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const MODAL_WIDTH_FRACTION: f32 = 0.25;
const MODAL_RADIUS: f32 = 12.0;
const LIST_MAX_HEIGHT_FRACTION: f32 = 0.4;
const ROW_RADIUS: f32 = 10.0;
const AVATAR_SIZE: f32 = 36.0;

pub enum GroupDmAddRecipientEvent {
    Close,
}

pub struct GroupDmAddRecipientModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    channel_id: String,
    search: Entity<InputState>,
    selected: Option<String>,
    hovered: Option<String>,
    pending: bool,
    _subscription: Subscription,
}

impl EventEmitter<GroupDmAddRecipientEvent> for GroupDmAddRecipientModal {}

pub fn recipient_matches(user: &User, search: &str) -> bool {
    let query = search.to_lowercase();
    search.trim().is_empty()
        || user.display_name().to_lowercase().contains(&query)
        || user.username.to_lowercase().contains(&query)
}

impl GroupDmAddRecipientModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        channel_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx
            .new(|cx| InputState::new(cx).with_placeholder(t("space:invites.modal.searchFriends")));
        crate::stores::member_search::search_mutual(&client_state, "", cx);
        let subscription = cx.subscribe(&search, |modal, input, _event: &InputStateEvent, cx| {
            let query = input.read(cx).text().to_owned();
            crate::stores::member_search::search_mutual(&modal.client_state, &query, cx);
            cx.notify();
        });
        Self {
            rest,
            client_state,
            channel_id,
            search,
            selected: None,
            hovered: None,
            pending: false,
            _subscription: subscription,
        }
    }

    fn toggle(&mut self, user_id: &str, cx: &mut Context<Self>) {
        self.selected = if self.selected.as_deref() == Some(user_id) {
            None
        } else {
            Some(user_id.to_owned())
        };
        cx.notify();
    }

    fn add_recipient(&mut self, cx: &mut Context<Self>) {
        let Some(recipient_id) = self.selected.clone() else {
            return;
        };
        if self.pending {
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.add_group_dm_recipient(&channel_id, &recipient_id)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let succeeded = request.await.is_ok();
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                if succeeded {
                    cx.emit(GroupDmAddRecipientEvent::Close);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for GroupDmAddRecipientModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let secondary = theme.typography.colors.secondary;
        let viewport = window.viewport_size();
        let search_text = self.search.read(cx).text().to_owned();
        let (current_count, suggestions): (usize, Vec<User>) = {
            let state = self.client_state.read(cx);
            let existing: Vec<String> = state
                .channels
                .get(&self.channel_id)
                .and_then(|channel| channel.recipients.as_ref())
                .map(|recipients| recipients.iter().map(|user| user.id.clone()).collect())
                .unwrap_or_default();
            (
                existing.len(),
                state
                    .suggested_group_dm_recipients()
                    .into_iter()
                    .filter(|user| !existing.contains(&user.id))
                    .filter(|user| recipient_matches(user, &search_text))
                    .cloned()
                    .collect(),
            )
        };
        let is_full = current_count >= GROUP_DM_MAX_RECIPIENTS;
        let spots = GROUP_DM_MAX_RECIPIENTS.saturating_sub(current_count);
        let rows: Vec<gpui::AnyElement> = suggestions
            .iter()
            .map(|user| {
                let hovered = self.hovered.as_deref() == Some(user.id.as_str());
                let selected = self.selected.as_deref() == Some(user.id.as_str());
                let hover_id = user.id.clone();
                let click_id = user.id.clone();
                let check_id = user.id.clone();
                let check_modal = cx.weak_entity();
                paper(
                    PaperProps {
                        variant: PaperVariant::Elevation,
                        elevation: if hovered { 3 } else { 1 },
                        ..paper::default_props()
                    },
                    cx,
                )
                .shadow_none()
                .id(SharedString::from(format!("group-dm-add-{}", user.id)))
                .flex_row()
                .justify_between()
                .items_center()
                .p(theme_spacing(2.5))
                .rounded(px(ROW_RADIUS))
                .cursor_pointer()
                .on_hover(cx.listener(move |modal, hovered: &bool, _window, cx| {
                    if *hovered {
                        modal.hovered = Some(hover_id.clone());
                    } else if modal.hovered.as_deref() == Some(hover_id.as_str()) {
                        modal.hovered = None;
                    }
                    cx.notify();
                }))
                .on_click(
                    cx.listener(move |modal, _event, _window, cx| modal.toggle(&click_id, cx)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.5))
                        .child(user_avatar(Some(user), &self.rest, AVATAR_SIZE, false, cx))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.25))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(user.display_name().to_owned()),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(secondary)
                                        .child(format!("@{}", user.username)),
                                ),
                        ),
                )
                .child(
                    Checkbox::new(
                        SharedString::from(format!("group-dm-add-check-{}", user.id)),
                        CheckboxProps {
                            checked: selected,
                            size: SizeValue::Size(Size::Lg),
                            ..CheckboxProps::default()
                        },
                    )
                    .on_change(move |_checked, _window, cx| {
                        let _ = check_modal.update(cx, |modal, cx| modal.toggle(&check_id, cx));
                    }),
                )
                .into_any_element()
            })
            .collect();
        let empty = rows.is_empty();
        let pending = self.pending;
        let has_selection = self.selected.is_some();
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .gap(theme_spacing(2.5))
        .rounded(px(MODAL_RADIUS))
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(5.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyLg)
                                .font_weight(FontWeight::BOLD)
                                .child(t("chat:header.dm.addToGroup")),
                        )
                        .child(if is_full {
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(theme.colors.danger)
                                .child(t_args(
                                    "chat:groupDm.groupFullCount",
                                    &[
                                        ("current", &current_count),
                                        ("max", &GROUP_DM_MAX_RECIPIENTS),
                                    ],
                                ))
                        } else {
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(secondary)
                                .child(t_count("chat:groupDm.spotsRemaining", spots as i64, &[]))
                        }),
                )
                .when(!is_full, |column| {
                    column.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(2.5))
                            .child(Input::new(
                                "group-dm-add-search",
                                &self.search,
                                InputProps {
                                    full_width: true,
                                    ..InputProps::default()
                                },
                            ))
                            .child(
                                div()
                                    .id("group-dm-add-list")
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(1.25))
                                    .max_h(viewport.height * LIST_MAX_HEIGHT_FRACTION)
                                    .overflow_y_scroll()
                                    .when(empty, |list| {
                                        list.child(
                                            div()
                                                .typography(TypographyLevel::BodySm)
                                                .text_color(secondary)
                                                .child(if search_text.trim().is_empty() {
                                                    t("chat:groupDm.noFriendsToAdd")
                                                } else {
                                                    t("space:invites.modal.noResults")
                                                }),
                                        )
                                    })
                                    .children(rows),
                            ),
                    )
                }),
        )
        .child(
            paper(
                PaperProps {
                    elevation: paper::embossed(5, 3),
                    ..paper::default_props()
                },
                cx,
            )
            .border_b_0()
            .border_l_0()
            .border_r_0()
            .flex_row()
            .gap(theme_spacing(2.5))
            .p(theme_spacing(5.0))
            .child(
                Button::new(
                    "group-dm-add-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Neutral.into(),
                        disabled: pending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|_modal, _event, _window, cx| {
                    cx.emit(GroupDmAddRecipientEvent::Close)
                })),
            )
            .child(
                Button::new(
                    "group-dm-add-confirm",
                    t("chat:header.dm.addToGroup"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Primary.into(),
                        disabled: !has_selection || pending || is_full,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| modal.add_recipient(cx))),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipient_search_ignores_case() {
        let user: User = serde_json::from_value(serde_json::json!({
            "id": "1",
            "username": "azrael",
            "globalName": "Azzy",
        }))
        .expect("user");
        assert!(recipient_matches(&user, "AZZ"));
        assert!(recipient_matches(&user, "Zra"));
        assert!(recipient_matches(&user, ""));
        assert!(!recipient_matches(&user, "bob"));
    }
}
