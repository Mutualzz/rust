use gpui::{AnyElement, Context, Entity, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::navigation::{AppRoute, ExploreTab};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, HorizontalAlign, PaperProps};
use mutualzz_ui_core::{SurfaceRole, Variant, WallpaperSurfaceRole, theme_spacing};

use super::{CHANNEL_LIST_RADIUS, ChatView};
use crate::components::button;
use crate::components::explore::explore_spaces::{ExploreSpaces, explore_page_entity};
use crate::components::paper::{self, paper};
use crate::components::quick_switcher::quick_switcher_button::quick_switcher_button;

const SIDEBAR_PADDING: f32 = 1.75;
const SIDEBAR_SPACING: f32 = 1.25;
const CONTENT_ELEVATION_EMBOSSED: i8 = 3;

pub(super) type ExplorePage = (ExploreTab, Entity<ExploreSpaces>);

impl ChatView {
    pub(super) fn apply_explore_route(&mut self, route: &AppRoute, cx: &mut Context<Self>) {
        let AppRoute::Explore(tab) = route else {
            self.explore_page = None;
            return;
        };
        if self
            .explore_page
            .as_ref()
            .is_some_and(|(current, _page)| current == tab)
        {
            return;
        }
        let page = explore_page_entity(
            cx.weak_entity(),
            self.rest.clone(),
            self.state.clone(),
            *tab == ExploreTab::Featured,
            cx,
        );
        self.explore_page = Some((*tab, page));
    }

    pub(super) fn explore_active(&self) -> bool {
        self.explore_page.is_some()
    }

    pub(crate) fn finish_discovery_join(&mut self, space_id: String, cx: &mut Context<Self>) {
        self.pending_join = Some((space_id, None));
        cx.notify();
    }

    pub(super) fn explore_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let active_tab = self.explore_page.as_ref().map(|(tab, _page)| *tab);
        let items = [
            (
                "explore-all",
                t("space:explore.sidebar.all"),
                IconName::Compass,
                ExploreTab::All,
            ),
            (
                "explore-featured",
                t("space:explore.sidebar.featured"),
                IconName::Star,
                ExploreTab::Featured,
            ),
        ];
        let buttons: Vec<AnyElement> = items
            .into_iter()
            .map(|(id, label, icon, tab)| {
                Button::new(
                    id,
                    label,
                    ButtonProps {
                        full_width: true,
                        horizontal_align: HorizontalAlign::Left,
                        variant: if active_tab == Some(tab) {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        ..button::default_props()
                    },
                )
                .start_decorator(Icon::new(icon).weight(Weight::Fill))
                .on_click(cx.listener(move |chat, _event, window, cx| {
                    chat.navigate(AppRoute::Explore(tab), window, cx);
                }))
                .into_any_element()
            })
            .collect();
        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .relative()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .rounded_tl(px(CHANNEL_LIST_RADIUS))
        .border_b_0()
        .child(
            div()
                .flex()
                .flex_col()
                .p(theme_spacing(SIDEBAR_PADDING))
                .gap(theme_spacing(SIDEBAR_SPACING))
                .child(quick_switcher_button(
                    cx.listener(|chat, _event, window, cx| {
                        chat.toggle_quick_switcher(window, cx);
                    }),
                    cx,
                ))
                .children(buttons),
        )
        .into_any_element()
    }

    pub(super) fn explore_content(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_tab, page) = self.explore_page.as_ref()?;
        Some(
            paper(
                PaperProps {
                    elevation: paper::embossed(CONTENT_ELEVATION_EMBOSSED, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .border_l_0()
            .border_r_0()
            .border_b_0()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(page.clone())
            .into_any_element(),
        )
    }
}
