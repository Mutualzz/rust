use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, Context, Entity, FontWeight, IntoElement, Render,
    WeakEntity, Window, div, prelude::*,
};
use gpui_phosphor::IconName;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    StaffPage, StaffSection, StaffUser, has_user_flag, user_display_name,
};
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, ModalCloseHandler, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::modals::staff_user_delete_confirm::{
    StaffUserDeleteConfirm, StaffUserDeleteConfirmProps,
};
use crate::components::modals::staff_user_disable_confirm::StaffUserDisableConfirm;
use crate::components::modals::staff_user_force_logout_confirm::StaffUserForceLogoutConfirm;
use crate::components::modals::staff_user_restrict_confirm::StaffUserRestrictConfirm;
use crate::components::modals::staff_user_set_password_confirm::StaffUserSetPasswordConfirm;
use crate::components::modals::staff_user_warn_confirm::StaffUserWarnConfirm;
use crate::components::skeletons::page_skeletons::staff_user_skeleton;
use crate::components::staff::sections::actions::StaffUserActionsSection;
use crate::components::staff::sections::audit::StaffUserAuditSection;
use crate::components::staff::sections::flags::StaffUserFlagsSection;
use crate::components::staff::sections::info::StaffUserInfoSection;
use crate::components::staff::sections::notes::StaffUserNotesSection;
use crate::components::staff::sections::sessions::StaffUserSessionsSection;
use crate::components::staff::sections::{StaffModalOpener, StaffUserModalRequest};
use crate::components::staff::staff_panel_header::{StaffPanelHeaderProps, staff_panel_header};
use crate::components::staff::staff_user_sidebar::{StaffUserSidebarProps, staff_user_sidebar};
use crate::components::staff::{StaffDone, StaffUserUpdated};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

fn user_key(user_id: &str) -> QueryKey {
    QueryKey::new(["staff-user".to_owned(), user_id.to_owned()])
}

enum SectionView {
    Info(Entity<StaffUserInfoSection>),
    Flags(Entity<StaffUserFlagsSection>),
    Actions(Entity<StaffUserActionsSection>),
    Sessions(Entity<StaffUserSessionsSection>),
    Notes(Entity<StaffUserNotesSection>),
    Audit(Entity<StaffUserAuditSection>),
}

impl SectionView {
    fn section(&self) -> StaffSection {
        match self {
            SectionView::Info(_) => StaffSection::Info,
            SectionView::Flags(_) => StaffSection::Flags,
            SectionView::Actions(_) => StaffSection::Actions,
            SectionView::Sessions(_) => StaffSection::Sessions,
            SectionView::Notes(_) => StaffSection::Notes,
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
        Self {
            chat,
            rest,
            user_id,
            window_handle: window.window_handle(),
            section: StaffSection::Info,
            section_view: None,
            modal: None,
        }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    fn set_section(&mut self, section: StaffSection, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    fn handle_updated(&mut self, user: StaffUser, cx: &mut Context<Self>) {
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
                    StaffSection::Notes => SectionView::Notes(
                        cx.new(|cx| StaffUserNotesSection::new(rest, user_id, cx)),
                    ),
                    StaffSection::Audit => SectionView::Audit(
                        cx.new(|cx| StaffUserAuditSection::new(rest, user_id, cx)),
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
            Some(SectionView::Notes(_)) | Some(SectionView::Audit(_)) | None => {}
        }
    }
}

impl Render for StaffUserPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = user_key(&self.user_id);
        let state = query_client::state(&key, cx);
        let Some(user) = query_client::data::<StaffUser>(&key, cx).cloned() else {
            if state.error.is_some() && !state.is_fetching {
                return div()
                    .flex()
                    .flex_1()
                    .size_full()
                    .justify_center()
                    .items_center()
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .text_color(cx.theme().typography.colors.secondary)
                            .child(t("settings:profile.viewer.userNotFound")),
                    )
                    .into_any_element();
            }
            return staff_user_skeleton();
        };

        let viewer = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx));
        self.sync_section(&user, viewer.as_ref(), window, cx);

        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let muted = cx.theme().typography.colors.muted;
        let section_page = cx.weak_entity();
        let back_chat = self.chat.clone();
        let header_chat = self.chat.clone();
        let avatar_url =
            self.rest
                .user_avatar_url(&user.user, DefaultAvatarVersion::Light, 256, true);

        div()
            .flex()
            .flex_row()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .child(staff_user_sidebar(
                StaffUserSidebarProps {
                    user: user.clone(),
                    avatar_url,
                    section: self.section,
                    on_section_change: Rc::new(move |section, _window, cx| {
                        let _ = section_page.update(cx, |page, cx| page.set_section(section, cx));
                    }),
                    on_back: Rc::new(move |window, cx| {
                        navigate_staff(&back_chat, StaffPage::Home, window, cx);
                    }),
                },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .child(staff_panel_header(
                        StaffPanelHeaderProps {
                            title: user_display_name(&user.user).to_owned().into(),
                            icon: IconName::User,
                            back_label: t("staff:title").into(),
                            on_back: Rc::new(move |window, cx| {
                                navigate_staff(&header_chat, StaffPage::Home, window, cx);
                            }),
                            trailing: None,
                        },
                        window,
                        cx,
                    ))
                    .child(
                        staff_scroll_paper("staff-user-scroll", breakpoint, false, cx)
                            .gap(theme_spacing(1.5))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(muted)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(self.section.title_key())),
                            )
                            .children(self.section_view.as_ref().map(SectionView::element)),
                    ),
            )
            .children(self.modal.clone())
            .into_any_element()
    }
}
