mod index;
mod report_id;

use std::rc::Rc;

use gpui::{App, Div, SharedString, Window, div, prelude::*};
use mutualzz_client::staff::{report_lockdown_key, report_takedown_key};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing};

pub use index::StaffReports;
pub use report_id::StaffReportDetail;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportAction {
    Lockdown,
    Takedown,
    SetStatus(&'static str),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ReportActionState {
    pub updating_status: bool,
    pub taking_down: bool,
    pub locking_down: bool,
}

impl ReportActionState {
    fn busy(self) -> bool {
        self.updating_status || self.taking_down || self.locking_down
    }
}

pub type ReportActionHandler = Rc<dyn Fn(ReportAction, &mut Window, &mut App)>;

pub fn report_actions_row(
    id_prefix: &str,
    target_type: &str,
    state: ReportActionState,
    on_action: ReportActionHandler,
) -> Div {
    let busy = state.busy();
    let button =
        |name: &str, label: String, color: Color, variant: Variant, action: ReportAction| {
            let on_action = on_action.clone();
            Button::new(
                SharedString::from(format!("{id_prefix}-{name}")),
                label,
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: color.into(),
                    variant,
                    disabled: busy,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, window, cx| on_action(action, window, cx))
        };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(1.0))
        .when_some(report_lockdown_key(target_type), |row, key| {
            row.child(button(
                "lockdown",
                if state.locking_down {
                    t("staff:working")
                } else {
                    t(key)
                },
                Color::Warning,
                Variant::Solid,
                ReportAction::Lockdown,
            ))
        })
        .when(target_type != "user", |row| {
            row.child(button(
                "takedown",
                if state.taking_down {
                    t("staff:working")
                } else {
                    t(report_takedown_key(target_type))
                },
                Color::Danger,
                Variant::Solid,
                ReportAction::Takedown,
            ))
        })
        .child(button(
            "reviewed",
            t("staff:report.markReviewed"),
            Color::Success,
            Variant::Soft,
            ReportAction::SetStatus("reviewed"),
        ))
        .child(button(
            "actioned",
            t("staff:report.markActioned"),
            Color::Danger,
            Variant::Soft,
            ReportAction::SetStatus("actioned"),
        ))
        .child(button(
            "dismissed",
            t("staff:report.dismiss"),
            Color::Neutral,
            Variant::Soft,
            ReportAction::SetStatus("dismissed"),
        ))
}
