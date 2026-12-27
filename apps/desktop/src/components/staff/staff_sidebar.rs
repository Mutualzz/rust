use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px, relative};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::staff::{StaffPage, StaffQueue, StaffQueueCounts, format_queue_count};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerColor, DividerProps, HorizontalAlign, PaperProps,
    PaperVariant, StyledTypography, Tooltip, TooltipPlacement, TooltipProps, divider,
};
use mutualzz_ui_core::{
    Breakpoint, Color, TypographyColor, TypographyLevel, Variant, breakpoint_for_width,
    theme_spacing,
};

use super::shadowless_paper;
use crate::components::paper::{self, paper};
use crate::fonts::monospace_font;

const SIDEBAR_WIDTH: f32 = 220.0;
const COLLAPSED_WIDTH: f32 = 60.0;
const TITLE_ICON_SIZE: f32 = 22.0;
const NAV_ICON_SIZE: f32 = 18.0;
const NAV_PADDING: f32 = 6.0;
const BADGE_SIZE: f32 = 18.0;
const DIVIDER_OPACITY: f32 = 0.25;

pub type StaffNavHandler = Rc<dyn Fn(StaffPage, &mut Window, &mut App)>;
pub type StaffExitHandler = Rc<dyn Fn(&mut Window, &mut App)>;

struct StaffNavItem {
    page: StaffPage,
    label_key: &'static str,
    icon: IconName,
    queue: Option<StaffQueue>,
    developer_only: bool,
}

struct StaffNavGroup {
    label_key: Option<&'static str>,
    items: Vec<StaffNavItem>,
}

pub struct StaffSidebarProps {
    pub page: StaffPage,
    pub counts: StaffQueueCounts,
    pub is_developer: bool,
    pub on_navigate: StaffNavHandler,
    pub on_exit: StaffExitHandler,
}

fn nav_item(page: StaffPage, label_key: &'static str, icon: IconName) -> StaffNavItem {
    StaffNavItem {
        page,
        label_key,
        icon,
        queue: None,
        developer_only: false,
    }
}

fn queue_item(
    page: StaffPage,
    label_key: &'static str,
    icon: IconName,
    queue: StaffQueue,
) -> StaffNavItem {
    StaffNavItem {
        queue: Some(queue),
        ..nav_item(page, label_key, icon)
    }
}

fn nav_groups() -> [StaffNavGroup; 4] {
    [
        StaffNavGroup {
            label_key: None,
            items: vec![nav_item(
                StaffPage::Home,
                "staff:nav.lookup",
                IconName::MagnifyingGlass,
            )],
        },
        StaffNavGroup {
            label_key: Some("staff:nav.groups.queues"),
            items: vec![
                queue_item(
                    StaffPage::Reports,
                    "staff:nav.reports",
                    IconName::Warning,
                    StaffQueue::Reports,
                ),
                queue_item(
                    StaffPage::ChildSafety,
                    "staff:nav.childSafety",
                    IconName::ShieldWarning,
                    StaffQueue::ChildSafety,
                ),
                queue_item(
                    StaffPage::SafetyReview,
                    "staff:nav.safetyReview",
                    IconName::ShieldCheck,
                    StaffQueue::SafetyReview,
                ),
                queue_item(
                    StaffPage::LinkSignals,
                    "staff:nav.linkSignals",
                    IconName::LinkBreak,
                    StaffQueue::LinkSignals,
                ),
                queue_item(
                    StaffPage::Appeals,
                    "staff:nav.appeals",
                    IconName::Gavel,
                    StaffQueue::Appeals,
                ),
                queue_item(
                    StaffPage::Support,
                    "staff:nav.support",
                    IconName::Lifebuoy,
                    StaffQueue::Support,
                ),
                queue_item(
                    StaffPage::Applications,
                    "staff:nav.applications",
                    IconName::Handshake,
                    StaffQueue::Applications,
                ),
                queue_item(
                    StaffPage::Discovery,
                    "staff:nav.discovery",
                    IconName::Compass,
                    StaffQueue::Discovery,
                ),
            ],
        },
        StaffNavGroup {
            label_key: Some("staff:nav.groups.logs"),
            items: vec![nav_item(
                StaffPage::Activity,
                "staff:nav.activity",
                IconName::ClockCounterClockwise,
            )],
        },
        StaffNavGroup {
            label_key: Some("staff:nav.groups.tools"),
            items: vec![
                StaffNavItem {
                    developer_only: true,
                    ..nav_item(
                        StaffPage::Changelogs,
                        "staff:nav.changelogs",
                        IconName::Newspaper,
                    )
                },
                StaffNavItem {
                    developer_only: true,
                    ..nav_item(StaffPage::Status, "staff:nav.status", IconName::Heartbeat)
                },
                nav_item(
                    StaffPage::Playground,
                    "staff:nav.playground",
                    IconName::Flask,
                ),
            ],
        },
    ]
}

fn is_active(item: &StaffPage, current: &StaffPage) -> bool {
    match item {
        StaffPage::Home => current.is_lookup(),
        StaffPage::Reports => matches!(current, StaffPage::Reports | StaffPage::Report(_)),
        StaffPage::ChildSafety => matches!(
            current,
            StaffPage::ChildSafety | StaffPage::ChildSafetyIncident(_)
        ),
        StaffPage::Support => {
            matches!(current, StaffPage::Support | StaffPage::SupportTicket(_))
        }
        _ => item == current,
    }
}

fn count_badge(count: u64, cx: &App) -> AnyElement {
    let props = PaperProps {
        variant: PaperVariant::Solid,
        color: Color::Danger.into(),
        ..PaperProps::default()
    };
    shadowless_paper(props, cx)
        .flex_none()
        .rounded_full()
        .justify_center()
        .items_center()
        .px(theme_spacing(1.25))
        .min_w(px(BADGE_SIZE))
        .h(px(BADGE_SIZE))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::BOLD)
                .child(format_queue_count(count)),
        )
        .into_any_element()
}

struct NavButtonProps {
    id: &'static str,
    icon: IconName,
    label: String,
    active: bool,
    collapsed: bool,
    count: u64,
    on_click: StaffExitHandler,
}

fn nav_button(props: NavButtonProps, cx: &App) -> AnyElement {
    let NavButtonProps {
        id,
        icon,
        label,
        active,
        collapsed,
        count,
        on_click,
    } = props;
    let accessible_label = if count > 0 {
        format!("{label} ({count})")
    } else {
        label.clone()
    };
    let level = TypographyLevel::BodySm.style();
    let nav_icon = Icon::new(icon).size(px(NAV_ICON_SIZE)).weight(if active {
        Weight::Fill
    } else {
        Weight::Regular
    });
    let badge = (count > 0).then(|| count_badge(count, cx));
    let (row_badge, corner_badge) = if collapsed {
        (None, badge)
    } else {
        (badge, None)
    };
    let content = div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_w_0()
        .gap(theme_spacing(1.5))
        .when(collapsed, |row| row.justify_center())
        .child(div().flex_none().child(nav_icon))
        .when(!collapsed, |row| {
            row.child(
                div()
                    .min_w_0()
                    .text_color(cx.theme().typography.colors.primary)
                    .text_size(px(level.font_size))
                    .line_height(relative(level.line_height))
                    .font_weight(if active {
                        FontWeight::BOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(label),
            )
        })
        .children(row_badge.map(|badge| div().ml_auto().flex_none().child(badge)));
    let button = Button::new(
        id,
        accessible_label.clone(),
        ButtonProps {
            full_width: true,
            variant: if active {
                Variant::Soft
            } else {
                Variant::Plain
            },
            color: if active {
                Color::Primary.into()
            } else {
                Color::Neutral.into()
            },
            horizontal_align: if collapsed {
                HorizontalAlign::Center
            } else {
                HorizontalAlign::Left
            },
            padding: Some(px(NAV_PADDING)),
            ..ButtonProps::default()
        },
    )
    .content(content)
    .on_click(move |_event, window, cx| on_click(window, cx));
    if !collapsed {
        return button.into_any_element();
    }
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            placement: TooltipPlacement::Right,
            ..crate::components::tooltip::props(accessible_label)
        },
    )
    .child(
        div()
            .relative()
            .w_full()
            .child(button)
            .children(corner_badge.map(|badge| div().absolute().top_0().right_0().child(badge))),
    )
    .into_any_element()
}

fn nav_id(page: &StaffPage) -> &'static str {
    match page {
        StaffPage::Reports => "staff-nav-reports",
        StaffPage::Appeals => "staff-nav-appeals",
        StaffPage::Support => "staff-nav-support",
        StaffPage::Applications => "staff-nav-applications",
        StaffPage::Activity => "staff-nav-activity",
        StaffPage::Changelogs => "staff-nav-changelogs",
        StaffPage::Status => "staff-nav-status",
        StaffPage::Playground => "staff-nav-playground",
        StaffPage::ChildSafety => "staff-nav-child-safety",
        StaffPage::SafetyReview => "staff-nav-safety-review",
        StaffPage::LinkSignals => "staff-nav-link-signals",
        StaffPage::Discovery => "staff-nav-discovery",
        _ => "staff-nav-lookup",
    }
}

pub fn staff_sidebar(props: StaffSidebarProps, window: &Window, cx: &App) -> AnyElement {
    let collapsed = breakpoint_for_width(f32::from(window.viewport_size().width)) < Breakpoint::Md;
    let muted = cx.theme().typography.colors.muted;
    let primary = cx.theme().typography.colors.primary;
    let groups: Vec<AnyElement> = nav_groups()
        .into_iter()
        .map(|group| {
            let header = group.label_key.map(|label_key| {
                if collapsed {
                    divider(
                        DividerProps {
                            line_color: DividerColor::Typography(TypographyColor::Muted),
                            ..DividerProps::default()
                        },
                        cx,
                    )
                    .opacity(DIVIDER_OPACITY)
                    .into_any_element()
                } else {
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .font_weight(FontWeight::BOLD)
                        .px(theme_spacing(1.5))
                        .child(t(label_key))
                        .into_any_element()
                }
            });
            let buttons: Vec<AnyElement> = group
                .items
                .into_iter()
                .filter(|item| !item.developer_only || props.is_developer)
                .map(|item| {
                    let on_navigate = props.on_navigate.clone();
                    let page = item.page.clone();
                    nav_button(
                        NavButtonProps {
                            id: nav_id(&item.page),
                            icon: item.icon,
                            label: t(item.label_key),
                            active: is_active(&item.page, &props.page),
                            collapsed,
                            count: item.queue.map_or(0, |queue| props.counts.get(queue)),
                            on_click: Rc::new(move |window, cx| {
                                on_navigate(page.clone(), window, cx)
                            }),
                        },
                        cx,
                    )
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .children(header)
                .children(buttons)
                .into_any_element()
        })
        .collect();

    paper(
        PaperProps {
            elevation: paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .id("staff-sidebar")
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .overflow_y_scroll()
    .flex_col()
    .flex_none()
    .w(px(if collapsed {
        COLLAPSED_WIDTH
    } else {
        SIDEBAR_WIDTH
    }))
    .h_full()
    .border_t_0()
    .border_l_0()
    .border_b_0()
    .px(theme_spacing(if collapsed { 1.0 } else { 2.0 }))
    .py(theme_spacing(3.0))
    .gap(theme_spacing(3.0))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .when(collapsed, |row| row.justify_center())
            .when(!collapsed, |row| row.px(theme_spacing(1.5)))
            .child(
                Icon::new(IconName::Shield)
                    .weight(Weight::Fill)
                    .size(px(TITLE_ICON_SIZE))
                    .color(primary),
            )
            .when(!collapsed, |row| {
                row.child(
                    div()
                        .typography(TypographyLevel::TitleSm)
                        .font_family(monospace_font())
                        .child(t("staff:title")),
                )
            }),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(theme_spacing(3.0))
            .children(groups),
    )
    .child(nav_button(
        NavButtonProps {
            id: "staff-nav-exit",
            icon: IconName::ArrowLeft,
            label: t("staff:exit"),
            active: false,
            collapsed,
            count: 0,
            on_click: props.on_exit,
        },
        cx,
    ))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_pages_keep_their_section_active() {
        assert!(is_active(
            &StaffPage::Home,
            &StaffPage::Space("1".to_owned())
        ));
        assert!(is_active(&StaffPage::Home, &StaffPage::SpaceLookup));
        assert!(is_active(
            &StaffPage::Reports,
            &StaffPage::Report("1".to_owned())
        ));
        assert!(is_active(
            &StaffPage::Support,
            &StaffPage::SupportTicket("1".to_owned())
        ));
        assert!(!is_active(&StaffPage::Home, &StaffPage::Reports));
    }
}
