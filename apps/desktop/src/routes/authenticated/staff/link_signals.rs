use std::collections::HashSet;

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Render, SharedString, WeakEntity, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::query::QueryOptions;
use mutualzz_client::staff::{
    LINK_SIGNAL_SUBJECT_TYPES, LinkSignal, StaffPage, link_signal_subject_label_key,
    next_link_signal_offset,
};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Select, SelectOption, SelectProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::space::space_icon::small_space_icon;
use crate::components::staff::link_signals::{
    link_signal_card, link_signal_list_key, review_link_signal,
};
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::staff::{load_more_button, muted_text, spawn_staff_request};
use crate::routes::authenticated::ChatView;
use crate::routes::authenticated::staff::{navigate_staff, staff_scroll_paper};
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 720.0;
const SKELETON_COUNT: usize = 4;
const SKELETON_LINES: usize = 2;
const SPACE_ICON_SIZE: f32 = 24.0;
const SPACE_ICON_RADIUS: f32 = 8.0;

type SignalPages = Vec<Vec<LinkSignal>>;

fn subject_options() -> Vec<SelectOption> {
    LINK_SIGNAL_SUBJECT_TYPES
        .iter()
        .map(|value| SelectOption {
            value: SharedString::new_static(value),
            label: t(link_signal_subject_label_key(value)).into(),
            variant: None,
            content: None,
        })
        .collect()
}

pub struct StaffLinkSignals {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    subject_type: SharedString,
    fetching_next: bool,
    reviewing: HashSet<String>,
}

impl StaffLinkSignals {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let page = Self {
            chat,
            rest,
            subject_type: SharedString::new_static(LINK_SIGNAL_SUBJECT_TYPES[0]),
            fetching_next: false,
            reviewing: HashSet::new(),
        };
        page.ensure_signals(cx);
        page
    }

    fn ensure_signals(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let subject_type = self.subject_type.to_string();
        let fetch_type = subject_type.clone();
        query_client::ensure_finished(
            &link_signal_list_key(&subject_type),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let subject_type = fetch_type.clone();
                async move { rest.staff_link_signals(&subject_type, 0).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn set_subject_type(&mut self, subject_type: SharedString, cx: &mut Context<Self>) {
        self.subject_type = subject_type;
        self.ensure_signals(cx);
        cx.notify();
    }

    fn fetch_next_page(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        let subject_type = self.subject_type.to_string();
        let request_type = subject_type.clone();
        spawn_staff_request(
            async move { rest.staff_link_signals(&request_type, offset).await },
            move |page: &mut Self, result, cx| {
                page.fetching_next = false;
                if let Ok(signals) = result {
                    query_client::update_data::<SignalPages>(
                        &link_signal_list_key(&subject_type),
                        |pages| pages.push(signals),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn review(&mut self, signal: LinkSignal, cx: &mut Context<Self>) {
        let review_id = format!("{}-{}", signal.subject_type, signal.subject_id);
        if !self.reviewing.insert(review_id.clone()) {
            return;
        }
        review_link_signal(
            &self.rest,
            &signal,
            move |page: &mut Self, _cx| {
                page.reviewing.remove(&review_id);
            },
            cx,
        );
        cx.notify();
    }

    fn subject_header(&self, signal: &LinkSignal, cx: &mut Context<Self>) -> AnyElement {
        let name_text = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::BOLD)
                .min_w_0()
                .truncate()
                .child(text)
        };

        if !signal.is_space() {
            return name_text(
                signal
                    .subject_name()
                    .map(str::to_owned)
                    .unwrap_or_else(|| t("staff:linkSignals.deletedUser")),
            )
            .into_any_element();
        }

        let warning = cx.theme().colors.warning;
        let icon = signal.space.as_ref().map(|space| {
            small_space_icon(
                &space.name,
                self.rest
                    .space_icon_url_for(&space.id, space.icon.as_deref()),
                SPACE_ICON_SIZE,
                SPACE_ICON_RADIUS,
                cx,
            )
        });
        let locked_down = signal.space.as_ref().is_some_and(|space| space.locked_down);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .min_w_0()
            .children(icon)
            .child(name_text(
                signal
                    .subject_name()
                    .map(str::to_owned)
                    .unwrap_or_else(|| t("staff:linkSignals.deletedSpace")),
            ))
            .when(locked_down, |row| {
                row.child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .font_weight(FontWeight::BOLD)
                        .text_color(warning)
                        .child(t("staff:childSafety.lockedDown")),
                )
            })
            .into_any_element()
    }

    fn signal_card(&self, signal: &LinkSignal, cx: &mut Context<Self>) -> AnyElement {
        let header = self.subject_header(signal, cx);
        let reviewing = self
            .reviewing
            .contains(&format!("{}-{}", signal.subject_type, signal.subject_id));
        let page = cx.weak_entity();
        let review_signal = signal.clone();
        let chat = self.chat.clone();
        let target = if signal.is_space() {
            StaffPage::Space(signal.subject_id.clone())
        } else {
            StaffPage::User(signal.subject_id.clone())
        };
        link_signal_card(
            signal,
            Some(header),
            reviewing,
            move |_event, _window, cx| {
                let review_signal = review_signal.clone();
                let _ = page.update(cx, |page, cx| page.review(review_signal, cx));
            },
            cx,
        )
        .cursor_pointer()
        .on_click(move |_event, window, cx| {
            navigate_staff(&chat, target.clone(), window, cx);
        })
        .into_any_element()
    }
}

impl Render for StaffLinkSignals {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = link_signal_list_key(&self.subject_type);
        let state = query_client::state(&key, cx);
        let pages = query_client::data::<SignalPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let next_offset = next_link_signal_offset(&pages);
        let signals: Vec<LinkSignal> = pages.into_iter().flatten().collect();
        let cards: Vec<AnyElement> = signals
            .iter()
            .map(|signal| self.signal_card(signal, cx))
            .collect();
        let danger = cx.theme().colors.danger;
        let error = state.error.clone().filter(|_| !state.is_fetching);

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.linkSignals").into(),
                icon: Some(staff_header_icon(IconName::LinkBreak, Weight::Bold, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let subject_page = cx.weak_entity();
        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(muted_text(t("staff:linkSignals.notice"), cx))
            .child(
                Select::new(
                    "staff-link-signals-subject",
                    SelectProps::default(),
                    subject_options(),
                    Some(self.subject_type.clone()),
                )
                .on_change(move |subject_type, _window, cx| {
                    let _ =
                        subject_page.update(cx, |page, cx| page.set_subject_type(subject_type, cx));
                }),
            )
            .when(state.is_fetching && signals.is_empty(), |column| {
                column.child(list_skeleton(
                    "staff-link-signals-skeleton",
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
                !state.is_fetching && error.is_none() && signals.is_empty(),
                |column| column.child(muted_text(t("staff:linkSignals.empty"), cx).text_center()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(cards),
            )
            .when_some(next_offset, |column, offset| {
                column.child(load_more_button(
                    "staff-link-signals-load-more",
                    self.fetching_next,
                    cx.listener(move |page, _event, _window, cx| page.fetch_next_page(offset, cx)),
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
                staff_scroll_paper("staff-link-signals-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
