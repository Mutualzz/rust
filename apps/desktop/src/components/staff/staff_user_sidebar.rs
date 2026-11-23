use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::staff::{StaffSection, StaffUser, user_display_name};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, DividerColor, DividerProps,
    HorizontalAlign, IconButton, IconButtonProps, PaperProps, StyledTypography, divider,
};
use mutualzz_ui_core::{
    Color, Orientation, Size, SizeValue, TypographyColor, TypographyLevel, Variant, theme_spacing,
};

use super::staff_panel_header::StaffBackHandler;
use crate::components::icon_button;
use crate::components::paper::{self, paper};

const SIDEBAR_WIDTH: f32 = 220.0;
const AVATAR_SIZE: f32 = 64.0;
const DIVIDER_OPACITY: f32 = 0.25;
const NAV_SPACING: f32 = 5.0;
const NAV_PADDING: f32 = 5.0;

pub type StaffSectionHandler = Rc<dyn Fn(StaffSection, &mut Window, &mut App)>;

pub struct StaffUserSidebarProps {
    pub user: StaffUser,
    pub avatar_url: String,
    pub section: StaffSection,
    pub on_section_change: StaffSectionHandler,
    pub on_back: StaffBackHandler,
}

fn section_icon(section: StaffSection) -> IconName {
    match section {
        StaffSection::Info => IconName::User,
        StaffSection::Flags => IconName::Shield,
        StaffSection::Actions => IconName::Gear,
        StaffSection::Sessions => IconName::Devices,
        StaffSection::Notes => IconName::NotePencil,
        StaffSection::Audit => IconName::ClockCounterClockwise,
    }
}

pub fn staff_user_sidebar(props: StaffUserSidebarProps, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let on_back = props.on_back.clone();
    let nav = StaffSection::ALL.into_iter().fold(
        ButtonGroup::new(ButtonGroupProps {
            orientation: Orientation::Vertical,
            spacing: NAV_SPACING,
            variant: Variant::Plain,
            color: Color::Info.into(),
            ..ButtonGroupProps::default()
        }),
        |group, section| {
            let active = props.section == section;
            let on_section_change = props.on_section_change.clone();
            group.item(
                Button::new(
                    SharedString::from(format!("staff-user-section-{}", section.title_key())),
                    t(section.title_key()),
                    ButtonProps {
                        variant: if active {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        padding: Some(px(NAV_PADDING)),
                        horizontal_align: HorizontalAlign::Left,
                        disabled: active,
                        ..crate::components::button::default_props()
                    },
                )
                .start_decorator(Icon::new(section_icon(section)).weight(Weight::Fill))
                .on_click(move |_event, window, cx| on_section_change(section, window, cx)),
            )
        },
    );

    paper(
        PaperProps {
            elevation: paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .w(px(SIDEBAR_WIDTH))
    .h_full()
    .border_t_0()
    .border_l_0()
    .border_b_0()
    .px(theme_spacing(2.0))
    .py(theme_spacing(2.0))
    .child(
        div()
            .flex()
            .flex_col()
            .h_full()
            .gap(theme_spacing(2.0))
            .child(
                div().flex().child(
                    IconButton::new(
                        "staff-user-sidebar-back",
                        Icon::new(IconName::ArrowLeft),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, window, cx| on_back(window, cx)),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .px(theme_spacing(1.0))
                    .child(
                        img(props.avatar_url)
                            .size(px(AVATAR_SIZE))
                            .rounded_full()
                            .flex_none(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(theme_spacing(0.1))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_center()
                                    .child(user_display_name(&props.user.user).to_owned()),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .text_center()
                                    .child(format!("@{}", props.user.user.username)),
                            ),
                    ),
            )
            .child(
                divider(
                    DividerProps {
                        line_color: DividerColor::Typography(TypographyColor::Muted),
                        ..DividerProps::default()
                    },
                    cx,
                )
                .opacity(DIVIDER_OPACITY),
            )
            .child(nav),
    )
    .into_any_element()
}
