use gpui::{
    Context, FontWeight, HighlightStyle, IntoElement, Render, StyledText, Window, div, prelude::*,
    px,
};
use gpui_phosphor::IconName;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, StaffAction, describe_action, format_staff_date, next_page_before,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::staff::{load_more_button, muted_text, spawn_staff_request, staff_card};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 560.0;

type ActionPages = Vec<Vec<StaffAction>>;

pub fn actions_key(user_id: &str) -> QueryKey {
    QueryKey::new(["staff-actions".to_owned(), user_id.to_owned()])
}

fn action_text(action: &str) -> String {
    match describe_action(action) {
        Ok(description) => {
            let args: Vec<(&str, &dyn std::fmt::Display)> = description
                .args
                .iter()
                .map(|(name, value)| (*name, value as &dyn std::fmt::Display))
                .collect();
            t_args(description.key, &args)
        }
        Err(raw) => raw,
    }
}

pub struct StaffUserAuditSection {
    rest: RestClient,
    user_id: String,
    fetching_next: bool,
}

impl StaffUserAuditSection {
    pub fn new(rest: RestClient, user_id: String, cx: &mut Context<Self>) -> Self {
        let fetch_rest = rest.clone();
        let fetch_user_id = user_id.clone();
        query_client::ensure_finished(
            &actions_key(&user_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let user_id = fetch_user_id.clone();
                async move { rest.staff_actions(&user_id, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
        Self {
            rest,
            user_id,
            fetching_next: false,
        }
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        spawn_staff_request(
            async move { rest.staff_actions(&user_id, Some(&before)).await },
            |section: &mut Self, result, cx| {
                section.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<ActionPages>(
                        &actions_key(&section.user_id),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserAuditSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = actions_key(&self.user_id);
        let pages = query_client::data::<ActionPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |action| &action.id));
        let actions: Vec<StaffAction> = pages.into_iter().flatten().collect();
        if !is_fetching && actions.is_empty() {
            return muted_text(t("staff:user.audit.empty"), cx).into_any_element();
        }
        let muted = cx.theme().typography.colors.muted;

        let cards: Vec<_> = actions
            .iter()
            .map(|entry| {
                let actor = entry.actor.display_name().to_owned();
                let actor_length = actor.len();
                let line = format!("{actor} {}", action_text(&entry.action));
                staff_card(IconName::ClockCounterClockwise, cx).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .min_w_0()
                        .child(div().typography(TypographyLevel::BodySm).child(
                            StyledText::new(line).with_highlights([(
                                0..actor_length,
                                HighlightStyle {
                                    font_weight: Some(FontWeight::BOLD),
                                    ..HighlightStyle::default()
                                },
                            )]),
                        ))
                        .when_some(entry.reason.clone(), |column, reason| {
                            column.child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(reason),
                            )
                        })
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(format_staff_date(&entry.created_at, DATE_TIME_FORMAT)),
                        ),
                )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .max_w(px(CONTENT_MAX_WIDTH))
            .children(cards)
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-user-audit-load-more",
                    self.fetching_next,
                    cx.listener(move |section, _event, _window, cx| {
                        section.fetch_next_page(before.clone(), cx)
                    }),
                ))
            })
            .into_any_element()
    }
}
