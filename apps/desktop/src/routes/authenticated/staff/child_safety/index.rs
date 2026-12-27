use gpui::{
    AnyElement, Context, FontWeight, HighlightStyle, IntoElement, Render, SharedString, StyledText,
    WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_CHILD_SAFETY_STATUS, CHILD_SAFETY_STATUSES, ChildSafetyIncident, DATE_TIME_FORMAT,
    StaffPage, child_safety_status_filter, child_safety_status_key, format_staff_date,
    next_child_safety_before,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, PaperProps, PaperVariant, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::child_safety::child_safety_badges::child_safety_badges;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::{
    load_more_button, muted_text, shadowless_paper, spawn_staff_request,
};
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 10.0;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 2;

type IncidentPages = Vec<Vec<ChildSafetyIncident>>;

pub fn child_safety_list_key(status: Option<&str>) -> QueryKey {
    QueryKey::new([
        "staff-child-safety".to_owned(),
        status.unwrap_or_default().to_owned(),
    ])
}

fn status_options() -> Vec<SelectOption> {
    std::iter::once(SelectOption {
        value: SharedString::new_static(ANY_CHILD_SAFETY_STATUS),
        label: t("staff:childSafety.anyStatus").into(),
        variant: None,
        content: None,
    })
    .chain(CHILD_SAFETY_STATUSES.iter().map(|value| SelectOption {
        value: SharedString::new_static(value),
        label: t(&child_safety_status_key(value)).into(),
        variant: None,
        content: None,
    }))
    .collect()
}

pub fn bold_prefix(prefix: &str, rest: &str) -> StyledText {
    StyledText::new(format!("{prefix}{rest}")).with_highlights([(
        0..prefix.len(),
        HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        },
    )])
}

pub struct StaffChildSafety {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    status: SharedString,
    fetching_next: bool,
}

impl StaffChildSafety {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let page = Self {
            chat,
            rest,
            status: SharedString::new_static(ANY_CHILD_SAFETY_STATUS),
            fetching_next: false,
        };
        page.ensure_incidents(cx);
        page
    }

    fn status_filter(&self) -> Option<String> {
        child_safety_status_filter(&self.status)
    }

    fn ensure_incidents(&self, cx: &mut Context<Self>) {
        let status = self.status_filter();
        let rest = self.rest.clone();
        let fetch_status = status.clone();
        query_client::ensure_finished(
            &child_safety_list_key(status.as_deref()),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let status = fetch_status.clone();
                async move {
                    rest.staff_child_safety_incidents(status.as_deref(), None)
                        .await
                }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_status(&mut self, status: SharedString, cx: &mut Context<Self>) {
        self.status = status;
        self.ensure_incidents(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let status = self.status_filter();
        let rest = self.rest.clone();
        let request_status = status.clone();
        spawn_staff_request(
            async move {
                rest.staff_child_safety_incidents(request_status.as_deref(), Some(&before))
                    .await
            },
            move |page: &mut Self, result, cx| {
                page.fetching_next = false;
                if let Ok(incidents) = result {
                    query_client::update_data::<IncidentPages>(
                        &child_safety_list_key(status.as_deref()),
                        |pages| pages.push(incidents),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn incident_card(&self, incident: &ChildSafetyIncident, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let chat = self.chat.clone();
        let incident_id = incident.id.clone();
        let title = t_args("staff:childSafety.incidentTitle", &[("id", &incident.id)]);
        let summary = format!(
            "{} · {} · {}",
            format_staff_date(&incident.uploaded_at, DATE_TIME_FORMAT),
            incident.mime_type,
            incident.route
        );
        shadowless_paper(
            PaperProps {
                variant: PaperVariant::Soft,
                elevation: paper::embossed(1, 0),
                ..PaperProps::default()
            },
            cx,
        )
        .id(SharedString::from(format!(
            "staff-child-safety-{}",
            incident.id
        )))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .cursor_pointer()
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(1.5))
        .flex_col()
        .gap(theme_spacing(0.5))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_start()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .min_w_0()
                        .child(div().typography(TypographyLevel::BodySm).child(bold_prefix(
                            incident.uploader_name(),
                            &format!(" · {title}"),
                        )))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(summary),
                        ),
                )
                .child(child_safety_badges(incident, cx)),
        )
        .on_click(move |_event, window, cx| {
            navigate_staff(
                &chat,
                StaffPage::ChildSafetyIncident(incident_id.clone()),
                window,
                cx,
            );
        })
        .into_any_element()
    }
}

impl Render for StaffChildSafety {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = child_safety_list_key(self.status_filter().as_deref());
        let state = query_client::state(&key, cx);
        let pages = query_client::data::<IncidentPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let next_before = pages.last().and_then(|page| next_child_safety_before(page));
        let incidents: Vec<ChildSafetyIncident> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = incidents
            .iter()
            .map(|incident| self.incident_card(incident, cx))
            .collect();
        let danger = cx.theme().colors.danger;
        let error = state.error.clone().filter(|_| !state.is_fetching);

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

        let status_page = cx.weak_entity();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(muted_text(t("staff:childSafety.metadataNotice"), cx))
            .child(
                Select::new(
                    "staff-child-safety-status",
                    SelectProps::default(),
                    status_options(),
                    Some(self.status.clone()),
                )
                .on_change(move |status, _window, cx| {
                    let _ = status_page.update(cx, |page, cx| page.set_status(status, cx));
                }),
            )
            .when(state.is_fetching && incidents.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-child-safety-skeleton",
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
                !state.is_fetching && error.is_none() && incidents.is_empty(),
                |column| column.child(muted_text(t("staff:childSafety.empty"), cx).text_center()),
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
                    "staff-child-safety-load-more",
                    self.fetching_next,
                    cx.listener(move |page, _event, _window, cx| {
                        page.fetch_next_page(before.clone(), cx)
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
                staff_scroll_paper("staff-child-safety-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
