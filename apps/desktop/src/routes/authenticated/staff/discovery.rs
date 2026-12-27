use std::collections::HashMap;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, DEFAULT_DISCOVERY_STATUS, DISCOVERY_REASON_MAX_LENGTH, DISCOVERY_STATUSES,
    DiscoveryDecision, StaffDiscoveryApplication, StaffDiscoveryPage, StaffPage,
    discovery_status_key, format_staff_date, next_discovery_before,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::explore::discovery_requirement_list::discovery_requirement_list;
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::space::space_badge::{SPACE_BADGE_SIZE, space_badge};
use crate::components::space::space_icon::space_icon;
use crate::components::space::space_trait_pill::space_trait_pill;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_report_labels::staff_status_badge;
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{
    load_more_button, muted_text, shadowless_paper, spawn_staff_request,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 10.0;
const SPACE_ICON_SIZE: f32 = 36.0;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;
const REASON_ROWS: usize = 2;
const QUERY_KEY: &str = "staff-discovery";

type DiscoveryPages = Vec<StaffDiscoveryPage>;

fn discovery_key(status: &str) -> QueryKey {
    QueryKey::new([QUERY_KEY.to_owned(), status.to_owned()])
}

fn discovery_status_color(status: &str) -> Color {
    match status {
        "pending" => Color::Warning,
        "approved" => Color::Success,
        "rejected" | "delisted" => Color::Danger,
        _ => Color::Neutral,
    }
}

struct ReasonDraft {
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub struct StaffDiscovery {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    drafts: HashMap<String, ReasonDraft>,
    fetching_next: bool,
    deciding: bool,
}

impl StaffDiscovery {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let discovery = Self {
            chat,
            rest,
            status: SharedString::new_static(DEFAULT_DISCOVERY_STATUS),
            drafts: HashMap::new(),
            fetching_next: false,
            deciding: false,
        };
        discovery.ensure_applications(cx);
        discovery
    }

    fn ensure_applications(&self, cx: &mut Context<Self>) {
        let status = self.status.to_string();
        let rest = self.rest.clone();
        let fetch_status = status.clone();
        query_client::ensure_finished(
            &discovery_key(&status),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let status = fetch_status.clone();
                async move { rest.staff_discovery(&status, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_status(&mut self, status: SharedString, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_applications(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let status = self.status.to_string();
        let rest = self.rest.clone();
        let request_status = status.clone();
        spawn_staff_request(
            async move { rest.staff_discovery(&request_status, Some(&before)).await },
            move |discovery: &mut Self, result, cx| {
                discovery.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<DiscoveryPages>(
                        &discovery_key(&status),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn draft_key(application: &StaffDiscoveryApplication) -> String {
        format!("{}-{}", application.id, application.status)
    }

    fn draft_input(
        &mut self,
        application: &StaffDiscoveryApplication,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let key = Self::draft_key(application);
        if let Some(draft) = self.drafts.get(&key) {
            return draft.input.clone();
        }
        let placeholder = if application.is_approved() {
            t("staff:discovery.delistPlaceholder")
        } else {
            t("staff:appeals.responsePlaceholder")
        };
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(REASON_ROWS, None)
                .with_max_length(DISCOVERY_REASON_MAX_LENGTH)
                .with_placeholder(placeholder)
        });
        let subscription = cx.subscribe(
            &input,
            |_discovery, _input, _event: &InputStateEvent, cx| cx.notify(),
        );
        self.drafts.insert(
            key,
            ReasonDraft {
                input: input.clone(),
                _subscription: subscription,
            },
        );
        input
    }

    fn draft_reason(&self, key: &str, cx: &Context<Self>) -> String {
        self.drafts
            .get(key)
            .map(|draft| draft.input.read(cx).text().trim().to_owned())
            .unwrap_or_default()
    }

    fn decide(
        &mut self,
        application_id: String,
        draft_key: String,
        decision: DiscoveryDecision,
        cx: &mut Context<Self>,
    ) {
        let reason = Some(self.draft_reason(&draft_key, cx)).filter(|reason| !reason.is_empty());
        self.deciding = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move {
                rest.staff_discovery_decide(&application_id, decision, reason.as_deref())
                    .await
            },
            move |discovery: &mut Self, result, cx| {
                discovery.deciding = false;
                match result {
                    Ok(_application) => {
                        discovery.drafts.remove(&draft_key);
                        query_client::invalidate(&[QUERY_KEY], cx);
                        invalidate_queue_counts(cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn decision_button(
        &self,
        application: &StaffDiscoveryApplication,
        label_key: &str,
        color: Color,
        decision: DiscoveryDecision,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let application_id = application.id.clone();
        let draft_key = Self::draft_key(application);
        Button::new(
            SharedString::from(format!(
                "staff-discovery-{}-{}",
                decision.path(),
                application.id
            )),
            t(label_key),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                color: color.into(),
                variant: Variant::Soft,
                disabled,
                ..crate::components::button::default_props()
            },
        )
        .on_click(cx.listener(move |discovery, _event, _window, cx| {
            discovery.decide(application_id.clone(), draft_key.clone(), decision, cx)
        }))
    }

    fn application_card(
        &mut self,
        application: &StaffDiscoveryApplication,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let danger = theme.colors.danger;
        let space = &application.space.space;
        let subtitle = [
            application.user.display_name().to_owned(),
            t_count(
                "space:roles.memberCount",
                application.space.member_count as i64,
                &[],
            ),
            format_staff_date(&application.created_at, DATE_TIME_FORMAT),
        ]
        .join(" • ");
        let decidable = application.is_pending() || application.is_approved();
        let decision = decidable.then(|| {
            let input = self.draft_input(application, cx);
            let draft_key = Self::draft_key(application);
            let reason_empty = self.draft_reason(&draft_key, cx).is_empty();
            let buttons = if application.is_pending() {
                vec![
                    self.decision_button(
                        application,
                        "staff:discovery.approve",
                        Color::Success,
                        DiscoveryDecision::Approve,
                        self.deciding,
                        cx,
                    ),
                    self.decision_button(
                        application,
                        "staff:appeals.reject",
                        Color::Danger,
                        DiscoveryDecision::Reject,
                        self.deciding,
                        cx,
                    ),
                ]
            } else {
                vec![self.decision_button(
                    application,
                    "staff:discovery.delist",
                    Color::Danger,
                    DiscoveryDecision::Delist,
                    self.deciding || reason_empty,
                    cx,
                )]
            };
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(Textarea::new(
                    SharedString::from(format!("staff-discovery-reason-{}", application.id)),
                    &input,
                    TextareaProps::default(),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.0))
                        .children(buttons),
                )
        });
        let panel_chat = self.chat.clone();
        let panel_space_id = application.space_id.clone();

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
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_start()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .min_w_0()
                        .child(space_icon(
                            SharedString::from(format!("staff-discovery-icon-{}", application.id)),
                            &space.name,
                            self.rest.space_icon_url(space),
                            false,
                            SPACE_ICON_SIZE,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.1))
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(theme_spacing(0.75))
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyMd)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(space.name.clone()),
                                        )
                                        .children(space_badge(
                                            SharedString::from(format!(
                                                "staff-discovery-badge-{}",
                                                application.id
                                            )),
                                            space.flag_bits(),
                                            SPACE_BADGE_SIZE,
                                            cx,
                                        ))
                                        .when(space.is_nsfw(), |row| {
                                            row.child(
                                                div()
                                                    .typography(TypographyLevel::BodyXs)
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(danger)
                                                    .child(t("space:explore.nsfw")),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(subtitle),
                                ),
                        ),
                )
                .child(staff_status_badge(
                    t(&discovery_status_key(&application.status)),
                    discovery_status_color(&application.status),
                    cx,
                )),
        )
        .when_some(
            space
                .description
                .clone()
                .filter(|description| !description.is_empty()),
            |card, description| card.child(muted_text(description, cx)),
        )
        .when(!space.traits.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(0.75))
                    .children(
                        space
                            .traits
                            .iter()
                            .map(|space_trait| space_trait_pill(space_trait, &self.rest, cx)),
                    ),
            )
        })
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .child(application.pitch.clone()),
        )
        .child(discovery_requirement_list(&application.requirements, cx))
        .child(
            div().flex().child(
                Button::new(
                    SharedString::from(format!("staff-discovery-space-{}", application.id)),
                    t("staff:report.openSpacePanel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    navigate_staff(
                        &panel_chat,
                        StaffPage::Space(panel_space_id.clone()),
                        window,
                        cx,
                    );
                }),
            ),
        )
        .children(decision)
        .when_some(application.staff_response.clone(), |card, response| {
            card.child(div().typography(TypographyLevel::BodySm).child(t_args(
                "staff:appeals.staffResponse",
                &[("text", &response)],
            )))
        })
        .when_some(application.reviewed_by.as_ref(), |card, reviewer| {
            card.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t_args(
                        "staff:appeals.decidedBy",
                        &[
                            ("status", &t(&discovery_status_key(&application.status))),
                            ("name", &reviewer.display_name()),
                        ],
                    )),
            )
        })
        .into_any_element()
    }
}

impl Render for StaffDiscovery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let danger = cx.theme().colors.danger;
        let key = discovery_key(&self.status);
        let pages = query_client::data::<DiscoveryPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let query_state = query_client::state(&key, cx);
        let is_fetching = query_state.is_fetching;
        let error = query_state.error.clone();
        let next_before = pages.last().and_then(next_discovery_before);
        let applications: Vec<StaffDiscoveryApplication> = pages
            .into_iter()
            .flat_map(|page| page.applications)
            .collect();
        let cards: Vec<AnyElement> = applications
            .iter()
            .map(|application| self.application_card(application, cx))
            .collect();

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.discovery").into(),
                icon: Some(staff_header_icon(IconName::Compass, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let status_page = cx.weak_entity();
        let status_options: Vec<SelectOption> = DISCOVERY_STATUSES
            .iter()
            .map(|status| SelectOption {
                value: SharedString::new_static(status),
                label: t(&discovery_status_key(status)).into(),
                variant: None,
                content: None,
            })
            .collect();

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(muted_text(t("staff:discovery.notice"), cx))
            .child(
                Select::new(
                    "staff-discovery-status",
                    SelectProps::default(),
                    status_options,
                    Some(self.status.clone()),
                )
                .on_change(move |status, _window, cx| {
                    let _ =
                        status_page.update(cx, |discovery, cx| discovery.set_status(status, cx));
                }),
            )
            .when(is_fetching && applications.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-discovery-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        lines: SKELETON_LINES,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .when_some(error.clone(), |column, error| {
                column.child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(danger)
                        .child(error),
                )
            })
            .when(
                !is_fetching && error.is_none() && applications.is_empty(),
                |column| column.child(muted_text(t("staff:discovery.empty"), cx).text_center()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(cards),
            )
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-discovery-load-more",
                    self.fetching_next,
                    cx.listener(move |discovery, _event, _window, cx| {
                        discovery.fetch_next_page(before.clone(), cx)
                    }),
                ))
            });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-discovery-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
