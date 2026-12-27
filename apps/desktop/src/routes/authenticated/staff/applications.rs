use std::collections::HashMap;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, SharedString, Subscription,
    WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryKey;
use mutualzz_client::staff::{
    ANY_APPEAL_STATUS, APPEAL_STATUSES, APPLICATION_RESPONSE_MAX_LENGTH, DATE_TIME_FORMAT,
    DEFAULT_APPEAL_STATUS, StaffApplication, StaffApplicationsPage, StaffPage,
    appeal_status_filter, appeal_status_key, format_staff_date, has_user_flag,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::Opcode;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    Select, SelectOption, SelectProps, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::appeals::appeal_status_color;
use super::{navigate_staff, staff_scroll_paper};
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::space::space_badge::{SPACE_BADGE_SIZE, space_badge};
use crate::components::space::space_icon::space_icon;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_report_labels::staff_status_badge;
use crate::components::staff::staff_requests::{
    ensure_staff_query, invalidate_queue_counts, load_staff_page, spawn_staff_gateway,
    staff_before_fields,
};
use crate::components::staff::{load_more_button, muted_text, shadowless_paper};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 640.0;
const CARD_RADIUS: f32 = 10.0;
const SPACE_ICON_SIZE: f32 = 36.0;
const PITCH_OPACITY: f32 = 0.85;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;
const RESPONSE_ROWS: usize = 2;
const QUERY_KEY: &str = "staff-applications";
const ERROR_KEY: &str = "staff:applications.empty";

struct ResponseDraft {
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub struct StaffApplications {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    drafts: HashMap<String, ResponseDraft>,
    fetching_next: bool,
    reviewing: bool,
}

impl StaffApplications {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let applications = Self {
            chat,
            rest,
            status: SharedString::new_static(DEFAULT_APPEAL_STATUS),
            drafts: HashMap::new(),
            fetching_next: false,
            reviewing: false,
        };
        applications.ensure_applications(cx);
        applications
    }

    fn key(&self) -> QueryKey {
        QueryKey::new([
            QUERY_KEY.to_owned(),
            appeal_status_filter(&self.status).unwrap_or_default(),
        ])
    }

    fn fields(&self) -> serde_json::Value {
        match appeal_status_filter(&self.status) {
            Some(status) => serde_json::json!({ "status": status }),
            None => serde_json::json!({}),
        }
    }

    fn ensure_applications(&self, cx: &mut Context<Self>) {
        ensure_staff_query::<StaffApplicationsPage, _>(
            &self.key(),
            Opcode::StaffApplicationList,
            self.fields(),
            ERROR_KEY,
            |page| vec![page],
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
        load_staff_page::<Self, StaffApplicationsPage>(
            self.key(),
            Opcode::StaffApplicationList,
            staff_before_fields(self.fields(), Some(&before)),
            ERROR_KEY,
            |applications| applications.fetching_next = false,
            cx,
        );
    }

    fn draft_input(&mut self, application_id: &str, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(draft) = self.drafts.get(application_id) {
            return draft.input.clone();
        }
        let input = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(RESPONSE_ROWS, None)
                .with_max_length(APPLICATION_RESPONSE_MAX_LENGTH)
                .with_placeholder(t("staff:appeals.responsePlaceholder"))
        });
        let subscription = cx.subscribe(
            &input,
            |_applications, _input, _event: &InputStateEvent, cx| cx.notify(),
        );
        self.drafts.insert(
            application_id.to_owned(),
            ResponseDraft {
                input: input.clone(),
                _subscription: subscription,
            },
        );
        input
    }

    fn review(&mut self, application_id: String, accepted: bool, cx: &mut Context<Self>) {
        let mut fields = serde_json::json!({
            "applicationId": application_id,
            "accepted": accepted,
        });
        let response = self
            .drafts
            .get(&application_id)
            .map(|draft| draft.input.read(cx).text().trim().to_owned())
            .filter(|response| !response.is_empty());
        if let Some(response) = response {
            fields["response"] = response.into();
        }
        self.reviewing = true;
        cx.notify();
        spawn_staff_gateway::<Self, serde_json::Value, _>(
            Opcode::StaffApplicationReview,
            fields,
            "staff:appeals.errorUpdate",
            |applications, result, cx| {
                applications.reviewing = false;
                match result {
                    Ok(_response) => {
                        query_client::invalidate(&[QUERY_KEY], cx);
                        query_client::invalidate(&["staff-space"], cx);
                        query_client::invalidate(&["staff-spaces"], cx);
                        invalidate_queue_counts(cx);
                    }
                    Err(message) => toast::show_error(message, cx),
                }
            },
            cx,
        );
    }

    fn review_button(
        &self,
        application_id: &str,
        accepted: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let (name, label_key, color) = if accepted {
            ("accept", "staff:appeals.accept", Color::Success)
        } else {
            ("reject", "staff:appeals.reject", Color::Danger)
        };
        let id = application_id.to_owned();
        Button::new(
            SharedString::from(format!("staff-application-{name}-{application_id}")),
            t(label_key),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                color: color.into(),
                variant: Variant::Soft,
                disabled: self.reviewing,
                ..crate::components::button::default_props()
            },
        )
        .on_click(cx.listener(move |applications, _event, _window, cx| {
            applications.review(id.clone(), accepted, cx)
        }))
    }

    fn review_form(
        &mut self,
        application_id: &str,
        viewer_is_founder: bool,
        cx: &mut Context<Self>,
    ) -> [AnyElement; 2] {
        let input = self.draft_input(application_id, cx);
        let accept = viewer_is_founder.then(|| self.review_button(application_id, true, cx));
        let reject = self.review_button(application_id, false, cx);
        [
            Textarea::new(
                SharedString::from(format!("staff-application-response-{application_id}")),
                &input,
                TextareaProps::default(),
            )
            .into_any_element(),
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .children(accept)
                .child(reject)
                .into_any_element(),
        ]
    }

    fn application_card(
        &mut self,
        entry: &StaffApplication,
        viewer_is_founder: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let application = &entry.application;
        let muted = cx.theme().typography.colors.muted;
        let form = application
            .is_pending()
            .then(|| self.review_form(&application.id, viewer_is_founder, cx));
        let space_chat = self.chat.clone();
        let space_id = application.space_id.clone();
        let details = [
            entry.user.display_name().to_owned(),
            t_count("space:roles.memberCount", entry.space.member_count, &[]),
            format_staff_date(&application.created_at, DATE_TIME_FORMAT),
        ]
        .join(" • ");
        let reviewed_by = entry.reviewed_by.as_ref().map(|reviewer| {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(t_args(
                    "staff:appeals.decidedBy",
                    &[
                        ("status", &t(&appeal_status_key(&application.status))),
                        ("name", &reviewer.display_name()),
                    ],
                ))
        });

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
        .gap(theme_spacing(1.0))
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
                        .min_w_0()
                        .gap(theme_spacing(1.5))
                        .child(space_icon(
                            SharedString::from(format!(
                                "staff-application-icon-{}",
                                application.id
                            )),
                            &entry.space.name,
                            self.rest.space_icon_url(&entry.space.as_space()),
                            false,
                            SPACE_ICON_SIZE,
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .gap(theme_spacing(0.1))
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
                                                .child(entry.space.name.clone()),
                                        )
                                        .children(space_badge(
                                            format!("staff-application-badge-{}", application.id),
                                            entry.space.flag_bits(),
                                            SPACE_BADGE_SIZE,
                                            cx,
                                        )),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(details),
                                ),
                        ),
                )
                .child(staff_status_badge(
                    t(&appeal_status_key(&application.status)),
                    appeal_status_color(&application.status),
                    cx,
                )),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .opacity(PITCH_OPACITY)
                .child(application.pitch.clone()),
        )
        .child(
            div().flex().child(
                Button::new(
                    SharedString::from(format!("staff-application-space-{}", application.id)),
                    t("staff:report.openSpacePanel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| {
                    navigate_staff(&space_chat, StaffPage::Space(space_id.clone()), window, cx);
                }),
            ),
        )
        .children(form.into_iter().flatten())
        .when_some(application.staff_response.clone(), |card, response| {
            card.child(div().typography(TypographyLevel::BodySm).child(t_args(
                "staff:appeals.staffResponse",
                &[("text", &response)],
            )))
        })
        .children(reviewed_by)
        .into_any_element()
    }
}

impl Render for StaffApplications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let viewer_is_founder = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .is_some_and(|user| has_user_flag(&user, "Founder"));
        let key = self.key();
        let pages = query_client::data::<Vec<StaffApplicationsPage>>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&key, cx);
        let next_before = pages.last().and_then(StaffApplicationsPage::next_before);
        let applications: Vec<StaffApplication> = pages
            .into_iter()
            .flat_map(|page| page.applications)
            .collect();
        let cards: Vec<AnyElement> = applications
            .iter()
            .map(|entry| self.application_card(entry, viewer_is_founder, cx))
            .collect();

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.applications").into(),
                icon: Some(staff_header_icon(IconName::Handshake, Weight::Fill, cx)),
                ..StaffPanelHeaderProps::default()
            },
            window,
            cx,
        );

        let status_page = cx.weak_entity();
        let status_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: SharedString::new_static(ANY_APPEAL_STATUS),
            label: t("staff:appeals.anyStatus").into(),
            variant: None,
            content: None,
        })
        .chain(APPEAL_STATUSES.iter().map(|status| SelectOption {
            value: SharedString::new_static(status),
            label: t(&appeal_status_key(status)).into(),
            variant: None,
            content: None,
        }))
        .collect();

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                Select::new(
                    "staff-applications-status",
                    SelectProps::default(),
                    status_options,
                    Some(self.status.clone()),
                )
                .on_change(move |status, _window, cx| {
                    let _ = status_page
                        .update(cx, |applications, cx| applications.set_status(status, cx));
                }),
            )
            .when(state.is_fetching && applications.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-applications-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        lines: SKELETON_LINES,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .when(!state.is_fetching && applications.is_empty(), |column| {
                column.child(
                    muted_text(
                        state
                            .error
                            .clone()
                            .unwrap_or_else(|| t("staff:applications.empty")),
                        cx,
                    )
                    .text_center(),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(cards),
            )
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-applications-load-more",
                    self.fetching_next,
                    cx.listener(move |applications, _event, _window, cx| {
                        applications.fetch_next_page(before.clone(), cx)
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
                staff_scroll_paper("staff-applications-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
