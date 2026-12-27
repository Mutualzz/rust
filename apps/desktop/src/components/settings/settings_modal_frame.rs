use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{
    Breakpoint, OverlaySurfaceRole, SurfaceRole, breakpoint_for_width, theme_spacing,
};

use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::paper::{self, paper};
use crate::components::settings::SettingsAction;
use crate::components::settings::motion::open_scale;
use crate::components::settings::settings_content::{SettingsContentProps, settings_content};
use crate::components::settings::settings_sidebar::{
    SETTINGS_SIDEBAR_WIDTH, SettingsSidebarProps, settings_sidebar,
};
use crate::components::settings::state::{SettingsState, guarded, keep_editing};
use crate::components::settings::types::SettingsLocation;

const FRAME_WIDTH: f32 = 1100.0;
const FRAME_HEIGHT: f32 = 760.0;
const FRAME_RADIUS: f32 = 12.0;
const SHADOW_SPACE: f32 = 16.0;
const MODAL_PADDING: f32 = 64.0;

pub struct SettingsModalFrameProps {
    pub location: Option<SettingsLocation>,
    pub identity: AnyElement,
    pub footer: Vec<AnyElement>,
    pub sections: Vec<AnyElement>,
    pub on_close: SettingsAction,
}

fn is_narrow(window: &Window) -> bool {
    matches!(
        breakpoint_for_width(f32::from(window.viewport_size().width)),
        Breakpoint::Xs | Breakpoint::Sm
    )
}

fn frame_width(window: &Window) -> f32 {
    FRAME_WIDTH.min(f32::from(window.viewport_size().width) - SHADOW_SPACE * 2.0)
}

pub fn settings_page_width(window: &Window) -> f32 {
    let sidebar = if is_narrow(window) {
        0.0
    } else {
        SETTINGS_SIDEBAR_WIDTH
    };
    frame_width(window) - sidebar - f32::from(theme_spacing(3.0)) * 2.0
}

pub fn settings_modal_frame(
    props: SettingsModalFrameProps,
    state: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let SettingsModalFrameProps {
        location,
        identity,
        footer,
        sections,
        on_close,
    } = props;
    let narrow = is_narrow(window);
    let height = FRAME_HEIGHT
        .min(f32::from(window.viewport_size().height) - MODAL_PADDING - SHADOW_SPACE * 2.0);
    let sidebar = settings_sidebar(
        SettingsSidebarProps {
            identity,
            footer,
            full_width: narrow,
            location: location.clone(),
        },
        state,
        window,
        cx,
    );
    let scale = open_scale("settings-open-scale", window, cx);
    let (side, nested) = if narrow {
        (None, Some(sidebar))
    } else {
        (Some(sidebar), None)
    };
    let content = settings_content(
        SettingsContentProps {
            sidebar: nested,
            location,
            sections,
            on_close: guarded(state, on_close),
        },
        state,
        cx,
    );
    let confirm = state.read(cx).pending_leave().map(|proceed| {
        let close_state = state.clone();
        let confirm_state = state.clone();
        confirm_dialog(
            ConfirmDialogProps {
                id: "settings-leave",
                title: t("settings:profile.editor.leaveTitle").into(),
                body: t("settings:profile.editor.leaveDescription").into(),
                confirm_label: t("settings:profile.editor.leaveConfirm").into(),
                cancel_label: t("settings:profile.editor.keepEditing").into(),
                pending: false,
                body_opacity: 1.0,
                confirm_color: mutualzz_ui_core::Color::Danger,
                confirm_loading: false,
                on_close: Rc::new(move |window, cx| keep_editing(&close_state, window, cx)),
                on_confirm: Rc::new(move |window, cx| {
                    keep_editing(&confirm_state, window, cx);
                    proceed(window, cx);
                }),
            },
            window,
            cx,
        )
    });
    div()
        .p(px(SHADOW_SPACE))
        .when_some(scale, |frame, scale| frame.scale(scale))
        .child(
            paper(
                PaperProps {
                    surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                    elevation: paper::embossed(5, 1),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_row()
            .w(px(frame_width(window)))
            .h(px(height))
            .rounded(px(FRAME_RADIUS))
            .overflow_hidden()
            .children(side)
            .child(content),
        )
        .children(confirm)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext};
    use gpui::{point, size};
    use gpui_phosphor::IconName;

    use super::*;
    use crate::components::settings::state::{begin_frame, navigate, register_draft};
    use crate::components::settings::types::{
        SettingsCategory, SettingsDraft, SettingsPage, SettingsSubcategory,
    };

    const SECTION_HEIGHT: f32 = 900.0;

    struct Host {
        state: Entity<SettingsState>,
        dirty: bool,
        closed: bool,
    }

    fn categories() -> Vec<SettingsCategory> {
        vec![SettingsCategory::new(
            "category",
            Some("settings:nav.account"),
            vec![
                SettingsPage::new("stacked", "settings:pages.privacy", IconName::Shield)
                    .stacked()
                    .subcategories(vec![
                        SettingsSubcategory::new("first", "settings:privacy.title"),
                        SettingsSubcategory::new("second", "settings:nav.activity"),
                        SettingsSubcategory::new("third", "settings:privacy.blockedUsers"),
                    ]),
                SettingsPage::new("plain", "settings:pages.myAccount", IconName::UserGear),
            ],
        )]
    }

    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let location = begin_frame(&self.state, categories(), window, cx);
            if self.dirty {
                register_draft(
                    &self.state,
                    SettingsDraft {
                        saving: false,
                        can_save: true,
                        on_save: Rc::new(|_window, _cx| {}),
                        on_reset: Rc::new(|_window, _cx| {}),
                    },
                    cx,
                );
            }
            let sections = location
                .iter()
                .flat_map(|location| location.rendered())
                .map(|_location| {
                    div()
                        .flex_none()
                        .w_full()
                        .h(px(SECTION_HEIGHT))
                        .into_any_element()
                })
                .collect();
            let host = cx.weak_entity();
            let state = self.state.clone();
            settings_modal_frame(
                SettingsModalFrameProps {
                    location,
                    identity: div().into_any_element(),
                    footer: Vec::new(),
                    sections,
                    on_close: Rc::new(move |_window, cx| {
                        let _ = host.update(cx, |host, cx| {
                            host.closed = true;
                            cx.notify();
                        });
                    }),
                },
                &state,
                window,
                cx,
            )
        }
    }

    fn settle(cx: &mut VisualTestContext) {
        for _ in 0..6 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn open<'a>(
        address: &'static str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Host>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            mutualzz_ui::init(cx);
            mutualzz_ui::set_reduced_motion(true);
        });
        let (host, cx) = cx.add_window_view(|_window, cx| Host {
            state: cx.new(|cx| SettingsState::new(address, &[], cx)),
            dirty: false,
            closed: false,
        });
        cx.simulate_resize(size(px(1280.0), px(900.0)));
        settle(cx);
        (host, cx)
    }

    fn address(host: &Entity<Host>, cx: &mut VisualTestContext) -> String {
        host.read_with(cx, |host, cx| {
            host.state
                .read(cx)
                .location()
                .expect("a visible page")
                .address()
        })
    }

    fn scroll_top(host: &Entity<Host>, cx: &mut VisualTestContext) -> f32 {
        host.read_with(cx, |host, cx| {
            -f32::from(host.state.read(cx).scroll().offset().y)
        })
    }

    fn go(host: &Entity<Host>, address: &'static str, cx: &mut VisualTestContext) {
        let state = host.read_with(cx, |host, _cx| host.state.clone());
        cx.update(|window, cx| navigate(&state, address, window, cx));
        settle(cx);
    }

    fn wheel(distance: f32, cx: &mut VisualTestContext) {
        cx.simulate_event(ScrollEvent {
            position: point(px(800.0), px(500.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(distance))),
            ..ScrollEvent::default()
        });
        settle(cx);
    }

    #[gpui::test]
    fn stacked_pages_open_scroll_and_follow_the_scroll(cx: &mut TestAppContext) {
        let (host, cx) = open("stacked/second", cx);
        assert_eq!(address(&host, cx), "stacked/second");
        let second = scroll_top(&host, cx);
        assert!(second > SECTION_HEIGHT, "opened at {second}");

        go(&host, "stacked/first", cx);
        assert_eq!(scroll_top(&host, cx), 0.0);
        assert_eq!(address(&host, cx), "stacked/first");

        wheel(-second, cx);
        assert_eq!(address(&host, cx), "stacked/second");
        wheel(-10_000.0, cx);
        assert_eq!(address(&host, cx), "stacked/third");

        go(&host, "plain", cx);
        assert_eq!(address(&host, cx), "plain");
        assert_eq!(scroll_top(&host, cx), 0.0);
    }

    #[gpui::test]
    fn unsaved_changes_block_leaving_but_not_other_sections(cx: &mut TestAppContext) {
        let (host, cx) = open("stacked/first", cx);
        host.update(cx, |host, cx| {
            host.dirty = true;
            cx.notify();
        });
        settle(cx);
        let state = host.read_with(cx, |host, _cx| host.state.clone());

        go(&host, "stacked/second", cx);
        assert_eq!(address(&host, cx), "stacked/second");
        assert!(state.read_with(cx, |state, _cx| state.pending_leave().is_none()));

        go(&host, "plain", cx);
        assert_eq!(address(&host, cx), "stacked/second");
        let proceed = state
            .read_with(cx, |state, _cx| state.pending_leave())
            .expect("asked before leaving");
        cx.update(|window, cx| {
            keep_editing(&state, window, cx);
            proceed(window, cx);
        });
        host.update(cx, |host, _cx| host.dirty = false);
        settle(cx);
        assert_eq!(address(&host, cx), "plain");
        assert!(!host.read_with(cx, |host, _cx| host.closed));
    }
}
