use gpui::{
    Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{ClientState, KnownSpaceMember, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ThreadMember;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, Input, InputProps, InputState,
    InputStateEvent, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, dynamic_elevation, theme_spacing};
use std::time::Duration;

use crate::components::paper::{self, paper};
use crate::components::space_settings::role_add_members::eligible_member_matches;
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::stores::query_client;

const MAX_THREAD_MEMBERS_AT_ONCE: usize = 10;
const THREAD_MEMBERS_KEY: &str = "thread-members";
pub(super) const THREAD_MEMBERS_STALE_TIME: Duration = Duration::from_secs(30);
const MODAL_WIDTH_FRACTION: f32 = 0.35;
const MODAL_HEIGHT_FRACTION: f32 = 0.75;
const MODAL_MIN_WIDTH: f32 = 352.0;
const MODAL_RADIUS: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_HOVER_ELEVATION: i8 = 6;
const DISABLED_OPACITY: f32 = 0.5;
const AVATAR_SIZE: f32 = 36.0;

pub enum ThreadAddMembersEvent {
    Close,
}

pub struct ThreadAddMembersModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    thread_id: String,
    space_id: String,
    search: Entity<InputState>,
    selected: Vec<String>,
    pending: bool,
    _subscription: Subscription,
}

impl EventEmitter<ThreadAddMembersEvent> for ThreadAddMembersModal {}

pub fn thread_members_key(thread_id: &str) -> QueryKey {
    QueryKey::new([THREAD_MEMBERS_KEY, thread_id])
}

impl ThreadAddMembersModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        thread_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let space_id = client_state
            .read(cx)
            .channels
            .get(&thread_id)
            .and_then(|thread| thread.space_id.clone())
            .unwrap_or_default();
        let search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("chat:threads.addMembersSearch")));
        crate::stores::member_search::request_role(&client_state, &space_id, &space_id, cx);
        let subscription = cx.subscribe(&search, |modal, input, _event: &InputStateEvent, cx| {
            let query = input.read(cx).text().to_owned();
            crate::stores::member_search::search(&modal.client_state, &modal.space_id, &query, cx);
            cx.notify();
        });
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
            space_id,
            search,
            selected: Vec::new(),
            pending: false,
            _subscription: subscription,
        }
    }

    fn thread_name(&self, cx: &gpui::App) -> String {
        self.client_state
            .read(cx)
            .channels
            .get(&self.thread_id)
            .and_then(|thread| thread.name.clone())
            .unwrap_or_default()
    }

    fn eligible_members(&self, cx: &gpui::App) -> Vec<KnownSpaceMember> {
        let state = self.client_state.read(cx);
        let Some(parent_id) = state
            .channels
            .get(&self.thread_id)
            .and_then(|thread| thread.parent_id.clone())
        else {
            return Vec::new();
        };
        let thread_member_ids: Vec<String> =
            query_client::data::<Vec<ThreadMember>>(&thread_members_key(&self.thread_id), cx)
                .map(|members| {
                    members
                        .iter()
                        .map(|member| member.user_id.clone())
                        .collect()
                })
                .unwrap_or_default();
        state
            .known_space_members(&self.space_id)
            .into_iter()
            .filter(|member| !thread_member_ids.contains(&member.user_id))
            .filter(|member| {
                state.member_can_view_channel(&parent_id, &member.user_id, &member.role_ids)
            })
            .collect()
    }

    fn toggle(&mut self, user_id: &str, cx: &mut Context<Self>) {
        if let Some(index) = self.selected.iter().position(|id| id == user_id) {
            self.selected.remove(index);
        } else if self.selected.len() < MAX_THREAD_MEMBERS_AT_ONCE {
            self.selected.push(user_id.to_owned());
        }
        cx.notify();
    }

    fn add_members(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_empty() || self.pending {
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let thread_id = self.thread_id.clone();
        let user_ids = self.selected.clone();
        let request = Tokio::spawn_result(cx, async move {
            for user_id in &user_ids {
                rest.add_thread_member(&thread_id, user_id).await?;
            }
            anyhow::Ok(())
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                query_client::invalidate(&[THREAD_MEMBERS_KEY, &modal.thread_id], cx);
                match result {
                    Ok(()) => {
                        crate::components::toast::show_success(
                            t("chat:threads.addMembersSuccess"),
                            cx,
                        );
                        cx.emit(ThreadAddMembersEvent::Close);
                    }
                    Err(error) => {
                        crate::components::toast::show_error(
                            super::thread_error_message(&error),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for ThreadAddMembersModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let secondary = theme.typography.colors.secondary;
        let hover = dynamic_elevation(theme.colors.surface.solid(), ROW_HOVER_ELEVATION);
        let viewport = window.viewport_size();
        let thread_name = self.thread_name(cx);
        let eligible = self.eligible_members(cx);
        let query = self.search.read(cx).text().to_owned();
        let members: Vec<KnownSpaceMember> = eligible
            .iter()
            .filter(|member| eligible_member_matches(member, &query))
            .cloned()
            .collect();
        let at_limit = self.selected.len() >= MAX_THREAD_MEMBERS_AT_ONCE;
        let rows: Vec<gpui::AnyElement> = members
            .iter()
            .map(|member| {
                let selected = self.selected.contains(&member.user_id);
                let disabled = !selected && at_limit;
                let toggle_user = member.user_id.clone();
                let check_user = member.user_id.clone();
                let check_modal = cx.weak_entity();
                div()
                    .id(SharedString::from(format!(
                        "thread-add-member-{}",
                        member.user_id
                    )))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .p(theme_spacing(2.5))
                    .rounded(px(ROW_RADIUS))
                    .when(disabled, |row| {
                        row.opacity(DISABLED_OPACITY).cursor_not_allowed()
                    })
                    .when(!disabled, |row| {
                        row.cursor_pointer().hover(move |style| style.bg(hover))
                    })
                    .on_click(cx.listener(move |modal, _event, _window, cx| {
                        if !disabled {
                            modal.toggle(&toggle_user, cx)
                        }
                    }))
                    .child(
                        Checkbox::new(
                            SharedString::from(format!(
                                "thread-add-member-check-{}",
                                member.user_id
                            )),
                            CheckboxProps {
                                checked: selected,
                                disabled,
                                ..CheckboxProps::default()
                            },
                        )
                        .on_change(move |_checked, _window, cx| {
                            if disabled {
                                return;
                            }
                            let _ =
                                check_modal.update(cx, |modal, cx| modal.toggle(&check_user, cx));
                        }),
                    )
                    .child(user_avatar_with_cosmetics(
                        member.user.as_ref(),
                        &self.rest,
                        AVATAR_SIZE,
                        false,
                        AvatarCosmetics {
                            member: member.equipped_cosmetics.as_ref(),
                            ..AvatarCosmetics::default()
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.25))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(member.display_name()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(secondary)
                                    .child(format!("@{}", member.username().unwrap_or_default())),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        let selected_count = self.selected.len();
        let pending = self.pending;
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
                                .font_weight(FontWeight::BOLD)
                                .child(t("chat:threads.addMembers")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(secondary)
                                .child(t_args(
                                    "chat:threads.addMembersDescription",
                                    &[("max", &MAX_THREAD_MEMBERS_AT_ONCE), ("name", &thread_name)],
                                )),
                        ),
                )
                .child(
                    Input::new(
                        "thread-add-members-search",
                        &self.search,
                        InputProps {
                            full_width: true,
                            ..InputProps::default()
                        },
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                )
                .child(
                    div()
                        .id("thread-add-members-list")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .gap(theme_spacing(1.25))
                        .overflow_y_scroll()
                        .when(eligible.is_empty(), |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(t("chat:threads.addMembersNoEligible")),
                            )
                        })
                        .when(!eligible.is_empty() && members.is_empty(), |column| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(secondary)
                                    .child(t("chat:threads.addMembersEmptySearch")),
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
                    "thread-add-members-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Neutral.into(),
                        disabled: pending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(
                    cx.listener(|_modal, _event, _window, cx| {
                        cx.emit(ThreadAddMembersEvent::Close)
                    }),
                ),
            )
            .child(
                Button::new(
                    "thread-add-members-confirm",
                    if selected_count > 0 {
                        t_args(
                            "chat:threads.addMembersButton",
                            &[("count", &selected_count)],
                        )
                    } else {
                        t("common:add").to_owned()
                    },
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Primary.into(),
                        disabled: selected_count == 0 || pending,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| modal.add_members(cx))),
            ),
        )
    }
}
