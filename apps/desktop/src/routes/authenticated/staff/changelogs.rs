use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ListAlignment, ListState, Render,
    SharedString, Subscription, Window, div, list, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::parse_markdown;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{ChangelogDraft, changelog_meta_line, next_changelog_page_before};
use mutualzz_client::{Changelog, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, Modal,
    PaperProps, PaperVariant, StyledTypography, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing,
};

use super::staff_page_paper;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::modals::whats_new_modal::whats_new_modal;
use crate::components::paper::{self, paper};
use crate::components::staff::spawn_staff_request;
use crate::components::staff::staff_panel_header::staff_gutter_y;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::toast;
use crate::stores::{account_settings_store, query_client};

const CONTENT_MAX_WIDTH: f32 = 720.0;
const CARD_RADIUS: f32 = 10.0;
const BODY_ROWS: usize = 6;
const LIST_OVERDRAW: f32 = 400.0;

type ChangelogPages = Vec<Vec<Changelog>>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum ChangelogItem {
    Intro,
    Form,
    Empty,
    Card(String),
    LoadMore(String),
}

fn changelogs_key() -> QueryKey {
    QueryKey::new(["staff-changelogs".to_owned()])
}

struct DraftInputs {
    title: Entity<InputState>,
    body: Entity<InputState>,
    image_url: Entity<InputState>,
    desktop_version: Entity<InputState>,
    desktop_rust_version: Entity<InputState>,
    mobile_version: Entity<InputState>,
}

impl DraftInputs {
    fn all(&self) -> [&Entity<InputState>; 6] {
        [
            &self.title,
            &self.body,
            &self.image_url,
            &self.desktop_version,
            &self.desktop_rust_version,
            &self.mobile_version,
        ]
    }
}

pub struct StaffChangelogs {
    rest: RestClient,
    inputs: DraftInputs,
    preview: Option<Changelog>,
    list_state: ListState,
    items: Vec<ChangelogItem>,
    changelogs: HashMap<String, Changelog>,
    fetching_next: bool,
    publishing: bool,
    deleting: bool,
    _subscriptions: Vec<Subscription>,
}

impl StaffChangelogs {
    pub fn new(rest: RestClient, cx: &mut Context<Self>) -> Self {
        let single = |placeholder_key: &str, cx: &mut Context<Self>| {
            let placeholder = t(placeholder_key);
            cx.new(|cx| InputState::new(cx).with_placeholder(placeholder))
        };
        let inputs = DraftInputs {
            title: single("staff:changelogs.titlePlaceholder", cx),
            body: cx.new(|cx| {
                InputState::new(cx)
                    .with_multiline(BODY_ROWS, None)
                    .with_placeholder(t("staff:changelogs.bodyPlaceholder"))
            }),
            image_url: single("staff:changelogs.imageUrlPlaceholder", cx),
            desktop_version: single("staff:changelogs.versionPlaceholder", cx),
            desktop_rust_version: single("staff:changelogs.versionPlaceholder", cx),
            mobile_version: single("staff:changelogs.versionPlaceholder", cx),
        };
        let subscriptions = inputs
            .all()
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_page, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        let fetch_rest = rest.clone();
        query_client::ensure_finished(
            &changelogs_key(),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                async move { rest.staff_changelogs(None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
        Self {
            rest,
            inputs,
            preview: None,
            list_state: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW)),
            items: Vec::new(),
            changelogs: HashMap::new(),
            fetching_next: false,
            publishing: false,
            deleting: false,
            _subscriptions: subscriptions,
        }
    }

    fn draft(&self, cx: &Context<Self>) -> ChangelogDraft {
        let text = |input: &Entity<InputState>| input.read(cx).text().to_owned();
        ChangelogDraft {
            title: text(&self.inputs.title),
            body: text(&self.inputs.body),
            image_url: text(&self.inputs.image_url),
            desktop_version: text(&self.inputs.desktop_version),
            desktop_rust_version: text(&self.inputs.desktop_rust_version),
            mobile_version: text(&self.inputs.mobile_version),
        }
    }

    fn open_preview(&mut self, changelog: Changelog, cx: &mut Context<Self>) {
        self.preview = Some(changelog);
        cx.notify();
    }

    fn close_preview(&mut self, cx: &mut Context<Self>) {
        self.preview = None;
        cx.notify();
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        if !draft.has_version() {
            toast::show_error(t("staff:changelogs.errors.versionRequired"), cx);
            return;
        }
        self.publishing = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_publish_changelog(&draft).await },
            |page: &mut Self, result, cx| {
                page.publishing = false;
                match result {
                    Ok(_changelog) => {
                        toast::show_success(t("staff:changelogs.published"), cx);
                        for input in page.inputs.all() {
                            input.update(cx, |input, cx| input.clear_content(cx));
                        }
                        query_client::invalidate(&["staff-changelogs"], cx);
                    }
                    Err(_error) => toast::show_error(t("staff:changelogs.errors.publish"), cx),
                }
            },
            cx,
        );
    }

    fn delete(&mut self, changelog_id: String, cx: &mut Context<Self>) {
        self.deleting = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_delete_changelog(&changelog_id).await },
            |page: &mut Self, result, cx| {
                page.deleting = false;
                match result {
                    Ok(()) => {
                        toast::show_success(t("staff:changelogs.deleted"), cx);
                        query_client::invalidate(&["staff-changelogs"], cx);
                    }
                    Err(_error) => toast::show_error(t("staff:changelogs.errors.delete"), cx),
                }
            },
            cx,
        );
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        spawn_staff_request(
            async move { rest.staff_changelogs(Some(&before)).await },
            |page: &mut Self, result, cx| {
                page.fetching_next = false;
                if let Ok(next) = result {
                    query_client::update_data::<ChangelogPages>(
                        &changelogs_key(),
                        |pages| pages.push(next),
                        cx,
                    );
                }
            },
            cx,
        );
    }

    fn version_field(
        &self,
        label_key: &str,
        id: &'static str,
        input: &Entity<InputState>,
        cx: &Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(theme_spacing(0.35))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t(label_key)),
            )
            .child(Input::new(
                id,
                input,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ))
            .into_any_element()
    }

    fn changelog_card(
        &self,
        changelog: &Changelog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let users = HashMap::new();
        let blocks = parse_markdown(&changelog.body);
        let body = markdown_renderer(
            &blocks,
            MarkdownContext {
                line_clamp: None,
                line_height: None,
                key: &format!("staff-changelog-{}", changelog.id),
                rest: &self.rest,
                users: &users,
                member_names: None,
                roles: &[],
                text_color: cx.theme().typography.colors.primary,
                level: None,
                emoji_only: false,
                font_scale: account_settings_store::messages(cx).chat_font_scale,
                on_open_profile: None,
                block_effect: None,
            },
            window,
            cx,
        );
        let preview_changelog = changelog.clone();
        let delete_id = changelog.id.clone();
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..paper::default_props()
            },
            cx,
        )
        .p(theme_spacing(1.5))
        .rounded(px(CARD_RADIUS))
        .flex_col()
        .gap(theme_spacing(0.75))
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
                        .gap(theme_spacing(0.25))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(changelog.title.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(cx.theme().typography.colors.muted)
                                .child(changelog_meta_line(changelog)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .gap(theme_spacing(0.75))
                        .child(
                            Button::new(
                                SharedString::from(format!(
                                    "staff-changelog-preview-{}",
                                    changelog.id
                                )),
                                t("staff:changelogs.preview"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    color: Color::Neutral.into(),
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                move |page, _event, _window, cx| {
                                    page.open_preview(preview_changelog.clone(), cx)
                                },
                            )),
                        )
                        .child(
                            Button::new(
                                SharedString::from(format!(
                                    "staff-changelog-delete-{}",
                                    changelog.id
                                )),
                                t("staff:changelogs.delete"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    color: Color::Danger.into(),
                                    disabled: self.deleting,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::Trash))
                            .on_click(cx.listener(
                                move |page, _event, _window, cx| page.delete(delete_id.clone(), cx),
                            )),
                        ),
                ),
        )
        .child(body)
        .into_any_element()
    }
}

impl StaffChangelogs {
    fn intro(&self, cx: &Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div()
                    .typography(TypographyLevel::H6)
                    .child(t("staff:changelogs.title")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t("staff:changelogs.description")),
            )
            .into_any_element()
    }

    fn form(&self, breakpoint: Breakpoint, cx: &Context<Self>) -> AnyElement {
        let can_publish = self.draft(cx).can_publish() && !self.publishing;
        let versions = div()
            .flex()
            .map(|row| {
                if breakpoint == Breakpoint::Xs {
                    row.flex_col()
                } else {
                    row.flex_row()
                }
            })
            .gap(theme_spacing(1.0))
            .child(self.version_field(
                "staff:changelogs.desktopVersion",
                "staff-changelog-desktop-version",
                &self.inputs.desktop_version,
                cx,
            ))
            .child(self.version_field(
                "staff:changelogs.desktopRustVersion",
                "staff-changelog-desktop-rust-version",
                &self.inputs.desktop_rust_version,
                cx,
            ))
            .child(self.version_field(
                "staff:changelogs.mobileVersion",
                "staff-changelog-mobile-version",
                &self.inputs.mobile_version,
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .w_full()
            .child(Input::new(
                "staff-changelog-title",
                &self.inputs.title,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ))
            .child(Textarea::new(
                "staff-changelog-body",
                &self.inputs.body,
                TextareaProps::default(),
            ))
            .child(Input::new(
                "staff-changelog-image-url",
                &self.inputs.image_url,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ))
            .child(versions)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .child(
                        Button::new(
                            "staff-changelog-preview-draft",
                            t("staff:changelogs.preview"),
                            ButtonProps {
                                variant: Variant::Soft,
                                color: Color::Neutral.into(),
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |page, _event, _window, cx| {
                                let preview =
                                    page.draft(cx).preview(chrono::Utc::now().to_rfc3339());
                                page.open_preview(preview, cx);
                            },
                        )),
                    )
                    .child(
                        Button::new(
                            "staff-changelog-publish",
                            if self.publishing {
                                t("staff:changelogs.publishing")
                            } else {
                                t("staff:changelogs.publish")
                            },
                            ButtonProps {
                                variant: Variant::Solid,
                                color: Color::Primary.into(),
                                disabled: !can_publish,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(|page, _event, _window, cx| page.publish(cx))),
                    ),
            )
            .into_any_element()
    }

    fn load_more(&self, before: String, cx: &Context<Self>) -> AnyElement {
        Button::new(
            "staff-changelogs-load-more",
            if self.fetching_next {
                t("staff:working")
            } else {
                t("staff:home.loadMore")
            },
            ButtonProps {
                variant: Variant::Soft,
                disabled: self.fetching_next,
                ..crate::components::button::default_props()
            },
        )
        .on_click(
            cx.listener(move |page, _event, _window, cx| page.fetch_next_page(before.clone(), cx)),
        )
        .into_any_element()
    }

    fn render_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.items.get(index).cloned() else {
            return div().into_any_element();
        };
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let gutter = staff_gutter_y(breakpoint, 3.0);
        let (content, gap_below) = match &item {
            ChangelogItem::Intro => (self.intro(cx), theme_spacing(2.0)),
            ChangelogItem::Form => (self.form(breakpoint, cx), theme_spacing(3.0)),
            ChangelogItem::Empty => (
                div()
                    .typography(TypographyLevel::BodyMd)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t("staff:changelogs.empty"))
                    .into_any_element(),
                theme_spacing(1.0),
            ),
            ChangelogItem::Card(changelog_id) => match self.changelogs.get(changelog_id).cloned() {
                Some(changelog) => (
                    self.changelog_card(&changelog, window, cx),
                    theme_spacing(1.0),
                ),
                None => return div().into_any_element(),
            },
            ChangelogItem::LoadMore(before) => (self.load_more(before.clone(), cx), px(0.0)),
        };
        let is_last = index + 1 == self.items.len();
        div()
            .flex()
            .flex_col()
            .w_full()
            .when(index == 0, |row| row.pt(gutter))
            .pb(if is_last { gutter } else { gap_below })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_w(px(CONTENT_MAX_WIDTH))
                    .child(content),
            )
            .into_any_element()
    }
}

impl Render for StaffChangelogs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = changelogs_key();
        let pages = query_client::data::<ChangelogPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_changelog_page_before(page));
        let changelogs: Vec<Changelog> = pages.into_iter().flatten().collect();
        let items: Vec<ChangelogItem> = [ChangelogItem::Intro, ChangelogItem::Form]
            .into_iter()
            .chain((changelogs.is_empty() && !is_fetching).then_some(ChangelogItem::Empty))
            .chain(
                changelogs
                    .iter()
                    .map(|changelog| ChangelogItem::Card(changelog.id.clone())),
            )
            .chain(next_before.map(ChangelogItem::LoadMore))
            .collect();
        self.changelogs = changelogs
            .into_iter()
            .map(|changelog| (changelog.id.clone(), changelog))
            .collect();
        crate::utils::list_splice::sync_list(&self.list_state, &mut self.items, items);

        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.changelogs").into(),
                icon: Some(staff_header_icon(IconName::Newspaper, Weight::Fill, cx)),
                title_decorator: None,
                back: None,
                trailing: None,
            },
            window,
            cx,
        );

        let preview_modal = self.preview.as_ref().map(|changelog| {
            let ack_page = cx.weak_entity();
            let close_page = cx.weak_entity();
            Modal::new(
                SharedString::from("staff-changelog-preview"),
                Rc::new(move |_window, cx| {
                    let _ = close_page.update(cx, |page, cx| page.close_preview(cx));
                }),
                whats_new_modal(
                    changelog,
                    &self.rest,
                    Rc::new(move |_window, cx| {
                        let _ = ack_page.update(cx, |page, cx| page.close_preview(cx));
                    }),
                    window,
                    cx,
                ),
            )
            .show_close_button(false)
        });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_page_paper(breakpoint, true, cx).child(
                    list(self.list_state.clone(), cx.processor(Self::render_item))
                        .size_full()
                        .min_h_0(),
                ),
            )
            .children(preview_modal)
    }
}
