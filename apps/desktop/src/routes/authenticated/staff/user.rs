use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, Context, Entity, IntoElement, Render, WeakEntity, Window,
    div, img, prelude::*, px,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    StaffPage, StaffSection, StaffUser, has_user_flag, user_display_name,
};
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_detail_paper};
use crate::components::modals::staff_user_delete_confirm::{
    StaffUserDeleteConfirm, StaffUserDeleteConfirmProps,
};
use crate::components::modals::staff_user_disable_confirm::StaffUserDisableConfirm;
use crate::components::modals::staff_user_force_logout_confirm::StaffUserForceLogoutConfirm;
use crate::components::modals::staff_user_restrict_confirm::StaffUserRestrictConfirm;
use crate::components::modals::staff_user_set_password_confirm::StaffUserSetPasswordConfirm;
use crate::components::modals::staff_user_warn_confirm::StaffUserWarnConfirm;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::staff::link_signals::{StaffLinkSignalSection, link_signal_shown};
use crate::components::staff::sections::actions::StaffUserActionsSection;
use crate::components::staff::sections::audit::StaffAuditSection;
use crate::components::staff::sections::flags::StaffUserFlagsSection;
use crate::components::staff::sections::info::StaffUserInfoSection;
use crate::components::staff::sections::notes::StaffNotes;
use crate::components::staff::sections::reports::{StaffReportTarget, StaffReportsSection};
use crate::components::staff::sections::sessions::StaffUserSessionsSection;
use crate::components::staff::sections::{StaffModalOpener, StaffUserModalRequest};
use crate::components::staff::staff_panel_header::{
    StaffBack, StaffPanelHeaderProps, staff_panel_header,
};
use crate::components::staff::staff_section_tabs::staff_section_tabs;
use crate::components::staff::{StaffDone, StaffUserUpdated, muted_text};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const HEADER_AVATAR_SIZE: f32 = 32.0;
const SKELETON_COUNT: usize = 4;

fn user_key(user_id: &str) -> QueryKey {
    QueryKey::new(["staff-user".to_owned(), user_id.to_owned()])
}

enum SectionView {
    Info(Entity<StaffUserInfoSection>),
    Flags(Entity<StaffUserFlagsSection>),
    Actions(Entity<StaffUserActionsSection>),
    Sessions(Entity<StaffUserSessionsSection>),
    Notes(Entity<StaffNotes>),
    Reports(Entity<StaffReportsSection>),
    Audit(Entity<StaffAuditSection>),
}

impl SectionView {
    fn section(&self) -> StaffSection {
        match self {
            SectionView::Info(_) => StaffSection::Info,
            SectionView::Flags(_) => StaffSection::Flags,
            SectionView::Actions(_) => StaffSection::Actions,
            SectionView::Sessions(_) => StaffSection::Sessions,
            SectionView::Notes(_) => StaffSection::Notes,
            SectionView::Reports(_) => StaffSection::Reports,
            SectionView::Audit(_) => StaffSection::Audit,
        }
    }

    fn element(&self) -> AnyElement {
        match self {
            SectionView::Info(view) => view.clone().into_any_element(),
            SectionView::Flags(view) => view.clone().into_any_element(),
            SectionView::Actions(view) => view.clone().into_any_element(),
            SectionView::Sessions(view) => view.clone().into_any_element(),
            SectionView::Notes(view) => view.clone().into_any_element(),
            SectionView::Reports(view) => view.clone().into_any_element(),
            SectionView::Audit(view) => view.clone().into_any_element(),
        }
    }
}

pub struct StaffUserPage {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    user_id: String,
    window_handle: AnyWindowHandle,
    section: StaffSection,
    section_view: Option<SectionView>,
    modal: Option<AnyView>,
    link_signal: Entity<StaffLinkSignalSection>,
}

impl StaffUserPage {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        user_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch_rest = rest.clone();
        let fetch_user_id = user_id.clone();
        query_client::ensure(
            &user_key(&user_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let user_id = fetch_user_id.clone();
                async move { rest.staff_user(&user_id).await }
            },
            cx,
        );
        let link_signal = {
            let rest = rest.clone();
            let user_id = user_id.clone();
            cx.new(|cx| StaffLinkSignalSection::new(rest, "user", &user_id, cx))
        };
        Self {
            chat,
            rest,
            user_id,
            window_handle: window.window_handle(),
            section: StaffSection::Info,
            section_view: None,
            modal: None,
            link_signal,
        }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    fn set_section(&mut self, section: StaffSection, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    fn handle_updated(&mut self, mut user: StaffUser, cx: &mut Context<Self>) {
        if let Some(previous) = query_client::data::<StaffUser>(&user_key(&self.user_id), cx) {
            user.last_seen_at = previous.last_seen_at.clone();
            user.age_verified_at = previous.age_verified_at.clone();
            user.upload_quota = previous.upload_quota.clone();
        }
        query_client::set_data(&user_key(&self.user_id), user, QueryOptions::default(), cx);
        query_client::invalidate(&["staff-actions", &self.user_id], cx);
        cx.notify();
    }

    fn handle_forced_logout(&mut self, cx: &mut Context<Self>) {
        query_client::invalidate(&["staff-actions", &self.user_id], cx);
        query_client::invalidate(&["staff-sessions", &self.user_id], cx);
    }

    fn handle_warned(&mut self, cx: &mut Context<Self>) {
        query_client::invalidate(&["staff-actions", &self.user_id], cx);
    }

    fn handle_hard_deleted(&mut self, cx: &mut Context<Self>) {
        query_client::remove(&["staff-user", &self.user_id], cx);
        query_client::invalidate(&["staff-all-actions"], cx);
        let chat = self.chat.clone();
        let _ = self.window_handle.update(cx, |_root, window, cx| {
            navigate_staff(&chat, StaffPage::Home, window, cx);
        });
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        cx.notify();
    }

    fn on_updated(&self, cx: &Context<Self>) -> StaffUserUpdated {
        let page = cx.weak_entity();
        Rc::new(move |user, cx| {
            let _ = page.update(cx, |page, cx| page.handle_updated(user, cx));
        })
    }

    fn on_updated_and_close(&self, cx: &Context<Self>) -> StaffUserUpdated {
        let page = cx.weak_entity();
        Rc::new(move |user, cx| {
            let _ = page.update(cx, |page, cx| {
                page.close_modal(cx);
                page.handle_updated(user, cx);
            });
        })
    }

    fn done_and_close(
        &self,
        after: fn(&mut StaffUserPage, &mut Context<StaffUserPage>),
        cx: &Context<Self>,
    ) -> StaffDone {
        let page = cx.weak_entity();
        Rc::new(move |cx| {
            let _ = page.update(cx, |page, cx| {
                page.close_modal(cx);
                after(page, cx);
            });
        })
    }

    fn open_modal(
        &mut self,
        request: StaffUserModalRequest,
        user: &StaffUser,
        viewer_is_founder: bool,
        cx: &mut Context<Self>,
    ) {
        let close_page = cx.weak_entity();
        let on_close: ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_page.update(cx, |page, cx| page.close_modal(cx));
        });
        let rest = self.rest.clone();
        let user_id = user.user.id.clone();
        let username = user.user.username.clone();
        let modal: AnyView = match request {
            StaffUserModalRequest::Disable { disable } => {
                let on_success = self.on_updated_and_close(cx);
                cx.new(|cx| {
                    StaffUserDisableConfirm::new(
                        rest, user_id, username, disable, on_close, on_success, cx,
                    )
                })
                .into()
            }
            StaffUserModalRequest::ForceLogout => {
                let on_success = self.done_and_close(Self::handle_forced_logout, cx);
                cx.new(|cx| {
                    StaffUserForceLogoutConfirm::new(
                        rest, user_id, username, on_close, on_success, cx,
                    )
                })
                .into()
            }
            StaffUserModalRequest::Warn => {
                let on_success = self.done_and_close(Self::handle_warned, cx);
                cx.new(|cx| {
                    StaffUserWarnConfirm::new(rest, user_id, username, on_close, on_success, cx)
                })
                .into()
            }
            StaffUserModalRequest::Restrict => {
                let on_success = self.on_updated_and_close(cx);
                cx.new(|cx| StaffUserRestrictConfirm::new(rest, user_id, on_close, on_success, cx))
                    .into()
            }
            StaffUserModalRequest::Delete { hard_only } => {
                let on_soft_deleted = self.on_updated_and_close(cx);
                let on_hard_deleted = self.done_and_close(Self::handle_hard_deleted, cx);
                cx.new(|cx| {
                    StaffUserDeleteConfirm::new(
                        StaffUserDeleteConfirmProps {
                            rest,
                            user_id,
                            username,
                            is_founder: viewer_is_founder,
                            allow_hard_delete_only: hard_only,
                            on_close,
                            on_soft_deleted,
                            on_hard_deleted,
                        },
                        cx,
                    )
                })
                .into()
            }
            StaffUserModalRequest::SetPassword => {
                let on_success = self.done_and_close(|_page, _cx| {}, cx);
                cx.new(|cx| {
                    StaffUserSetPasswordConfirm::new(
                        rest, user_id, username, on_close, on_success, cx,
                    )
                })
                .into()
            }
        };
        self.modal = Some(modal);
        cx.notify();
    }

    fn modal_opener(&self, viewer_is_founder: bool, cx: &Context<Self>) -> StaffModalOpener {
        let page = cx.weak_entity();
        Rc::new(move |request, _window, cx| {
            let _ = page.update(cx, |page, cx| {
                let Some(user) =
                    query_client::data::<StaffUser>(&user_key(&page.user_id), cx).cloned()
                else {
                    return;
                };
                page.open_modal(request, &user, viewer_is_founder, cx);
            });
        })
    }

    fn sync_section(
        &mut self,
        user: &StaffUser,
        viewer: Option<&User>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let protected_target = user.is_protected_from(viewer);
        let viewer_is_founder = viewer.is_some_and(|viewer| has_user_flag(viewer, "Founder"));
        if self
            .section_view
            .as_ref()
            .is_none_or(|view| view.section() != self.section)
        {
            let rest = self.rest.clone();
            let user_id = user.user.id.clone();
            self.section_view =
                Some(match self.section {
                    StaffSection::Info => {
                        let on_updated = self.on_updated(cx);
                        let user = user.clone();
                        SectionView::Info(cx.new(|cx| {
                            StaffUserInfoSection::new(
                                rest,
                                user,
                                protected_target,
                                on_updated,
                                window,
                                cx,
                            )
                        }))
                    }
                    StaffSection::Flags => {
                        let on_updated = self.on_updated(cx);
                        let user = user.clone();
                        SectionView::Flags(cx.new(|_cx| {
                            StaffUserFlagsSection::new(rest, user, viewer_is_founder, on_updated)
                        }))
                    }
                    StaffSection::Actions => {
                        let on_updated = self.on_updated(cx);
                        let open_modal = self.modal_opener(viewer_is_founder, cx);
                        let user = user.clone();
                        SectionView::Actions(cx.new(|_cx| {
                            StaffUserActionsSection::new(
                                rest,
                                user,
                                protected_target,
                                viewer_is_founder,
                                on_updated,
                                open_modal,
                            )
                        }))
                    }
                    StaffSection::Sessions => SectionView::Sessions(cx.new(|cx| {
                        StaffUserSessionsSection::new(rest, user_id, protected_target, cx)
                    })),
                    StaffSection::Notes => {
                        SectionView::Notes(cx.new(|cx| StaffNotes::for_user(rest, user_id, cx)))
                    }
                    StaffSection::Reports => {
                        let chat = self.chat.clone();
                        SectionView::Reports(cx.new(|cx| {
                            StaffReportsSection::new(
                                StaffReportTarget::User(user_id),
                                Rc::new(move |report_id, window, cx| {
                                    navigate_staff(&chat, StaffPage::Report(report_id), window, cx);
                                }),
                                cx,
                            )
                        }))
                    }
                    StaffSection::Audit | StaffSection::SpaceLog => SectionView::Audit(
                        cx.new(|cx| StaffAuditSection::for_user(rest, user_id, cx)),
                    ),
                });
            return;
        }
        match self.section_view.as_ref() {
            Some(SectionView::Info(view)) => view.update(cx, |section, cx| {
                section.sync(user.clone(), protected_target, window, cx)
            }),
            Some(SectionView::Flags(view)) => view.update(cx, |section, _cx| {
                section.sync(user.clone(), viewer_is_founder)
            }),
            Some(SectionView::Actions(view)) => view.update(cx, |section, _cx| {
                section.sync(user.clone(), protected_target, viewer_is_founder)
            }),
            Some(SectionView::Sessions(view)) => {
                view.update(cx, |section, _cx| section.sync(protected_target))
            }
            Some(SectionView::Notes(_))
            | Some(SectionView::Reports(_))
            | Some(SectionView::Audit(_))
            | None => {}
        }
    }
}

impl Render for StaffUserPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = user_key(&self.user_id);
        let state = query_client::state(&key, cx);
        let user = query_client::data::<StaffUser>(&key, cx).cloned();
        let muted = cx.theme().typography.colors.muted;
        let back_chat = self.chat.clone();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: user
                    .as_ref()
                    .map_or_else(
                        || t("staff:nav.users"),
                        |user| user_display_name(&user.user).to_owned(),
                    )
                    .into(),
                icon: user.as_ref().map(|user| {
                    img(self.rest.user_avatar_url(
                        &user.user,
                        DefaultAvatarVersion::Light,
                        256,
                        true,
                    ))
                    .size(px(HEADER_AVATAR_SIZE))
                    .rounded_full()
                    .into_any_element()
                }),
                title_decorator: user.as_ref().map(|user| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .whitespace_nowrap()
                        .child(format!("@{}", user.user.username))
                        .into_any_element()
                }),
                back: Some(StaffBack {
                    label: t("staff:nav.lookup").into(),
                    on_back: Rc::new(move |window, cx| {
                        navigate_staff(&back_chat, StaffPage::Home, window, cx);
                    }),
                }),
                trailing: None,
            },
            window,
            cx,
        );

        let body = match user.filter(|_| !state.is_error()) {
            Some(user) => {
                let viewer = self
                    .chat
                    .upgrade()
                    .and_then(|chat| chat.read(cx).current_user(cx));
                self.sync_section(&user, viewer.as_ref(), window, cx);
                let section_page = cx.weak_entity();
                let tabs = staff_section_tabs(
                    &StaffSection::USER,
                    self.section,
                    Rc::new(move |section, _window, cx| {
                        let _ = section_page.update(cx, |page, cx| page.set_section(section, cx));
                    }),
                );
                let show_link_signal = matches!(self.section, StaffSection::Info)
                    && link_signal_shown("user", &self.user_id, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.0))
                    .child(tabs)
                    .when(show_link_signal, |column| {
                        column.child(self.link_signal.clone())
                    })
                    .children(self.section_view.as_ref().map(SectionView::element))
                    .into_any_element()
            }
            None if state.is_loading() => list_skeleton(
                "staff-user-skeleton",
                mutualzz_i18n::t("chat:loading"),
                SKELETON_COUNT,
                ListRowSkeletonProps::default(),
                cx,
            )
            .into_any_element(),
            None => muted_text(t("settings:profile.viewer.userNotFound"), cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(staff_detail_paper("staff-user-scroll", breakpoint, cx).child(body))
            .children(self.modal.clone())
    }
}
