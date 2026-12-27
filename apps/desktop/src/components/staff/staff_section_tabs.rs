use std::rc::Rc;

use gpui::{App, Div, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::staff::StaffSection;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant, theme_spacing};

pub type StaffSectionHandler = Rc<dyn Fn(StaffSection, &mut Window, &mut App)>;

fn section_icon(section: StaffSection) -> IconName {
    match section {
        StaffSection::Info => IconName::Info,
        StaffSection::Flags => IconName::Shield,
        StaffSection::Actions => IconName::Gear,
        StaffSection::Sessions => IconName::Devices,
        StaffSection::Notes => IconName::NotePencil,
        StaffSection::Reports => IconName::Warning,
        StaffSection::Audit => IconName::ClockCounterClockwise,
        StaffSection::SpaceLog => IconName::ClipboardText,
    }
}

pub fn staff_section_tabs(
    sections: &[StaffSection],
    active_section: StaffSection,
    on_section_change: StaffSectionHandler,
) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(1.0))
        .children(sections.iter().map(|section| {
            let section = *section;
            let active = section == active_section;
            let on_section_change = on_section_change.clone();
            Button::new(
                SharedString::from(format!("staff-section-{}", section.title_key())),
                t(section.title_key()),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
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
                    ..crate::components::button::default_props()
                },
            )
            .start_decorator(Icon::new(section_icon(section)).weight(if active {
                Weight::Fill
            } else {
                Weight::Regular
            }))
            .on_click(move |_event, window, cx| on_section_change(section, window, cx))
        }))
}
