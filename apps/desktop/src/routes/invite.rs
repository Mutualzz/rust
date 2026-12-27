use gpui::{
    Context, FontWeight, IntoElement, Render, SharedString, Task, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::{RestClient, rest_message};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    INVITE_TYPE_FRIEND, InviteDetails, InviteSpace, RELATIONSHIP_FRIEND,
    RELATIONSHIP_OUTGOING_REQUEST,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, Skeleton, SkeletonLength, SkeletonProps,
    SkeletonVariant, StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::components::space::space_badge::space_badge;
use crate::components::space::space_icon::space_icon;
use crate::components::space::space_invite_backdrop::space_invite_backdrop;
use crate::components::user::user_avatar::user_avatar;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CARD_SIZE_WIDTH: f32 = 450.0;
const CARD_SIZE_HEIGHT: f32 = 300.0;
const CARD_RADIUS: f32 = 10.0;
const CARD_ELEVATION: i8 = 3;
const FRIEND_AVATAR_SIZE: f32 = 64.0;
const SPACE_ICON_SIZE: f32 = 48.0;
const SPACE_BADGE_LARGE_SIZE: f32 = 24.0;
const SKELETON_ICON_RADIUS: f32 = 14.0;
const SKELETON_LINE_WIDTH: f32 = 200.0;
const SKELETON_TITLE_WIDTH: f32 = 160.0;
const SKELETON_LINE_FONT_SIZE: f32 = 14.0;
const SKELETON_TITLE_FONT_SIZE: f32 = 26.0;
const SKELETON_BUTTON_HEIGHT: f32 = 36.0;
pub const RETRY_COUNT: u32 = 2;

pub fn invite_key(code: &str) -> QueryKey {
    QueryKey::new(["invite", code])
}

pub struct InvitePage {
    code: String,
    rest: RestClient,
    chat: WeakEntity<ChatView>,
    deep_link: bool,
    joining: bool,
    join_started: bool,
    adding_friend: bool,
    _load_task: Task<()>,
}

impl InvitePage {
    pub fn new(
        code: String,
        rest: RestClient,
        chat: WeakEntity<ChatView>,
        deep_link: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut page = Self {
            code,
            rest,
            chat,
            deep_link,
            joining: false,
            join_started: false,
            adding_friend: false,
            _load_task: Task::ready(()),
        };
        page.load(cx);
        page
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let code = self.code.clone();
        let key = invite_key(&code);
        let settled = query_client::fetch_query(
            &key,
            QueryOptions {
                retry: RETRY_COUNT,
                ..QueryOptions::default()
            },
            move || {
                let rest = rest.clone();
                let code = code.clone();
                async move { rest.invite(&code).await }
            },
            cx,
        );
        self._load_task = cx.spawn(async move |page, cx| {
            settled.await;
            let _ = page.update(cx, |page, cx| {
                let state = query_client::state(&key, cx);
                if let Some(error) = state.error.filter(|_| !state.has_data) {
                    eprintln!("failed to load invite: {error}");
                    let _ = page.chat.update(cx, |chat, cx| chat.close_invite(cx));
                }
                cx.notify();
            });
        });
    }

    fn is_in_space(invite: &InviteDetails, current_user_id: Option<&str>) -> bool {
        let (Some(members), Some(user_id)) = (
            invite
                .space
                .as_ref()
                .and_then(|space| space.members.as_ref()),
            current_user_id,
        ) else {
            return false;
        };
        members.iter().any(|member| member.user_id == user_id)
    }

    fn go_to_space(&self, invite: &InviteDetails, cx: &mut Context<Self>) {
        let Some(space_id) = invite.space_id.clone() else {
            return;
        };
        let channel_id = invite.channel_id.clone();
        let _ = self.chat.update(cx, |chat, cx| {
            chat.finish_invite_join(space_id, channel_id, cx)
        });
    }

    fn accept(&mut self, invite: InviteDetails, cx: &mut Context<Self>) {
        let Some(space_id) = invite.space.as_ref().map(|space| space.id.clone()) else {
            return;
        };
        self.joining = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = invite.channel_id.clone();
        let code = invite.code.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.join_space(&space_id, channel_id.as_deref(), &code)
                .await
        });
        cx.spawn(async move |page, cx| {
            let result = request.await;
            let _ = page.update(cx, |page, cx| {
                page.joining = false;
                match result {
                    Ok(()) => page.go_to_space(&invite, cx),
                    Err(error) => {
                        crate::components::toast::show_error(rest_message(&error), cx);
                        let _ = page.chat.update(cx, |chat, cx| {
                            if chat.needs_onboarding(cx) {
                                chat.close_invite(cx);
                            }
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn invite_space_icon_url(&self, space: &InviteSpace) -> Option<String> {
        self.rest.invite_space_icon_url(space)
    }

    fn joins_automatically(&self, cx: &gpui::App) -> bool {
        self.deep_link
            || self
                .chat
                .upgrade()
                .is_some_and(|chat| chat.read(cx).needs_onboarding(cx))
    }

    fn is_nsfw_blocked(
        &self,
        invite: &InviteDetails,
        current_user_id: Option<&str>,
        cx: &gpui::App,
    ) -> bool {
        let nsfw_enabled = self
            .chat
            .upgrade()
            .is_some_and(|chat| chat.read(cx).nsfw_enabled(cx));
        invite
            .space
            .as_ref()
            .is_some_and(|space| space.nsfw == Some(true))
            && !nsfw_enabled
            && !Self::is_in_space(invite, current_user_id)
    }

    fn join_automatically(
        &mut self,
        invite: InviteDetails,
        current_user_id: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if self.join_started {
            return;
        }
        self.join_started = true;
        let is_in_space = Self::is_in_space(&invite, current_user_id);
        let page = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = page.update(cx, |page, cx| {
                if is_in_space {
                    page.go_to_space(&invite, cx);
                } else {
                    page.accept(invite, cx);
                }
            });
        });
    }

    fn render_joining(&self, invite: &InviteDetails, cx: &mut Context<Self>) -> gpui::AnyElement {
        let title = invite.space.as_ref().map_or_else(
            || t("auth:invite.joining"),
            |space| t_args("auth:invite.joiningSpace", &[("spaceName", &space.name)]),
        );
        let icon = invite.space.as_ref().map(|space| {
            let icon_url = self.invite_space_icon_url(space);
            space_icon(
                "invite-joining-icon",
                &space.name,
                icon_url,
                false,
                SPACE_ICON_SIZE,
                cx,
            )
            .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(theme_spacing(2.0))
            .children(icon)
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .into_any_element()
    }

    fn accept_friend(&mut self, cx: &mut Context<Self>) {
        self.adding_friend = true;
        cx.notify();
        let code = self.code.clone();
        let page = cx.weak_entity();
        let _ = self.chat.update(cx, |chat, cx| {
            chat.accept_friend_invite(
                code,
                Box::new(move |succeeded, cx| {
                    let _ = page.update(cx, |page, cx| {
                        page.adding_friend = false;
                        cx.notify();
                        if succeeded {
                            let _ = page
                                .chat
                                .update(cx, |chat, cx| chat.finish_friend_invite(cx));
                        }
                    });
                }),
                cx,
            );
        });
    }

    fn render_skeleton(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(1.5))
                    .child(Skeleton::new(
                        "invite-skeleton-icon",
                        SkeletonProps {
                            variant: SkeletonVariant::Rounded,
                            width: Some(SkeletonLength::Pixels(SPACE_ICON_SIZE)),
                            height: Some(SPACE_ICON_SIZE),
                            radius: Some(SKELETON_ICON_RADIUS),
                            ..SkeletonProps::default()
                        },
                    ))
                    .child(Skeleton::new(
                        "invite-skeleton-line",
                        SkeletonProps {
                            width: Some(SkeletonLength::Pixels(SKELETON_LINE_WIDTH)),
                            font_size: Some(SKELETON_LINE_FONT_SIZE),
                            ..SkeletonProps::default()
                        },
                    ))
                    .child(Skeleton::new(
                        "invite-skeleton-title",
                        SkeletonProps {
                            width: Some(SkeletonLength::Pixels(SKELETON_TITLE_WIDTH)),
                            font_size: Some(SKELETON_TITLE_FONT_SIZE),
                            ..SkeletonProps::default()
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .px(theme_spacing(10.0))
                    .mb(theme_spacing(4.0))
                    .child(Skeleton::new(
                        "invite-skeleton-button",
                        SkeletonProps {
                            variant: SkeletonVariant::Rounded,
                            width: Some(SkeletonLength::Pixels(0.0)),
                            height: Some(SKELETON_BUTTON_HEIGHT),
                            ..SkeletonProps::default()
                        },
                    )),
            )
    }

    fn render_friend(
        &self,
        invite: &InviteDetails,
        current_user_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let secondary = cx.theme().typography.colors.secondary;
        let invite_user = invite.user.as_ref().or(invite.inviter.as_ref());
        let invite_user_id = invite.user_id.as_deref().or(invite.inviter_id.as_deref());
        let relationship_type = invite_user_id.and_then(|user_id| {
            self.chat
                .upgrade()
                .and_then(|chat| chat.read(cx).relationship_type_with(user_id, cx))
        });
        let is_self = invite_user_id.is_some() && invite_user_id == current_user_id;
        let is_friend = relationship_type == Some(RELATIONSHIP_FRIEND);
        let is_pending = relationship_type == Some(RELATIONSHIP_OUTGOING_REQUEST);
        let label = if is_self {
            t("auth:invite.thisIsYourInviteLink")
        } else if is_friend {
            t("auth:invite.friends")
        } else if is_pending {
            t("auth:invite.pending")
        } else {
            t("auth:invite.addFriend")
        };
        let disabled = self.adding_friend || is_self || is_friend || is_pending;
        let identity = match invite_user {
            Some(user) => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(user_avatar(
                    Some(user),
                    &self.rest,
                    FRIEND_AVATAR_SIZE,
                    false,
                    cx,
                ))
                .child(
                    div().text_center().child(
                        user.global_name
                            .clone()
                            .unwrap_or_else(|| user.username.clone()),
                    ),
                ),
            None => div()
                .text_center()
                .font_weight(FontWeight::BOLD)
                .child(t("auth:invite.friendInvite")),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div().flex().flex_1().items_center().justify_center().child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(identity)
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(secondary)
                                .text_center()
                                .child(t("auth:invite.wantsToBeFriend")),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .px(theme_spacing(10.0))
                    .mb(theme_spacing(4.0))
                    .gap(theme_spacing(1.5))
                    .child(
                        Button::new(
                            "invite-add-friend",
                            label,
                            ButtonProps {
                                expand: true,
                                disabled,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            move |page, _event, _window, cx| {
                                if !disabled {
                                    page.accept_friend(cx);
                                }
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    fn render_space(
        &self,
        invite: &InviteDetails,
        current_user_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(space) = invite.space.as_ref() else {
            return div().into_any_element();
        };
        let is_in_space = Self::is_in_space(invite, current_user_id);
        let nsfw_blocked = self.is_nsfw_blocked(invite, current_user_id, cx);
        let inviter_name = invite.inviter.as_ref().map(|inviter| {
            inviter
                .global_name
                .clone()
                .unwrap_or_else(|| inviter.username.clone())
        });
        let invite_text = match &inviter_name {
            Some(inviter_name) => t_args("auth:invite.invitedYouToJoin", &[("name", inviter_name)]),
            None => t("auth:invite.spaceInvite"),
        };
        let space_flags = space.flags.as_ref().map_or(0, |flags| flags.bits());
        let icon_url = self.invite_space_icon_url(space);
        let button_invite = invite.clone();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div().flex().flex_1().items_center().justify_center().child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(space_icon(
                            "invite-space-icon",
                            &space.name,
                            icon_url,
                            false,
                            SPACE_ICON_SIZE,
                            cx,
                        ))
                        .child(div().child(invite_text))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.0))
                                .child(
                                    div()
                                        .typography(TypographyLevel::H2)
                                        .font_weight(FontWeight::BOLD)
                                        .child(space.name.clone()),
                                )
                                .children(space_badge(
                                    "invite-space-badge",
                                    space_flags,
                                    SPACE_BADGE_LARGE_SIZE,
                                    cx,
                                )),
                        ),
                ),
            )
            .when(nsfw_blocked, |page| {
                page.child(
                    div()
                        .flex()
                        .justify_center()
                        .px(theme_spacing(10.0))
                        .mb(theme_spacing(1.5))
                        .text_center()
                        .typography(TypographyLevel::BodyMd)
                        .child(t("auth:invite.nsfwBlocked")),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .px(theme_spacing(10.0))
                    .mb(theme_spacing(4.0))
                    .gap(theme_spacing(1.5))
                    .child(
                        Button::new(
                            "invite-accept",
                            if is_in_space {
                                t("auth:invite.goToSpace")
                            } else {
                                t("auth:invite.acceptInBrowser")
                            },
                            ButtonProps {
                                expand: true,
                                disabled: self.joining || nsfw_blocked,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            move |page, _event, _window, cx| {
                                if is_in_space {
                                    page.go_to_space(&button_invite, cx);
                                } else {
                                    page.accept(button_invite.clone(), cx);
                                }
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    fn render_invalid(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(2.0))
                    .text_center()
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_weight(FontWeight::BOLD)
                            .child(t("auth:invite.invalidTitle")),
                    )
                    .child(div().child(t("auth:invite.invalidDescription"))),
            )
            .child(
                div().mx(theme_spacing(7.5)).mb(theme_spacing(2.5)).child(
                    Button::new(
                        "invite-continue",
                        t("auth:actions.continueToMutualzz"),
                        ButtonProps {
                            color: Color::Success.into(),
                            full_width: true,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|page, _event, _window, cx| {
                        let _ = page.chat.update(cx, |chat, cx| chat.close_invite(cx));
                    })),
                ),
            )
            .into_any_element()
    }
}

impl Render for InvitePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current_user_id = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .map(|user| user.id);
        let load =
            query_client::data::<Option<InviteDetails>>(&invite_key(&self.code), cx).cloned();
        let content = match &load {
            None => self.render_skeleton().into_any_element(),
            Some(Some(invite)) if invite.invite_type == INVITE_TYPE_FRIEND => {
                let invite = invite.clone();
                self.render_friend(&invite, current_user_id.as_deref(), cx)
            }
            Some(Some(invite))
                if invite.space.is_some()
                    && self.joins_automatically(cx)
                    && !self.is_nsfw_blocked(invite, current_user_id.as_deref(), cx) =>
            {
                let invite = invite.clone();
                self.join_automatically(invite.clone(), current_user_id.as_deref(), cx);
                self.render_joining(&invite, cx)
            }
            Some(Some(invite)) if invite.space.is_some() => {
                let invite = invite.clone();
                self.render_space(&invite, current_user_id.as_deref(), cx)
            }
            Some(Some(_)) => div().into_any_element(),
            Some(None) => self.render_invalid(cx),
        };
        let background_url = match &load {
            Some(Some(invite)) if invite.invite_type != INVITE_TYPE_FRIEND => {
                invite.space.as_ref().and_then(|space| {
                    self.rest.space_invite_background_url_for(
                        &space.id,
                        space.invite_background.as_deref(),
                    )
                })
            }
            _ => None,
        };
        let card = paper(
            PaperProps {
                elevation: CARD_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_center()
        .w(px(CARD_SIZE_WIDTH))
        .h(px(CARD_SIZE_HEIGHT))
        .p(theme_spacing(2.0))
        .rounded(px(CARD_RADIUS))
        .child(content);
        div()
            .id(SharedString::from(format!("invite-page-{}", self.code)))
            .size_full()
            .flex()
            .child(space_invite_backdrop(
                background_url,
                card.into_any_element(),
            ))
    }
}
