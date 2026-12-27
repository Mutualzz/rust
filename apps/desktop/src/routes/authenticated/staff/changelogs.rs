use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, Empty, Entity, IntoElement, PathPromptOptions, Render, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::changelogs::ALL_CHANGELOG_PLATFORMS;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{ChangelogDraft, next_changelog_page_before};
use mutualzz_client::{Changelog, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    StyledTypography, Surface, Textarea, TextareaProps,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing,
};

use crate::components::changelog::changelog_copy_link_button::changelog_copy_link_button;
use crate::components::changelog::changelog_detail::{ChangelogDetailProps, changelog_detail};
use crate::components::changelog::changelog_row::{ChangelogRowProps, changelog_row};
use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::paper::{self, paper};
use crate::components::staff::spawn_staff_request;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::components::support::SupportAction;
use crate::components::support::ticket_list::{TicketListProps, ticket_list};
use crate::components::support::ticket_pane_header::{TicketPaneHeaderProps, ticket_pane_header};
use crate::components::support::ticket_split_view::{is_ticket_view_narrow, ticket_split_view};
use crate::components::toast;
use crate::stores::query_client;

const COMPOSE: &str = "new";
const BODY_ROWS: usize = 10;
const PANE_PADDING: f32 = 5.0;
const GRID_GAP: f32 = 6.0;
const NEW_BUTTON_MARGIN: f32 = 2.0;
const CARD_MAX_WIDTH: f32 = 600.0;
const CARD_RADIUS: f32 = 20.0;
const CARD_ELEVATION: i8 = 3;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const PREVIEW_BODY_MAX_HEIGHT: f32 = 360.0;
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "jxl"];

type ChangelogPages = Vec<Vec<Changelog>>;

fn changelogs_key() -> QueryKey {
    QueryKey::new(["staff-changelogs".to_owned()])
}

fn is_image_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| IMAGE_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

fn format_published(changelog: &Changelog) -> String {
    chrono::DateTime::parse_from_rfc3339(&changelog.published_at)
        .map(|time| {
            mutualzz_client::date_format::format_date(
                "MMM D, YYYY h:mm A",
                &time.with_timezone(&chrono::Local),
            )
        })
        .unwrap_or_default()
}

struct DraftInputs {
    title: Entity<InputState>,
    body: Entity<InputState>,
    desktop_version: Entity<InputState>,
    desktop_rust_version: Entity<InputState>,
    mobile_version: Entity<InputState>,
}

impl DraftInputs {
    fn all(&self) -> [&Entity<InputState>; 5] {
        [
            &self.title,
            &self.body,
            &self.desktop_version,
            &self.desktop_rust_version,
            &self.mobile_version,
        ]
    }
}

pub struct StaffChangelogs {
    rest: RestClient,
    inputs: DraftInputs,
    image_path: Option<PathBuf>,
    selected_id: Option<String>,
    confirm_delete: Option<Changelog>,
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
            image_path: None,
            selected_id: Some(COMPOSE.to_owned()),
            confirm_delete: None,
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
            image_path: self.image_path.clone(),
            desktop_version: text(&self.inputs.desktop_version),
            desktop_rust_version: text(&self.inputs.desktop_rust_version),
            mobile_version: text(&self.inputs.mobile_version),
        }
    }

    fn select(&mut self, changelog_id: Option<String>, cx: &mut Context<Self>) {
        self.selected_id = changelog_id;
        cx.notify();
    }

    fn select_action(&self, changelog_id: Option<String>, cx: &Context<Self>) -> SupportAction {
        let page = cx.weak_entity();
        Rc::new(move |_window, cx| {
            let changelog_id = changelog_id.clone();
            let _ = page.update(cx, |page, cx| page.select(changelog_id, cx));
        })
    }

    fn reset_draft(&mut self, cx: &mut Context<Self>) {
        for input in self.inputs.all() {
            input.update(cx, |input, cx| input.clear_content(cx));
        }
        self.image_path = None;
    }

    fn pick_image(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |page, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next().filter(|path| is_image_path(path)) else {
                return;
            };
            let _ = page.update(cx, |page, cx| {
                page.image_path = Some(path);
                cx.notify();
            });
        })
        .detach();
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        if !draft.can_publish() || self.publishing {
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
                    Ok(changelog) => {
                        toast::show_success(t("staff:changelogs.published"), cx);
                        page.reset_draft(cx);
                        page.selected_id = Some(changelog.id);
                        query_client::invalidate(&["staff-changelogs"], cx);
                    }
                    Err(_error) => toast::show_error(t("staff:changelogs.errors.publish"), cx),
                }
            },
            cx,
        );
    }

    fn delete(&mut self, changelog_id: String, cx: &mut Context<Self>) {
        if self.deleting {
            return;
        }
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
                        page.confirm_delete = None;
                        page.selected_id = Some(COMPOSE.to_owned());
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

    fn list(
        &self,
        changelogs: &[Changelog],
        next_before: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let composing = self.selected_id.as_deref() == Some(COMPOSE);
        let new_button = div()
            .flex()
            .flex_col()
            .flex_none()
            .mb(theme_spacing(NEW_BUTTON_MARGIN))
            .child(
                Button::new(
                    "staff-changelog-new",
                    t("staff:changelogs.new"),
                    ButtonProps {
                        variant: if composing {
                            Variant::Solid
                        } else {
                            Variant::Soft
                        },
                        color: Color::Primary.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
                .on_click(cx.listener(|page, _event, _window, cx| {
                    page.select(Some(COMPOSE.to_owned()), cx)
                })),
            )
            .into_any_element();
        let rows = changelogs
            .iter()
            .map(|changelog| {
                changelog_row(
                    ChangelogRowProps {
                        changelog,
                        active: self.selected_id.as_ref() == Some(&changelog.id),
                        new_label: None,
                        platforms: &ALL_CHANGELOG_PLATFORMS,
                        on_click: self.select_action(Some(changelog.id.clone()), cx),
                    },
                    cx,
                )
            })
            .collect();
        let page = cx.weak_entity();
        let load_more = next_before.map(|before| -> SupportAction {
            Rc::new(move |_window, cx| {
                let before = before.clone();
                let _ = page.update(cx, |page, cx| page.fetch_next_page(before, cx));
            })
        });
        ticket_list(
            TicketListProps {
                id: "staff-changelog-list",
                leading: Some(new_button),
                rows,
                loading: query_client::state(&changelogs_key(), cx).is_loading(),
                loading_more: self.fetching_next,
                loading_label: t("staff:working"),
                empty_label: t("staff:changelogs.empty"),
                load_more_label: t("staff:home.loadMore"),
                on_load_more: load_more,
            },
            cx,
        )
    }

    fn field(&self, label: String, control: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(0.35))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(label),
            )
            .child(control)
            .into_any_element()
    }

    fn input_field(
        &self,
        label_key: &str,
        id: &'static str,
        input: &Entity<InputState>,
        cx: &Context<Self>,
    ) -> AnyElement {
        self.field(
            t(label_key),
            Input::new(
                id,
                input,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ),
            cx,
        )
    }

    fn image_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let file_name = self.image_path.as_ref().map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let chosen = file_name.map(|file_name| {
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().typography.colors.muted)
                    .min_w_0()
                    .truncate()
                    .child(file_name)
                    .into_any_element(),
                Button::new(
                    "staff-changelog-remove-image",
                    t("staff:changelogs.removeImage"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        color: Color::Neutral.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .start_decorator(Icon::new(IconName::X))
                .on_click(cx.listener(|page, _event, _window, cx| {
                    page.image_path = None;
                    cx.notify();
                }))
                .into_any_element(),
            ]
        });
        self.field(
            t("staff:changelogs.imageLabel"),
            div()
                .flex()
                .flex_row()
                .items_center()
                .min_w_0()
                .gap(theme_spacing(1.0))
                .child(
                    Button::new(
                        "staff-changelog-choose-image",
                        t("staff:changelogs.chooseImage"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Soft,
                            color: Color::Neutral.into(),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::Image))
                    .on_click(cx.listener(|page, _event, _window, cx| page.pick_image(cx))),
                )
                .children(chosen.into_iter().flatten()),
            cx,
        )
    }

    fn card(&self, cx: &Context<Self>) -> Surface {
        paper(
            PaperProps {
                color: ColorValue::Theme(Color::Neutral),
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .flex_none()
        .w_full()
        .max_w(px(CARD_MAX_WIDTH))
        .rounded(px(CARD_RADIUS))
        .overflow_hidden()
    }

    fn composer(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let narrow = is_ticket_view_narrow(window);
        let draft = self.draft(cx);
        let can_publish = draft.can_publish() && !self.publishing;
        let back = narrow.then(|| {
            crate::components::support::ticket_pane_header::support_icon_button(
                "staff-changelog-composer-back",
                IconName::ArrowLeft,
                t("common:back"),
                self.select_action(None, cx),
                cx,
            )
        });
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
            .child(self.input_field(
                "staff:changelogs.desktopVersion",
                "staff-changelog-desktop-version",
                &self.inputs.desktop_version,
                cx,
            ))
            .child(self.input_field(
                "staff:changelogs.desktopRustVersion",
                "staff-changelog-desktop-rust-version",
                &self.inputs.desktop_rust_version,
                cx,
            ))
            .child(self.input_field(
                "staff:changelogs.mobileVersion",
                "staff-changelog-mobile-version",
                &self.inputs.mobile_version,
                cx,
            ));
        let form = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .children(back)
                            .child(
                                div()
                                    .typography(TypographyLevel::H6)
                                    .child(t("staff:changelogs.new")),
                            ),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(cx.theme().typography.colors.muted)
                            .child(t("staff:changelogs.description")),
                    ),
            )
            .child(self.input_field(
                "staff:changelogs.titleLabel",
                "staff-changelog-title",
                &self.inputs.title,
                cx,
            ))
            .child(self.field(
                t("staff:changelogs.bodyLabel"),
                Textarea::new(
                    "staff-changelog-body",
                    &self.inputs.body,
                    TextareaProps::default(),
                ),
                cx,
            ))
            .child(self.image_field(cx))
            .child(versions)
            .child(
                div().flex().flex_row().child(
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
            );
        let preview_changelog = draft.preview(chrono::Utc::now().to_rfc3339());
        let preview_detail = changelog_detail(
            ChangelogDetailProps {
                changelog: &preview_changelog,
                rest: &self.rest,
                badge_label: Some(t("common:whatsNew.title")),
                platforms: &ALL_CHANGELOG_PLATFORMS,
                body_max_height: Some(PREVIEW_BODY_MAX_HEIGHT),
                footer: None,
            },
            window,
            cx,
        );
        let preview = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(cx.theme().typography.colors.muted)
                    .child(t("staff:changelogs.preview")),
            )
            .child(self.card(cx).child(preview_detail));
        div()
            .id("staff-changelog-composer")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(theme_spacing(PANE_PADDING))
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_start()
                    .gap(theme_spacing(GRID_GAP))
                    .map(|grid| {
                        if breakpoint >= Breakpoint::Lg {
                            grid.flex_row()
                        } else {
                            grid.flex_col()
                        }
                    })
                    .child(form)
                    .child(preview),
            )
            .into_any_element()
    }

    fn view(
        &self,
        changelog: &Changelog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let confirm_target = changelog.clone();
        let trailing = div()
            .flex()
            .flex_row()
            .flex_none()
            .gap(theme_spacing(0.75))
            .child(changelog_copy_link_button(&changelog.id))
            .child(
                Button::new(
                    SharedString::from(format!("staff-changelog-delete-{}", changelog.id)),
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
                .on_click(cx.listener(move |page, _event, _window, cx| {
                    page.confirm_delete = Some(confirm_target.clone());
                    cx.notify();
                })),
            )
            .into_any_element();
        let header = ticket_pane_header(
            TicketPaneHeaderProps {
                title: changelog.title.clone().into(),
                subtitle: Some(format_published(changelog).into()),
                trailing: Some(trailing),
                on_back: self.select_action(None, cx),
            },
            window,
            cx,
        );
        let detail = changelog_detail(
            ChangelogDetailProps {
                changelog,
                rest: &self.rest,
                badge_label: Some(t("common:whatsNew.title")),
                platforms: &ALL_CHANGELOG_PLATFORMS,
                body_max_height: None,
                footer: None,
            },
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header)
            .child(
                div()
                    .id("staff-changelog-view")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .items_center()
                    .p(theme_spacing(PANE_PADDING))
                    .child(self.card(cx).child(detail)),
            )
            .into_any_element()
    }

    fn delete_confirm(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let changelog = self.confirm_delete.as_ref()?;
        let close_page = cx.weak_entity();
        let confirm_page = cx.weak_entity();
        let changelog_id = changelog.id.clone();
        Some(
            confirm_dialog(
                ConfirmDialogProps {
                    id: "staff-changelog-delete-confirm",
                    title: t("staff:changelogs.deleteTitle").into(),
                    body: t_args(
                        "staff:changelogs.deleteConfirm",
                        &[("title", &changelog.title)],
                    )
                    .into(),
                    confirm_label: t("staff:changelogs.deleteTitle").into(),
                    cancel_label: t("common:cancel").into(),
                    pending: self.deleting,
                    body_opacity: 1.0,
                    confirm_color: mutualzz_ui_core::Color::Danger,
                    confirm_loading: false,
                    on_close: Rc::new(move |_window, cx| {
                        let _ = close_page.update(cx, |page, cx| {
                            if !page.deleting {
                                page.confirm_delete = None;
                                cx.notify();
                            }
                        });
                    }),
                    on_confirm: Rc::new(move |_window, cx| {
                        let changelog_id = changelog_id.clone();
                        let _ = confirm_page.update(cx, |page, cx| page.delete(changelog_id, cx));
                    }),
                },
                window,
                cx,
            )
            .into_any_element(),
        )
    }
}

impl Render for StaffChangelogs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = changelogs_key();
        let pages = query_client::data::<ChangelogPages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let next_before = pages
            .last()
            .and_then(|page| next_changelog_page_before(page));
        let changelogs: Vec<Changelog> = pages.into_iter().flatten().collect();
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
        let list = self.list(&changelogs, next_before, cx);
        let selected = self
            .selected_id
            .as_ref()
            .and_then(|selected_id| changelogs.iter().find(|entry| &entry.id == selected_id));
        let detail = if self.selected_id.as_deref() == Some(COMPOSE) {
            Some(self.composer(window, cx))
        } else {
            selected.map(|changelog| self.view(changelog, window, cx))
        };
        let show_detail = detail.is_some();
        let split = ticket_split_view(
            list,
            detail.unwrap_or_else(|| Empty.into_any_element()),
            show_detail,
            window,
            cx,
        );
        let confirm = self.delete_confirm(window, cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .child(header)
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(2, 0),
                        ..paper::default_props()
                    },
                    cx,
                )
                .border_t_0()
                .border_l_0()
                .border_b_0()
                .flex_col()
                .flex_1()
                .w_full()
                .min_h_0()
                .overflow_hidden()
                .child(split),
            )
            .children(confirm)
    }
}
