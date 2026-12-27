use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ChildSafetyIncident, ChildSafetyIncidentDetail, ChildSafetySpaceReview, ChildSafetyUser,
    DATE_FORMAT, DATE_TIME_FORMAT, StaffPage, format_staff_date,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, PaperProps, PaperVariant,
    StyledTypography, Surface, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    resolve_color, theme_spacing,
};

use super::index::bold_prefix;
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::child_safety::child_safety_badges::child_safety_badges;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{muted_text, shadowless_paper, spawn_staff_request};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const SECTION_RADIUS: f32 = 10.0;
const DETAIL_LABEL_WIDTH: f32 = 140.0;
const BACK_ICON_SIZE: f32 = 16.0;
const HOLD_REASON_ROWS: usize = 2;
const SKELETON_COUNT: usize = 3;
const SKELETON_LINES: usize = 3;

fn incident_key(incident_id: &str) -> QueryKey {
    QueryKey::new([
        "staff-child-safety-incident".to_owned(),
        incident_id.to_owned(),
    ])
}

fn format_optional_date(value: Option<&str>) -> String {
    value.map_or_else(
        || "-".to_owned(),
        |value| format_staff_date(value, DATE_TIME_FORMAT),
    )
}

fn small_button(id: SharedString, label: String, color: Color, disabled: bool) -> Button {
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: color.into(),
            variant: Variant::Soft,
            disabled,
            ..crate::components::button::default_props()
        },
    )
}

fn section(title: String, cx: &App) -> Surface {
    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Soft,
            elevation: paper::embossed(1, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .rounded(px(SECTION_RADIUS))
    .p(theme_spacing(1.5))
    .flex_col()
    .gap(theme_spacing(1.0))
    .child(div().typography(TypographyLevel::TitleSm).child(title))
}

fn detail_row(label: String, value: String, cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .items_baseline()
        .gap(theme_spacing(1.5))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(cx.theme().typography.colors.muted)
                .w(px(DETAIL_LABEL_WIDTH))
                .flex_none()
                .child(label),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .min_w_0()
                .child(value),
        )
}

fn none_text(cx: &App) -> Div {
    muted_text(t("staff:childSafety.none"), cx)
}

pub struct StaffChildSafetyIncident {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    incident_id: String,
    hold_reason: Entity<InputState>,
    saving_hold: bool,
    retrying: bool,
    _hold_reason_subscription: Subscription,
}

impl StaffChildSafetyIncident {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        incident_id: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_incident_id = incident_id.clone();
        query_client::ensure(
            &incident_key(&incident_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let incident_id = fetch_incident_id.clone();
                async move { rest.staff_child_safety_incident(&incident_id).await }
            },
            cx,
        );
        let hold_reason = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(HOLD_REASON_ROWS, None)
                .with_placeholder(t("staff:childSafety.holdReasonPlaceholder"))
        });
        let hold_reason_subscription = cx.subscribe(
            &hold_reason,
            |_page, _input, _event: &InputStateEvent, cx| cx.notify(),
        );
        Self {
            chat,
            rest,
            incident_id,
            hold_reason,
            saving_hold: false,
            retrying: false,
            _hold_reason_subscription: hold_reason_subscription,
        }
    }

    pub fn incident_id(&self) -> &str {
        &self.incident_id
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        query_client::invalidate(&["staff-child-safety-incident", &self.incident_id], cx);
        query_client::invalidate(&["staff-child-safety"], cx);
        invalidate_queue_counts(cx);
    }

    fn set_legal_hold(&mut self, legal_hold: bool, cx: &mut Context<Self>) {
        if self.saving_hold {
            return;
        }
        self.saving_hold = true;
        let rest = self.rest.clone();
        let incident_id = self.incident_id.clone();
        let reason = self.hold_reason.read(cx).text().to_owned();
        spawn_staff_request(
            async move {
                rest.staff_child_safety_legal_hold(&incident_id, legal_hold, &reason)
                    .await
            },
            |page: &mut Self, result, cx| {
                page.saving_hold = false;
                match result {
                    Ok(()) => {
                        page.hold_reason
                            .update(cx, |input, cx| input.clear_content(cx));
                        page.refresh(cx);
                        toast::show_success(t("staff:childSafety.holdUpdated"), cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
        cx.notify();
    }

    fn retry_report(&mut self, cx: &mut Context<Self>) {
        if self.retrying {
            return;
        }
        self.retrying = true;
        let rest = self.rest.clone();
        let incident_id = self.incident_id.clone();
        spawn_staff_request(
            async move { rest.staff_child_safety_retry(&incident_id).await },
            |page: &mut Self, result, cx| {
                page.retrying = false;
                match result {
                    Ok(()) => {
                        page.refresh(cx);
                        toast::show_success(t("staff:childSafety.retried"), cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
        cx.notify();
    }

    fn user_row(
        &self,
        id_prefix: &str,
        user: &ChildSafetyUser,
        extra: Option<String>,
        cx: &App,
    ) -> Div {
        let chat = self.chat.clone();
        let user_id = user.id.clone();
        let mut joined = t_args(
            "staff:childSafety.joined",
            &[("date", &format_staff_date(&user.created_at, DATE_FORMAT))],
        );
        if let Some(extra) = extra {
            joined.push_str(" · ");
            joined.push_str(&extra);
        }
        div()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.1))
                    .min_w_0()
                    .child(div().typography(TypographyLevel::BodySm).child(bold_prefix(
                        user.display_name(),
                        &format!(" @{}", user.username),
                    )))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(cx.theme().typography.colors.muted)
                            .child(joined),
                    ),
            )
            .child(
                small_button(
                    SharedString::from(format!("{id_prefix}-view-{}", user.id)),
                    t("staff:childSafety.viewAccount"),
                    Color::Neutral,
                    false,
                )
                .on_click(move |_event, window, cx| {
                    navigate_staff(&chat, StaffPage::User(user_id.clone()), window, cx);
                }),
            )
    }

    fn user_list(
        &self,
        id_prefix: &str,
        title: String,
        rows: Vec<(&ChildSafetyUser, Option<String>)>,
        cx: &App,
    ) -> Div {
        let is_empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.75))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(title),
            )
            .when(is_empty, |list| list.child(none_text(cx)))
            .children(
                rows.into_iter()
                    .map(|(user, extra)| self.user_row(id_prefix, user, extra, cx)),
            )
    }

    fn incident_list(
        &self,
        id_prefix: &str,
        title: String,
        incidents: &[ChildSafetyIncident],
        cx: &App,
    ) -> Surface {
        let rows: Vec<AnyElement> = incidents
            .iter()
            .map(|incident| {
                let chat = self.chat.clone();
                let incident_id = incident.id.clone();
                let uploader = incident
                    .user
                    .as_ref()
                    .map_or(incident.user_id.as_str(), |user| user.username.as_str());
                div()
                    .id(SharedString::from(format!("{id_prefix}-{}", incident.id)))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .cursor_pointer()
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .min_w_0()
                            .child(format!(
                                "{} · {uploader} · {}",
                                t_args("staff:childSafety.incidentTitle", &[("id", &incident.id)]),
                                format_staff_date(&incident.uploaded_at, DATE_TIME_FORMAT)
                            )),
                    )
                    .child(child_safety_badges(incident, cx))
                    .on_click(move |_event, window, cx| {
                        navigate_staff(
                            &chat,
                            StaffPage::ChildSafetyIncident(incident_id.clone()),
                            window,
                            cx,
                        );
                    })
                    .into_any_element()
            })
            .collect();
        section(title, cx)
            .when(rows.is_empty(), |section| section.child(none_text(cx)))
            .children(rows)
    }

    fn space_review_section(&self, review: Option<&ChildSafetySpaceReview>, cx: &App) -> Surface {
        let space_row = review
            .and_then(|review| review.space.as_ref())
            .map(|space| {
                let chat = self.chat.clone();
                let space_id = space.id.clone();
                let lockdown_color = if space.locked_down {
                    cx.theme().colors.danger
                } else {
                    resolve_color(ColorValue::Theme(Color::Neutral), cx.theme())
                };
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.1))
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .font_weight(FontWeight::BOLD)
                                    .child(space.name.clone()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(lockdown_color)
                                    .child(if space.locked_down {
                                        t("staff:childSafety.lockedDown")
                                    } else {
                                        t("staff:childSafety.notLockedDown")
                                    }),
                            ),
                    )
                    .child(
                        small_button(
                            "staff-child-safety-view-space".into(),
                            t("staff:childSafety.viewSpace"),
                            Color::Neutral,
                            false,
                        )
                        .on_click(move |_event, window, cx| {
                            navigate_staff(&chat, StaffPage::Space(space_id.clone()), window, cx);
                        }),
                    )
            });
        let lists = review.map(|review| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .child(self.user_list(
                    "staff-child-safety-owner",
                    t("staff:childSafety.owner"),
                    review.owner.iter().map(|user| (user, None)).collect(),
                    cx,
                ))
                .child(self.user_list(
                    "staff-child-safety-moderator",
                    t("staff:childSafety.moderators"),
                    review.moderators.iter().map(|user| (user, None)).collect(),
                    cx,
                ))
                .child(
                    self.user_list(
                        "staff-child-safety-inviter",
                        t("staff:childSafety.inviteCreators"),
                        review
                            .invite_creators
                            .iter()
                            .map(|row| {
                                (
                                    &row.user,
                                    Some(t_args(
                                        "staff:childSafety.inviteStats",
                                        &[
                                            ("invites", &row.invites.to_string()),
                                            ("uses", &row.uses.to_string()),
                                        ],
                                    )),
                                )
                            })
                            .collect(),
                        cx,
                    ),
                )
                .child(
                    self.user_list(
                        "staff-child-safety-uploader",
                        t("staff:childSafety.recentUploaders"),
                        review
                            .recent_uploaders
                            .iter()
                            .map(|row| {
                                (
                                    &row.user,
                                    Some(t_count(
                                        "staff:childSafety.messageStats",
                                        row.messages as i64,
                                        &[],
                                    )),
                                )
                            })
                            .collect(),
                        cx,
                    ),
                )
                .child(
                    self.user_list(
                        "staff-child-safety-member",
                        t("staff:childSafety.membersWithIncidents"),
                        review
                            .members_with_incidents
                            .iter()
                            .map(|row| {
                                (
                                    &row.user,
                                    Some(t_count(
                                        "staff:childSafety.incidentStats",
                                        row.incidents as i64,
                                        &[],
                                    )),
                                )
                            })
                            .collect(),
                        cx,
                    ),
                )
        });
        section(t("staff:childSafety.spaceReview"), cx)
            .when_some(space_row, |section, row| section.child(row))
            .when(space_row_missing(review), |section| {
                section.child(muted_text(t("staff:childSafety.spaceMissing"), cx))
            })
            .children(lists)
    }

    fn incident_body(
        &self,
        detail: &ChildSafetyIncidentDetail,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let incident = &detail.incident;
        let uploader = section(t("staff:childSafety.uploader"), cx).child(match &incident.user {
            Some(user) => self.user_row("staff-child-safety-uploader-self", user, None, cx),
            None => div()
                .typography(TypographyLevel::BodySm)
                .child(incident.user_id.clone()),
        });

        let optional_ids = [
            ("staff:childSafety.space", &incident.space_id),
            ("staff:childSafety.channel", &incident.channel_id),
            ("staff:childSafety.post", &incident.post_id),
        ];
        let details = section(t("staff:childSafety.details"), cx)
            .child(detail_row(
                t("staff:childSafety.uploadedAt"),
                format_staff_date(&incident.uploaded_at, DATE_TIME_FORMAT),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.filename"),
                incident.filename.clone(),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.fileType"),
                incident.mime_type.clone(),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.sha256"),
                incident.sha256.clone(),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.ipAddress"),
                incident.ip_address.clone(),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.uploadPath"),
                incident.route.clone(),
                cx,
            ))
            .children(optional_ids.into_iter().filter_map(|(label, value)| {
                value
                    .as_ref()
                    .map(|value| detail_row(t(label), value.clone(), cx))
            }));

        let page = cx.weak_entity();
        let cyber_tipline = section(t("staff:childSafety.cyberTipline"), cx)
            .child(detail_row(
                t("staff:childSafety.reportId"),
                incident
                    .ncmec_report_id
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.attempts"),
                incident.ncmec_attempts.to_string(),
                cx,
            ))
            .child(detail_row(
                t("staff:childSafety.submittedAt"),
                format_optional_date(incident.ncmec_submitted_at.as_deref()),
                cx,
            ))
            .when_some(incident.last_error.clone(), |section, last_error| {
                section.child(detail_row(t("staff:childSafety.lastError"), last_error, cx))
            })
            .when(incident.can_retry(), |section| {
                section.child(
                    div().flex().child(
                        small_button(
                            "staff-child-safety-retry".into(),
                            t("staff:childSafety.retry"),
                            Color::Warning,
                            self.retrying,
                        )
                        .on_click(move |_event, _window, cx| {
                            let _ = page.update(cx, |page, cx| page.retry_report(cx));
                        }),
                    ),
                )
            });

        let hold_page = cx.weak_entity();
        let legal_hold = incident.legal_hold;
        let reason_empty = self.hold_reason.read(cx).text().trim().is_empty();
        let hold = section(t("staff:childSafety.legalHold"), cx)
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(if legal_hold {
                        t_args(
                            "staff:childSafety.legalHoldActive",
                            &[(
                                "reason",
                                &incident.legal_hold_reason.as_deref().unwrap_or_default(),
                            )],
                        )
                    } else {
                        t("staff:childSafety.legalHoldInactive")
                    }),
            )
            .child(Textarea::new(
                "staff-child-safety-hold-reason",
                &self.hold_reason,
                TextareaProps::default(),
            ))
            .child(
                div().flex().child(
                    small_button(
                        "staff-child-safety-hold".into(),
                        if legal_hold {
                            t("staff:childSafety.clearHold")
                        } else {
                            t("staff:childSafety.placeHold")
                        },
                        if legal_hold {
                            Color::Danger
                        } else {
                            Color::Primary
                        },
                        self.saving_hold || reason_empty,
                    )
                    .on_click(move |_event, _window, cx| {
                        let _ =
                            hold_page.update(cx, |page, cx| page.set_legal_hold(!legal_hold, cx));
                    }),
                ),
            );

        let mut body = vec![
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .typography(TypographyLevel::TitleMd)
                        .min_w_0()
                        .child(t_args(
                            "staff:childSafety.incidentTitle",
                            &[("id", &incident.id)],
                        )),
                )
                .child(child_safety_badges(incident, cx))
                .into_any_element(),
            muted_text(t("staff:childSafety.metadataNotice"), cx).into_any_element(),
            uploader.into_any_element(),
            details.into_any_element(),
            cyber_tipline.into_any_element(),
            hold.into_any_element(),
        ];
        if incident.space_id.is_some() {
            body.push(
                self.space_review_section(detail.space_review.as_ref(), cx)
                    .into_any_element(),
            );
        }
        body.push(
            self.incident_list(
                "staff-child-safety-other",
                t("staff:childSafety.otherIncidents"),
                &detail.other_incidents_from_user,
                cx,
            )
            .into_any_element(),
        );
        body.push(
            self.incident_list(
                "staff-child-safety-same-ip",
                t("staff:childSafety.sameIp"),
                &detail.same_ip_incidents,
                cx,
            )
            .into_any_element(),
        );
        body
    }
}

fn space_row_missing(review: Option<&ChildSafetySpaceReview>) -> bool {
    review.and_then(|review| review.space.as_ref()).is_none()
}

impl Render for StaffChildSafetyIncident {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = incident_key(&self.incident_id);
        let state = query_client::state(&key, cx);
        let detail = query_client::data::<ChildSafetyIncidentDetail>(&key, cx).cloned();
        let danger = cx.theme().colors.danger;

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.childSafety").into(),
                icon: Some(staff_header_icon(IconName::ShieldWarning, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let body = detail
            .as_ref()
            .map(|detail| self.incident_body(detail, cx))
            .unwrap_or_default();
        let back_chat = self.chat.clone();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div().flex().child(
                    small_button(
                        "staff-child-safety-back".into(),
                        t("staff:childSafety.back"),
                        Color::Neutral,
                        false,
                    )
                    .start_decorator(Icon::new(IconName::ArrowLeft).size(px(BACK_ICON_SIZE)))
                    .on_click(move |_event, window, cx| {
                        navigate_staff(&back_chat, StaffPage::ChildSafety, window, cx);
                    }),
                ),
            )
            .when(state.is_loading(), |column| {
                column.child(list_skeleton(
                    "staff-child-safety-incident-skeleton",
                    mutualzz_i18n::t("staff:home.loading"),
                    SKELETON_COUNT,
                    ListRowSkeletonProps {
                        lines: SKELETON_LINES,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
            })
            .when_some(
                state.error.clone().filter(|_| !state.is_fetching),
                |column, error| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(error),
                    )
                },
            )
            .children(body);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-child-safety-incident-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
