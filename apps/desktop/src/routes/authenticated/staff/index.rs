use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::staff::StaffPage;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, PaperProps, PaperVariant};
use mutualzz_ui_core::{Color, Variant, breakpoint_for_width, theme_spacing};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::staff::lookup::staff_space_lookup::StaffSpaceLookup;
use crate::components::staff::lookup::staff_user_lookup::StaffUserLookup;
use crate::components::staff::shadowless_paper;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_header_icon, staff_panel_header,
};
use crate::routes::authenticated::ChatView;

const CONTENT_MAX_WIDTH: f32 = 520.0;
const TOGGLE_RADIUS: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffLookupType {
    Users,
    Spaces,
}

impl StaffLookupType {
    const ALL: [StaffLookupType; 2] = [StaffLookupType::Users, StaffLookupType::Spaces];

    fn id(self) -> &'static str {
        match self {
            StaffLookupType::Users => "staff-lookup-users",
            StaffLookupType::Spaces => "staff-lookup-spaces",
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            StaffLookupType::Users => "staff:nav.users",
            StaffLookupType::Spaces => "staff:nav.spaces",
        }
    }

    fn icon(self) -> IconName {
        match self {
            StaffLookupType::Users => IconName::User,
            StaffLookupType::Spaces => IconName::Planet,
        }
    }

    fn page(self) -> StaffPage {
        match self {
            StaffLookupType::Users => StaffPage::Home,
            StaffLookupType::Spaces => StaffPage::SpaceLookup,
        }
    }
}

pub struct StaffHome {
    chat: WeakEntity<ChatView>,
    lookup_type: StaffLookupType,
    users: Entity<StaffUserLookup>,
    spaces: Entity<StaffSpaceLookup>,
}

impl StaffHome {
    pub fn new(
        chat: WeakEntity<ChatView>,
        rest: RestClient,
        lookup_type: StaffLookupType,
        cx: &mut Context<Self>,
    ) -> Self {
        let users = {
            let chat = chat.clone();
            let rest = rest.clone();
            cx.new(|cx| StaffUserLookup::new(chat, rest, cx))
        };
        let spaces = {
            let chat = chat.clone();
            cx.new(|cx| StaffSpaceLookup::new(chat, rest, cx))
        };
        let home = Self {
            chat,
            lookup_type,
            users,
            spaces,
        };
        home.ensure_results(cx);
        home
    }

    pub fn set_type(&mut self, lookup_type: StaffLookupType, cx: &mut Context<Self>) {
        if self.lookup_type == lookup_type {
            return;
        }
        self.lookup_type = lookup_type;
        self.ensure_results(cx);
        cx.notify();
    }

    fn ensure_results(&self, cx: &mut Context<Self>) {
        match self.lookup_type {
            StaffLookupType::Users => self.users.update(cx, |lookup, cx| lookup.ensure_search(cx)),
            StaffLookupType::Spaces => self
                .spaces
                .update(cx, |lookup, cx| lookup.ensure_spaces(cx)),
        }
    }
}

impl Render for StaffHome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:nav.lookup").into(),
                icon: Some(staff_header_icon(
                    IconName::MagnifyingGlass,
                    Weight::Bold,
                    cx,
                )),
                ..StaffPanelHeaderProps::default()
            },
            window,
            cx,
        );
        let toggles = StaffLookupType::ALL.map(|lookup_type| {
            let active = lookup_type == self.lookup_type;
            let chat = self.chat.clone();
            Button::new(
                lookup_type.id(),
                t(lookup_type.label_key()),
                ButtonProps {
                    expand: true,
                    variant: if active {
                        Variant::Solid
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
            .start_decorator(Icon::new(lookup_type.icon()).weight(if active {
                Weight::Fill
            } else {
                Weight::Regular
            }))
            .on_click(move |_event, window, cx| {
                navigate_staff(&chat, lookup_type.page(), window, cx);
            })
        });
        let toggle = shadowless_paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..PaperProps::default()
            },
            cx,
        )
        .flex_row()
        .rounded(px(TOGGLE_RADIUS))
        .p(theme_spacing(1.0))
        .gap(theme_spacing(1.0))
        .children(toggles);
        let lookup: AnyElement = match self.lookup_type {
            StaffLookupType::Users => self.users.clone().into_any_element(),
            StaffLookupType::Spaces => self.spaces.clone().into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-home-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(1.5))
                            .w_full()
                            .max_w(px(CONTENT_MAX_WIDTH))
                            .child(toggle)
                            .child(lookup),
                    ),
            )
    }
}
