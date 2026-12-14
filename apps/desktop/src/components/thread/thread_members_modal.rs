use std::collections::HashSet;

use gpui::{Context, Entity, EventEmitter, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ThreadMember;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, PaperProps, StyledTypography,
    Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::thread_add_members_modal::{THREAD_MEMBERS_STALE_TIME, thread_members_key};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::components::{icon_button, tooltip};
use crate::stores::query_client;

const MODAL_WIDTH_FRACTION: f32 = 0.35;
const MODAL_HEIGHT_FRACTION: f32 = 0.75;
const MODAL_MIN_WIDTH: f32 = 352.0;
const MODAL_RADIUS: f32 = 12.0;
const ROW_MIN_HEIGHT: f32 = 52.0;
const AVATAR_SIZE: f32 = 36.0;

pub enum ThreadMembersEvent {
    Close,
    AddMembers,
}

pub struct ThreadMembersModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    thread_id: String,
    removing: HashSet<String>,
}

impl EventEmitter<ThreadMembersEvent> for ThreadMembersModal {}

impl ThreadMembersModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        thread_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_thread_id = thread_id.clone();
        query_client::ensure(
            &thread_members_key(&thread_id),
            QueryOptions {
                stale_time: THREAD_MEMBERS_STALE_TIME,
                ..QueryOptions::default()
            },
            move || {
                let rest = fetch_rest.clone();
                let thread_id = fetch_thread_id.clone();
                async move { rest.thread_members(&thread_id).await }
            },
            cx,
        );
        Self {
            rest,
            client_state,
            thread_id,
            removing: HashSet::new(),
        }
    }

    fn remove_member(&mut self, user_id: String, display_name: String, cx: &mut Context<Self>) {
        if !self.removing.insert(user_id.clone()) {
            return;
        }
        cx.notify();
        let rest = self.rest.clone();
        let thread_id = self.thread_id.clone();
        let request_user_id = user_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.remove_thread_member(&thread_id, &request_user_id)
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.removing.remove(&user_id);
                query_client::invalidate(&["thread-members", &modal.thread_id], cx);
                match result {
                    Ok(()) => crate::components::toast::show_success(
                        t_args(
                            "chat:threads.membersRemoveSuccess",
                            &[("name", &display_name)],
                        ),
                        cx,
                    ),
                    Err(error) => crate::components::toast::show_error(
                        super::thread_error_message(&error),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ThreadMembersModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let secondary = theme.typography.colors.secondary;
        let muted = theme.typography.colors.muted;
        let viewport = window.viewport_size();
        let state = self.client_state.read(cx);
        let thread = state.channels.get(&self.thread_id);
        let thread_name = thread
            .and_then(|thread| thread.name.clone())
            .unwrap_or_default();
        let space_id = thread
            .and_then(|thread| thread.space_id.clone())
            .unwrap_or_default();
        let can_remove_others = state.can_manage_threads(&self.thread_id)
            || (thread.is_some_and(|thread| thread.is_private_thread())
                && state.is_thread_owner(&self.thread_id));
        let can_add_members = state.can_add_thread_members(&self.thread_id);
        let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
        let known_members = state.known_space_members(&space_id);
        let thread_members =
            query_client::data::<Vec<ThreadMember>>(&thread_members_key(&self.thread_id), cx);
        let loaded = thread_members.is_some();
        let thread_members: Vec<ThreadMember> = thread_members.cloned().unwrap_or_default();

        let rows: Vec<gpui::AnyElement> = thread_members
            .iter()
            .map(|thread_member| {
                let known = known_members
                    .iter()
                    .find(|member| member.user_id == thread_member.user_id);
                let user = known
                    .and_then(|member| member.user.clone())
                    .or_else(|| thread_member.user.clone());
                let display_name = known
                    .map(|member| member.display_name())
                    .or_else(|| {
                        thread_member
                            .user
                            .as_ref()
                            .map(|user| user.global_name.clone().unwrap_or(user.username.clone()))
                    })
                    .unwrap_or_default();
                let username = user
                    .as_ref()
                    .map(|user| user.username.clone())
                    .unwrap_or_default();
                let can_remove = can_remove_others
                    && current_user_id.as_deref() != Some(thread_member.user_id.as_str());
                let user_id = thread_member.user_id.clone();
                let remove = can_remove.then(|| {
                    let remove_user = user_id.clone();
                    let remove_name = display_name.clone();
                    let modal = cx.weak_entity();
                    Tooltip::new(
                        SharedString::from(format!("thread-member-remove-tip-{user_id}")),
                        TooltipProps {
                            placement: TooltipPlacement::Top,
                            ..tooltip::props(t("chat:threads.membersRemove"))
                        },
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("thread-member-remove-{user_id}")),
                            Icon::new(IconName::X),
                            IconButtonProps {
                                variant: Variant::Plain,
                                color: Color::Danger.into(),
                                size: SizeValue::Size(Size::Sm),
                                disabled: self.removing.contains(&user_id),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t("chat:threads.membersRemove"))
                        .on_click(move |_event, _window, cx| {
                            let _ = modal.update(cx, |modal, cx| {
                                modal.remove_member(remove_user.clone(), remove_name.clone(), cx)
                            });
                        }),
                    )
                });
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(3.0))
                    .px(theme_spacing(2.5))
                    .py(theme_spacing(2.0))
                    .min_h(px(ROW_MIN_HEIGHT))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(2.5))
                            .flex_1()
                            .min_w_0()
                            .child(user_avatar_with_cosmetics(
                                user.as_ref(),
                                &self.rest,
                                AVATAR_SIZE,
                                false,
                                AvatarCosmetics {
                                    member: known
                                        .and_then(|member| member.equipped_cosmetics.as_ref()),
                                    ..AvatarCosmetics::default()
                                },
                                cx,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .truncate()
                                            .child(display_name),
                                    )
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(muted)
                                            .truncate()
                                            .child(format!("@{username}")),
                                    ),
                            ),
                    )
                    .children(remove)
                    .into_any_element()
            })
            .collect();

        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .h(viewport.height * MODAL_HEIGHT_FRACTION)
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .min_w(px(MODAL_MIN_WIDTH))
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .p(theme_spacing(4.0))
                .gap(theme_spacing(2.5))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .typography(TypographyLevel::H4)
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(t("chat:threads.members")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(secondary)
                                .child(t_args(
                                    "chat:threads.membersDescription",
                                    &[("name", &thread_name)],
                                )),
                        ),
                )
                .child(
                    div()
                        .id("thread-members-list")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .when(loaded && thread_members.is_empty(), |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(t("chat:threads.membersEmpty")),
                            )
                        })
                        .children(rows),
                ),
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
            .flex_none()
            .gap(theme_spacing(2.5))
            .p(theme_spacing(4.0))
            .child(
                Button::new(
                    "thread-members-close",
                    t("common:close"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Neutral.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(
                    cx.listener(|_modal, _event, _window, cx| cx.emit(ThreadMembersEvent::Close)),
                ),
            )
            .when(can_add_members, |footer| {
                footer.child(
                    Button::new(
                        "thread-members-add",
                        t("chat:threads.addMembers"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            color: Color::Primary.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(cx.listener(|_modal, _event, _window, cx| {
                        cx.emit(ThreadMembersEvent::AddMembers)
                    })),
                )
            }),
        )
    }
}
