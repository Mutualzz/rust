use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_client::{MeSession, RestClient};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::modals::logout_other_sessions_confirm::{
    LogoutOtherSessionsConfirmProps, logout_other_sessions_confirm,
};
use crate::components::paper::{self, paper};
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::user_settings::{SettingsToast, ToastHandler};
use crate::stores::query_client;

const SESSION_RADIUS: f32 = 10.0;
const SESSIONS_QUERY_KEY: &[&str] = &["me-sessions"];

fn sessions_key() -> QueryKey {
    QueryKey::new(SESSIONS_QUERY_KEY.iter().copied())
}
const SKELETON_COUNT: usize = 3;

pub struct ActiveSessionsState {
    rest: RestClient,
    toast: ToastHandler,
    revoking_session: bool,
    revoking_others: bool,
    confirm_open: bool,
}

impl ActiveSessionsState {
    fn new(rest: RestClient, toast: ToastHandler, cx: &mut Context<Self>) -> Self {
        let mut state = Self {
            rest,
            toast,
            revoking_session: false,
            revoking_others: false,
            confirm_open: false,
        };
        state.fetch(cx);
        state
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure(
            &sessions_key(),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                async move { rest.me_sessions().await }
            },
            cx,
        );
    }

    fn revoke_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.revoking_session = true;
        cx.notify();
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.revoke_session(&session_id).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.revoking_session = false;
                let toast = state.toast.clone();
                match result {
                    Ok(()) => {
                        query_client::invalidate(SESSIONS_QUERY_KEY, cx);
                        toast(
                            SettingsToast::Success(t("settings:account.sessionRevoked").to_owned()),
                            cx,
                        );
                    }
                    Err(error) => toast(
                        SettingsToast::Error(mutualzz_client::format_rest_error(
                            &error,
                            &t("settings:account.sessionRevokeError"),
                        )),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn revoke_others(&mut self, cx: &mut Context<Self>) {
        self.revoking_others = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.revoke_other_sessions().await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.revoking_others = false;
                let toast = state.toast.clone();
                match result {
                    Ok(()) => {
                        state.confirm_open = false;
                        query_client::invalidate(SESSIONS_QUERY_KEY, cx);
                        toast(
                            SettingsToast::Success(
                                t("settings:account.otherSessionsRevoked").to_owned(),
                            ),
                            cx,
                        );
                    }
                    Err(error) => toast(
                        SettingsToast::Error(mutualzz_client::format_rest_error(
                            &error,
                            &t("settings:account.otherSessionsRevokeError"),
                        )),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn active_sessions_settings(
    rest: &RestClient,
    toast: ToastHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rest = rest.clone();
    let state = window.use_keyed_state("active-sessions-state", cx, move |_window, cx| {
        ActiveSessionsState::new(rest, toast, cx)
    });
    let snapshot = state.read(cx);
    let sessions_state = query_client::state(&sessions_key(), cx);
    let sessions: Option<Vec<MeSession>> =
        query_client::data::<Vec<MeSession>>(&sessions_key(), cx)
            .cloned()
            .or_else(|| sessions_state.is_error().then(Vec::new));
    let Some(sessions) = sessions else {
        return list_skeleton(
            "sessions-skeleton",
            mutualzz_i18n::t("settings:account.loadingSessions"),
            SKELETON_COUNT,
            ListRowSkeletonProps {
                action: true,
                ..ListRowSkeletonProps::default()
            },
            cx,
        )
        .into_any_element();
    };
    let muted = cx.theme().typography.colors.muted;
    if sessions.is_empty() {
        return div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("settings:account.noSessions"))
            .into_any_element();
    }
    let pending = snapshot.revoking_session || snapshot.revoking_others;
    let confirm_open = snapshot.confirm_open;
    let revoking_others = snapshot.revoking_others;
    let has_other_sessions = sessions.iter().any(|session| !session.current);
    let now_ms = chrono::Utc::now().timestamp_millis();

    let open_state = state.clone();
    let revoke_others_button = has_other_sessions.then(|| {
        div().flex().child(
            Button::new(
                "logout-other-sessions",
                t("settings:account.logoutOtherSessions"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Outlined,
                    color: Color::Danger.into(),
                    disabled: pending,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                open_state.update(cx, |state, cx| {
                    state.confirm_open = true;
                    cx.notify();
                });
            }),
        )
    });

    let rows: Vec<AnyElement> = sessions
        .iter()
        .map(|session| session_row(session, pending, now_ms, &state, cx))
        .collect();

    let confirm = confirm_open.then(|| {
        let close_state = state.clone();
        let confirm_state = state.clone();
        logout_other_sessions_confirm(
            LogoutOtherSessionsConfirmProps {
                pending: revoking_others,
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.confirm_open = false;
                        cx.notify();
                    });
                }),
                on_confirm: Rc::new(move |_window, cx| {
                    confirm_state.update(cx, |state, cx| state.revoke_others(cx));
                }),
            },
            window,
            cx,
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .children(revoke_others_button)
        .children(rows)
        .children(confirm)
        .into_any_element()
}

fn session_row(
    session: &MeSession,
    pending: bool,
    now_ms: i64,
    state: &Entity<ActiveSessionsState>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let label = if session.current {
        t("settings:account.currentSession")
    } else {
        t("settings:account.otherSession")
    };
    let revoke_state = state.clone();
    let session_id = session.session_id.clone();
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .justify_between()
    .items_center()
    .p(theme_spacing(1.5))
    .rounded(px(SESSION_RADIUS))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.25))
            .min_w_0()
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .font_weight(FontWeight::BOLD)
                    .child(label),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t_args(
                        "settings:account.sessionLastActive",
                        &[(
                            "time",
                            &relative_time_from_now(session.last_used_at, now_ms),
                        )],
                    )),
            ),
    )
    .when(!session.current, |row| {
        row.child(
            Button::new(
                SharedString::from(format!("revoke-session-{}", session.session_id)),
                t("settings:account.revokeSession"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Outlined,
                    color: Color::Danger.into(),
                    disabled: pending,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, _window, cx| {
                let session_id = session_id.clone();
                revoke_state.update(cx, |state, cx| state.revoke_session(session_id, cx));
            }),
        )
    })
    .into_any_element()
}
