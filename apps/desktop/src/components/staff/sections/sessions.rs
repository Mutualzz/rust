use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_client::staff::StaffSession;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper;
use crate::components::staff::{muted_text, shadowless_paper, spawn_staff_request};
use crate::components::toast;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 480.0;
const CARD_RADIUS: f32 = 10.0;

pub fn sessions_key(user_id: &str) -> QueryKey {
    QueryKey::new(["staff-sessions".to_owned(), user_id.to_owned()])
}

pub struct StaffUserSessionsSection {
    rest: RestClient,
    user_id: String,
    protected_target: bool,
    revoking: bool,
}

impl StaffUserSessionsSection {
    pub fn new(
        rest: RestClient,
        user_id: String,
        protected_target: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_user_id = user_id.clone();
        query_client::ensure(
            &sessions_key(&user_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let user_id = fetch_user_id.clone();
                async move { rest.staff_sessions(&user_id).await }
            },
            cx,
        );
        Self {
            rest,
            user_id,
            protected_target,
            revoking: false,
        }
    }

    pub fn sync(&mut self, protected_target: bool) {
        self.protected_target = protected_target;
    }

    fn revoke(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.revoking = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        spawn_staff_request(
            async move { rest.staff_revoke_session(&user_id, &session_id).await },
            |section: &mut Self, result, cx| {
                section.revoking = false;
                match result {
                    Ok(()) => {
                        query_client::invalidate(&["staff-sessions", &section.user_id], cx);
                        query_client::invalidate(&["staff-actions", &section.user_id], cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserSessionsSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sessions = query_client::data::<Vec<StaffSession>>(&sessions_key(&self.user_id), cx)
            .cloned()
            .unwrap_or_default();
        if sessions.is_empty() {
            return muted_text(t("staff:user.sessions.empty"), cx).into_any_element();
        }
        let muted = cx.theme().typography.colors.muted;
        let now_ms = chrono::Utc::now().timestamp_millis();
        let cards = sessions.into_iter().map(|session| {
            let session_id = session.session_id.clone();
            shadowless_paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    elevation: paper::embossed(1, 0),
                    ..PaperProps::default()
                },
                cx,
            )
            .rounded(px(CARD_RADIUS))
            .p(theme_spacing(1.5))
            .flex_row()
            .justify_between()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.1))
                    .child(div().typography(TypographyLevel::BodySm).child(t_args(
                        "staff:user.sessions.created",
                        &[(
                            "relative",
                            &relative_time_from_now(session.created_at, now_ms),
                        )],
                    )))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t_args(
                                "staff:user.sessions.lastUsed",
                                &[(
                                    "relative",
                                    &relative_time_from_now(session.last_used_at, now_ms),
                                )],
                            )),
                    ),
            )
            .when(!self.protected_target, |card| {
                card.child(
                    Button::new(
                        SharedString::from(format!("staff-session-revoke-{}", session.session_id)),
                        t("staff:user.sessions.revoke"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Danger.into(),
                            variant: Variant::Soft,
                            disabled: self.revoking,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(cx.listener(
                        move |section, _event, _window, cx| section.revoke(session_id.clone(), cx),
                    )),
                )
            })
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .max_w(px(CONTENT_MAX_WIDTH))
            .when(self.protected_target, |column| {
                column.child(muted_text(
                    t("staff:user.actions.founderProtectedBanner"),
                    cx,
                ))
            })
            .children(cards.collect::<Vec<_>>())
            .into_any_element()
    }
}
