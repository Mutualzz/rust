use std::sync::Arc;

use gpui::{
    AnyElement, Context, FontWeight, Hsla, ImageFormat, IntoElement, ObjectFit, Render,
    SharedString, WeakEntity, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, DEFAULT_SAFETY_REVIEW_QUEUE, SAFETY_REVIEW_QUEUES, SafetyReviewDecision,
    SafetyReviewItem, StaffPage, format_staff_date, next_safety_review_before,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, Select, SelectOption, SelectProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::message::nsfw_media_blur::{NsfwBlurProps, nsfw_media_blur};
use crate::components::paper;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::staff_requests::invalidate_queue_counts;
use crate::components::staff::{
    load_more_button, muted_text, shadowless_paper, spawn_staff_request,
};
use crate::components::toast;
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const QUERY_PREFIX: &str = "staff-safety-review";
const CONTENT_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 10.0;
const PREVIEW_SIZE: f32 = 160.0;
const PREVIEW_RADIUS: f32 = 8.0;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 3;

type ItemPages = Vec<Vec<SafetyReviewItem>>;

fn list_key(queue: &str) -> QueryKey {
    QueryKey::new([QUERY_PREFIX.to_owned(), queue.to_owned()])
}

fn media_key(scan_id: &str) -> QueryKey {
    QueryKey::new([
        QUERY_PREFIX.to_owned(),
        "media".to_owned(),
        scan_id.to_owned(),
    ])
}

fn translated_or(key: &str, fallback: &str) -> String {
    let translated = t(key);
    if translated == key {
        fallback.to_owned()
    } else {
        translated
    }
}

fn queue_options() -> Vec<SelectOption> {
    SAFETY_REVIEW_QUEUES
        .iter()
        .map(|queue| SelectOption {
            value: SharedString::new_static(queue),
            label: t(&format!("staff:safetyReview.status.{queue}")).into(),
            variant: None,
            content: None,
        })
        .collect()
}

fn status_color(status: &str, cx: &gpui::App) -> Hsla {
    let colors = cx.theme().colors;
    match status {
        "review" => colors.warning,
        "failed" | "removed" => colors.danger,
        "cleared" => colors.success,
        _ => colors.neutral,
    }
}

pub struct StaffSafetyReview {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    queue: SharedString,
    fetching_next: bool,
    pending_decision: Option<String>,
}

impl StaffSafetyReview {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let page = Self {
            chat,
            rest,
            queue: SharedString::new_static(DEFAULT_SAFETY_REVIEW_QUEUE),
            fetching_next: false,
            pending_decision: None,
        };
        page.ensure_items(cx);
        page
    }

    fn ensure_items(&self, cx: &mut Context<Self>) {
        let queue = self.queue.to_string();
        let rest = self.rest.clone();
        let fetch_queue = queue.clone();
        query_client::ensure_finished(
            &list_key(&queue),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let queue = fetch_queue.clone();
                async move { rest.staff_safety_review(&queue, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_queue(&mut self, queue: SharedString, cx: &mut Context<Self>) {
        self.queue = queue;
        self.ensure_items(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let queue = self.queue.to_string();
        let rest = self.rest.clone();
        let request_queue = queue.clone();
        spawn_staff_request(
            async move {
                rest.staff_safety_review(&request_queue, Some(&before))
                    .await
            },
            move |page: &mut Self, result, cx| {
                page.fetching_next = false;
                if let Ok(items) = result {
                    query_client::update_data::<ItemPages>(
                        &list_key(&queue),
                        |pages| pages.push(items),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn decide(&mut self, scan_id: String, decision: SafetyReviewDecision, cx: &mut Context<Self>) {
        if self.pending_decision.is_some() {
            return;
        }
        self.pending_decision = Some(scan_id.clone());
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_safety_review_decide(&scan_id, decision).await },
            move |page: &mut Self, result, cx| {
                page.pending_decision = None;
                match result {
                    Ok(_item) => {
                        toast::show_success(
                            t(match decision {
                                SafetyReviewDecision::Clear => "staff:safetyReview.clearedToast",
                                SafetyReviewDecision::Confirm => {
                                    "staff:safetyReview.confirmedToast"
                                }
                            }),
                            cx,
                        );
                        query_client::invalidate(&[QUERY_PREFIX], cx);
                        invalidate_queue_counts(cx);
                    }
                    Err(error) => toast::show_error(
                        mutualzz_client::format_rest_error(
                            &error,
                            &t("staff:safetyReview.errorAction"),
                        ),
                        cx,
                    ),
                }
            },
            cx,
        );
    }

    fn preview(
        &self,
        item: &SafetyReviewItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let frame = || {
            div()
                .flex_none()
                .size(px(PREVIEW_SIZE))
                .rounded(px(PREVIEW_RADIUS))
        };
        let fallback = |text: String, cx: &mut Context<Self>| {
            paper::paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    ..paper::default_props()
                },
                cx,
            )
            .flex_none()
            .size(px(PREVIEW_SIZE))
            .rounded(px(PREVIEW_RADIUS))
            .items_center()
            .justify_center()
            .p(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .text_center()
                    .child(text),
            )
            .into_any_element()
        };
        if !item.has_file {
            return fallback(t("staff:safetyReview.fileDeleted"), cx);
        }
        if !item.is_image() {
            return fallback(item.content_type.clone(), cx);
        }
        let key = media_key(&item.id);
        let rest = self.rest.clone();
        let scan_id = item.id.clone();
        let format = ImageFormat::from_mime_type(&item.content_type).unwrap_or(ImageFormat::Png);
        query_client::ensure_finished(
            &key,
            QueryOptions::once(),
            move || {
                let rest = rest.clone();
                let scan_id = scan_id.clone();
                async move { rest.staff_safety_review_media(&scan_id).await }
            },
            move |bytes, _cx| Arc::new(gpui::Image::from_bytes(format, bytes)),
            cx,
        );
        let state = query_client::state(&key, cx);
        if state.error.is_some() && !state.is_fetching {
            return fallback(t("staff:safetyReview.fileDeleted"), cx);
        }
        let Some(image) = query_client::data::<Arc<gpui::Image>>(&key, cx).cloned() else {
            return paper::paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    ..paper::default_props()
                },
                cx,
            )
            .flex_none()
            .size(px(PREVIEW_SIZE))
            .rounded(px(PREVIEW_RADIUS))
            .into_any_element();
        };
        nsfw_media_blur(
            NsfwBlurProps {
                border_radius: PREVIEW_RADIUS,
                ..NsfwBlurProps::new(format!("safety-review-{}", item.id))
            },
            frame()
                .child(
                    img(image)
                        .size(px(PREVIEW_SIZE))
                        .rounded(px(PREVIEW_RADIUS))
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
            window,
            cx,
        )
    }

    fn decision_button(
        &self,
        id: String,
        label: String,
        color: Color,
        item: &SafetyReviewItem,
        decision: SafetyReviewDecision,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scan_id = item.id.clone();
        Button::new(
            SharedString::from(id),
            label,
            ButtonProps {
                color: color.into(),
                variant: Variant::Soft,
                size: SizeValue::Size(Size::Sm),
                disabled: self.pending_decision.is_some(),
                ..crate::components::button::default_props()
            },
        )
        .on_click(
            cx.listener(move |page, _event, _window, cx| {
                page.decide(scan_id.clone(), decision, cx)
            }),
        )
        .into_any_element()
    }

    fn item_card(
        &self,
        item: &SafetyReviewItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let danger = cx.theme().colors.danger;
        let preview = self.preview(item, window, cx);
        let mut meta = format!(
            "{} · {}",
            format_staff_date(&item.created_at, DATE_TIME_FORMAT),
            t(&format!("staff:safetyReview.target.{}", item.target_type))
        );
        if let Some(action) = &item.action {
            meta.push_str(" · ");
            meta.push_str(&t(&format!("staff:safetyReview.action.{action}")));
        }
        let scores = item.high_score.zip(item.nsfw_score).map(|(high, nsfw)| {
            t_args(
                "staff:safetyReview.scores",
                &[
                    ("high", &format!("{high:.2}")),
                    ("nsfw", &format!("{nsfw:.2}")),
                ],
            )
        });
        let reviewed = item.reviewed_at.as_ref().map(|reviewed_at| {
            t_args(
                "staff:safetyReview.reviewedAt",
                &[("date", &format_staff_date(reviewed_at, DATE_TIME_FORMAT))],
            )
        });
        let last_error = item.last_error.clone().filter(|_| item.status == "failed");
        let mut buttons = Vec::new();
        if item.can_clear() {
            buttons.push(self.decision_button(
                format!("safety-review-clear-{}", item.id),
                t("staff:safetyReview.clear"),
                Color::Success,
                item,
                SafetyReviewDecision::Clear,
                cx,
            ));
        }
        if item.can_confirm() {
            buttons.push(self.decision_button(
                format!("safety-review-confirm-{}", item.id),
                t("staff:safetyReview.confirm"),
                Color::Danger,
                item,
                SafetyReviewDecision::Confirm,
                cx,
            ));
        }
        if item.can_keep_removed() {
            buttons.push(self.decision_button(
                format!("safety-review-keep-{}", item.id),
                t("staff:safetyReview.keepRemoved"),
                Color::Neutral,
                item,
                SafetyReviewDecision::Confirm,
                cx,
            ));
        }
        let chat = self.chat.clone();
        let uploader_id = item.uploader_id.clone();
        let status_label = translated_or(
            &format!("staff:safetyReview.status.{}", item.status),
            &item.status,
        )
        .to_uppercase();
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
        .gap(theme_spacing(1.5))
        .child(preview)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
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
                                .id(SharedString::from(format!(
                                    "safety-review-uploader-{}",
                                    item.id
                                )))
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::BOLD)
                                .cursor_pointer()
                                .child(item.uploader_name().to_owned())
                                .on_click(move |_event, window, cx| {
                                    navigate_staff(
                                        &chat,
                                        StaffPage::User(uploader_id.clone()),
                                        window,
                                        cx,
                                    );
                                }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .typography(TypographyLevel::BodyXs)
                                .font_weight(FontWeight::BOLD)
                                .text_color(status_color(&item.status, cx))
                                .child(status_label),
                        ),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(meta),
                )
                .when_some(item.filename.clone(), |column, filename| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(filename),
                    )
                })
                .when_some(scores, |column, scores| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(scores),
                    )
                })
                .when_some(last_error, |column, last_error| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(danger)
                            .child(last_error),
                    )
                })
                .when_some(reviewed, |column, reviewed| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(reviewed),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.0))
                        .mt_auto()
                        .pt(theme_spacing(0.5))
                        .children(buttons),
                ),
        )
        .into_any_element()
    }
}

impl Render for StaffSafetyReview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = list_key(&self.queue);
        let state = query_client::state(&key, cx);
        let pages = query_client::data::<ItemPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let next_before = pages
            .last()
            .and_then(|page| next_safety_review_before(page));
        let items: Vec<SafetyReviewItem> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = items
            .iter()
            .map(|item| self.item_card(item, window, cx))
            .collect();
        let danger = cx.theme().colors.danger;
        let error = state.error.clone().filter(|_| !state.is_fetching);

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.safetyReview").into(),
                icon: Some(staff_header_icon(IconName::ShieldCheck, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let queue_page = cx.weak_entity();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(muted_text(t("staff:safetyReview.notice"), cx))
            .child(
                Select::new(
                    "staff-safety-review-queue",
                    SelectProps::default(),
                    queue_options(),
                    Some(self.queue.clone()),
                )
                .on_change(move |queue, _window, cx| {
                    let _ = queue_page.update(cx, |page, cx| page.set_queue(queue, cx));
                }),
            )
            .when(state.is_fetching && items.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-safety-review-skeleton",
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
                !state.is_fetching && error.is_none() && items.is_empty(),
                |column| column.child(muted_text(t("staff:safetyReview.empty"), cx).text_center()),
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
                    "staff-safety-review-load-more",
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
                staff_scroll_paper("staff-safety-review-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
