use std::rc::Rc;

use gpui::{AnyElement, App, Div, Window, div, prelude::*, px};
use mutualzz_client::space_flags::can_space_use_vanity;
use mutualzz_client::staff::{DATE_TIME_FORMAT, StaffSpace, format_staff_date};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::space::coded_link_preview::group_thousands;
use crate::components::staff::{muted_text, section_title};

const CONTENT_MAX_WIDTH: f32 = 480.0;

pub type OpenStaffUser = Rc<dyn Fn(String, &mut Window, &mut App)>;

fn detail_row(label: String, value: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .child(muted_text(label, cx))
        .child(value)
}

fn detail_value(value: String) -> Div {
    div().typography(TypographyLevel::BodySm).child(value)
}

fn vanity_label(entry: &StaffSpace) -> String {
    let Some(path) = entry.vanity_path() else {
        return t("staff:space.info.none");
    };
    if can_space_use_vanity(entry.space.flag_bits()) {
        path
    } else {
        t_args("staff:space.info.vanityInactive", &[("url", &path)])
    }
}

pub fn staff_space_info_section(
    entry: &StaffSpace,
    open_user: OpenStaffUser,
    cx: &App,
) -> AnyElement {
    let space = &entry.space;
    let owner = space.owner_id.clone().map(|owner_id| {
        Button::new(
            "staff-space-owner",
            entry.owner_name().unwrap_or_default().to_owned(),
            ButtonProps {
                size: SizeValue::Size(Size::Sm),
                variant: Variant::Soft,
                ..crate::components::button::default_props()
            },
        )
        .on_click(move |_event, window, cx| open_user(owner_id.clone(), window, cx))
    });
    let created = entry
        .created_at
        .as_deref()
        .map(|date| format_staff_date(date, DATE_TIME_FORMAT))
        .unwrap_or_default();
    let description = space
        .description
        .clone()
        .filter(|description| !description.is_empty())
        .unwrap_or_else(|| t("staff:space.info.none"));

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .max_w(px(CONTENT_MAX_WIDTH))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(section_title(t("staff:space.info.details")))
                .child(detail_row(
                    t("staff:space.info.spaceId"),
                    detail_value(space.id.clone()),
                    cx,
                ))
                .children(owner.map(|owner| detail_row(t("staff:space.info.owner"), owner, cx)))
                .child(detail_row(
                    t("staff:space.info.members"),
                    detail_value(group_thousands(entry.member_count.max(0) as u64)),
                    cx,
                ))
                .child(detail_row(
                    t("staff:user.info.created"),
                    detail_value(created),
                    cx,
                ))
                .child(detail_row(
                    t("space:vanity.title"),
                    detail_value(vanity_label(entry)),
                    cx,
                ))
                .child(detail_row(
                    t("staff:space.info.lockedDown"),
                    detail_value(if space.is_in_lockdown() {
                        t("staff:user.info.yes")
                    } else {
                        t("staff:user.info.no")
                    }),
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(section_title(t("staff:space.info.description")))
                .child(detail_value(description)),
        )
        .into_any_element()
}
