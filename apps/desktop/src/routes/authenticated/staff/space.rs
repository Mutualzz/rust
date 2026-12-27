use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, Context, Entity, IntoElement, Render, WeakEntity,
    Window, div, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    StaffPage, StaffSection, StaffSpace, StaffSpaceResponse, has_user_flag,
};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui::ModalCloseHandler;
use mutualzz_ui_core::{breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_detail_paper};
use crate::components::modals::staff_space_action_confirm::{
    StaffSpaceActionConfirm, StaffSpaceActionDone,
};
use crate::components::modals::staff_space_vanity_modal::StaffSpaceVanityModal;
use crate::components::skeletons::list_row_skeleton::{ListRowSkeletonProps, list_skeleton};
use crate::components::space::space_badge::space_badge;
use crate::components::space::space_icon::space_icon;
use crate::components::space_audit_log::space_audit_log_list::SpaceAuditLogList;
use crate::components::staff::link_signals::{StaffLinkSignalSection, link_signal_shown};
use crate::components::staff::muted_text;
use crate::components::staff::sections::audit::StaffAuditSection;
use crate::components::staff::sections::notes::StaffNotes;
use crate::components::staff::sections::reports::{StaffReportTarget, StaffReportsSection};
use crate::components::staff::sections::space_actions::{
    StaffSpaceModalOpener, StaffSpaceModalRequest, staff_space_actions_section,
};
use crate::components::staff::sections::space_flags::{StaffSpaceFlagsSection, StaffSpaceUpdated};
use crate::components::staff::sections::space_info::staff_space_info_section;
use crate::components::staff::staff_panel_header::{
    StaffBack, StaffPanelHeaderProps, staff_panel_header,
};
use crate::components::staff::staff_requests::ensure_staff_query;
use crate::components::staff::staff_section_tabs::staff_section_tabs;
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const HEADER_ICON_SIZE: f32 = 32.0;
const HEADER_BADGE_SIZE: f32 = 20.0;
const SKELETON_COUNT: usize = 4;
const SPACE_LOG_MAX_WIDTH: f32 = 720.0;

fn space_key(space_id: &str) -> QueryKey {
    QueryKey::new(["staff-space".to_owned(), space_id.to_owned()])
}

pub struct StaffSpacePage {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    space_id: String,
    window_handle: AnyWindowHandle,
    section: StaffSection,
    flags: Option<Entity<StaffSpaceFlagsSection>>,
    notes: Option<Entity<StaffNotes>>,
    reports: Option<Entity<StaffReportsSection>>,
    audit: Option<Entity<StaffAuditSection>>,
    space_log: Option<Entity<SpaceAuditLogList>>,
    modal: Option<AnyView>,
    link_signal: Entity<StaffLinkSignalSection>,
}

impl StaffSpacePage {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        space_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ensure_staff_query::<StaffSpaceResponse, _>(
            &space_key(&space_id),
            Opcode::StaffSpaceGet,
            serde_json::json!({ "spaceId": space_id }),
            "staff:space.notFound",
            |response| response.space,
            cx,
        );
        let link_signal = {
            let rest = rest.clone();
            let space_id = space_id.clone();
            cx.new(|cx| StaffLinkSignalSection::new(rest, "space", &space_id, cx))
        };
        Self {
            link_signal,
            chat,
            rest,
            space_id,
            window_handle: window.window_handle(),
            section: StaffSection::Info,
            flags: None,
            notes: None,
            reports: None,
            audit: None,
            space_log: None,
            modal: None,
        }
    }

    pub fn space_id(&self) -> &str {
        &self.space_id
    }

    fn set_section(&mut self, section: StaffSection, cx: &mut Context<Self>) {
        if self.section == section {
            return;
        }
        self.section = section;
        self.flags = None;
        self.notes = None;
        self.reports = None;
        self.audit = None;
        self.space_log = None;
        cx.notify();
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        cx.notify();
    }

    fn invalidate_lists(&self, cx: &mut Context<Self>) {
        query_client::invalidate(&["staff-spaces"], cx);
        query_client::invalidate(&["staff-all-actions"], cx);
        query_client::invalidate(&["staff-space-actions", &self.space_id], cx);
    }

    fn handle_updated(&mut self, space: StaffSpace, cx: &mut Context<Self>) {
        query_client::set_data(
            &space_key(&self.space_id),
            space,
            QueryOptions::default(),
            cx,
        );
        self.invalidate_lists(cx);
        cx.notify();
    }

    fn handle_deleted(&mut self, cx: &mut Context<Self>) {
        self.invalidate_lists(cx);
        let chat = self.chat.clone();
        let window_handle = self.window_handle;
        cx.defer(move |cx| {
            let _ = window_handle.update(cx, |_root, window, cx| {
                navigate_staff(&chat, StaffPage::SpaceLookup, window, cx);
            });
        });
    }

    fn on_updated(&self, cx: &Context<Self>) -> StaffSpaceUpdated {
        let page = cx.weak_entity();
        Rc::new(move |space, cx| {
            let _ = page.update(cx, |page, cx| {
                page.close_modal(cx);
                page.handle_updated(space, cx);
            });
        })
    }

    fn open_modal(
        &mut self,
        request: StaffSpaceModalRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(space) = query_client::data::<StaffSpace>(&space_key(&self.space_id), cx).cloned()
        else {
            return;
        };
        let close_page = cx.weak_entity();
        let on_close: ModalCloseHandler = Rc::new(move |_window, cx| {
            let _ = close_page.update(cx, |page, cx| page.close_modal(cx));
        });
        let modal: AnyView = match request {
            StaffSpaceModalRequest::Confirm(mode) => {
                let done_page = cx.weak_entity();
                let on_done: StaffSpaceActionDone = Rc::new(move |updated, cx| {
                    let _ = done_page.update(cx, |page, cx| {
                        page.close_modal(cx);
                        match updated {
                            Some(space) => page.handle_updated(space, cx),
                            None => page.handle_deleted(cx),
                        }
                    });
                });
                cx.new(|cx| {
                    StaffSpaceActionConfirm::new(
                        space.space.id.clone(),
                        space.space.name.clone(),
                        mode,
                        on_close,
                        on_done,
                        cx,
                    )
                })
                .into()
            }
            StaffSpaceModalRequest::Vanity => {
                let on_updated = self.on_updated(cx);
                cx.new(|cx| StaffSpaceVanityModal::new(&space, on_close, on_updated, window, cx))
                    .into()
            }
        };
        self.modal = Some(modal);
        cx.notify();
    }

    fn section_element(
        &mut self,
        space: &StaffSpace,
        viewer_is_founder: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.section {
            StaffSection::Info | StaffSection::Sessions => {
                let chat = self.chat.clone();
                staff_space_info_section(
                    space,
                    Rc::new(move |user_id, window: &mut Window, cx: &mut App| {
                        navigate_staff(&chat, StaffPage::User(user_id), window, cx);
                    }),
                    cx,
                )
            }
            StaffSection::Flags => {
                let on_updated = self.on_updated(cx);
                let rest = self.rest.clone();
                let flags = self
                    .flags
                    .get_or_insert_with(|| {
                        cx.new(|_cx| {
                            StaffSpaceFlagsSection::new(
                                rest,
                                space.clone(),
                                viewer_is_founder,
                                on_updated,
                            )
                        })
                    })
                    .clone();
                flags.update(cx, |section, _cx| {
                    section.sync(space.clone(), viewer_is_founder)
                });
                flags.into_any_element()
            }
            StaffSection::Actions => {
                let page = cx.weak_entity();
                let open_modal: StaffSpaceModalOpener = Rc::new(move |request, window, cx| {
                    let _ = page.update(cx, |page, cx| page.open_modal(request, window, cx));
                });
                staff_space_actions_section(space.space.is_in_lockdown(), open_modal)
            }
            StaffSection::Notes => {
                let space_id = self.space_id.clone();
                self.notes
                    .get_or_insert_with(|| cx.new(|cx| StaffNotes::for_space(space_id, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffSection::Reports => {
                let target = StaffReportTarget::Space(self.space_id.clone());
                let chat = self.chat.clone();
                self.reports
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            StaffReportsSection::new(
                                target,
                                Rc::new(move |report_id, window, cx| {
                                    navigate_staff(&chat, StaffPage::Report(report_id), window, cx);
                                }),
                                cx,
                            )
                        })
                    })
                    .clone()
                    .into_any_element()
            }
            StaffSection::Audit => {
                let space_id = self.space_id.clone();
                self.audit
                    .get_or_insert_with(|| cx.new(|cx| StaffAuditSection::for_space(space_id, cx)))
                    .clone()
                    .into_any_element()
            }
            StaffSection::SpaceLog => {
                let Some(client_state) = self
                    .chat
                    .upgrade()
                    .map(|chat| chat.read(cx).client_state().clone())
                else {
                    return div().into_any_element();
                };
                let rest = self.rest.clone();
                let space_id = self.space_id.clone();
                let list = self
                    .space_log
                    .get_or_insert_with(|| {
                        cx.new(|cx| SpaceAuditLogList::new(rest, client_state, space_id, cx))
                    })
                    .clone();
                div()
                    .flex()
                    .flex_col()
                    .max_w(px(SPACE_LOG_MAX_WIDTH))
                    .child(list)
                    .into_any_element()
            }
        }
    }
}

impl Render for StaffSpacePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let key = space_key(&self.space_id);
        let state = query_client::state(&key, cx);
        let space = query_client::data::<StaffSpace>(&key, cx).cloned();
        let viewer_is_founder = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .is_some_and(|user| has_user_flag(&user, "Founder"));

        let back_chat = self.chat.clone();
        let icon = space.as_ref().map(|entry| {
            space_icon(
                "staff-space-header-icon",
                &entry.space.name,
                self.rest.space_icon_url(&entry.space),
                false,
                HEADER_ICON_SIZE,
                cx,
            )
            .into_any_element()
        });
        let badge = space.as_ref().and_then(|entry| {
            space_badge(
                "staff-space-header-badge",
                entry.space.flag_bits(),
                HEADER_BADGE_SIZE,
                cx,
            )
        });
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: space
                    .as_ref()
                    .map_or_else(|| t("staff:nav.spaces"), |entry| entry.space.name.clone())
                    .into(),
                icon,
                title_decorator: badge,
                back: Some(StaffBack {
                    label: t("staff:nav.lookup").into(),
                    on_back: Rc::new(move |window, cx| {
                        navigate_staff(&back_chat, StaffPage::SpaceLookup, window, cx);
                    }),
                }),
                trailing: None,
            },
            window,
            cx,
        );

        let failed = state.error.clone().filter(|_| state.is_error());
        let body = match space.filter(|_| failed.is_none()) {
            Some(space) => {
                let section_page = cx.weak_entity();
                let tabs = staff_section_tabs(
                    &StaffSection::SPACE,
                    self.section,
                    Rc::new(move |section, _window, cx| {
                        let _ = section_page.update(cx, |page, cx| page.set_section(section, cx));
                    }),
                );
                let section = self.section_element(&space, viewer_is_founder, cx);
                let show_link_signal = matches!(self.section, StaffSection::Info)
                    && link_signal_shown("space", &self.space_id, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.0))
                    .child(tabs)
                    .when(show_link_signal, |column| {
                        column.child(self.link_signal.clone())
                    })
                    .child(section)
                    .into_any_element()
            }
            None if state.is_loading() => list_skeleton(
                "staff-space-skeleton",
                mutualzz_i18n::t("staff:home.loading"),
                SKELETON_COUNT,
                ListRowSkeletonProps::default(),
                cx,
            )
            .into_any_element(),
            None => muted_text(failed.unwrap_or_else(|| t("staff:space.notFound")), cx)
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w(px(0.0))
            .child(header)
            .child(staff_detail_paper("staff-space-scroll", breakpoint, cx).child(body))
            .children(self.modal.clone())
    }
}
