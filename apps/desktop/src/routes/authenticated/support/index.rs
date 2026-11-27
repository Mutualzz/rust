use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, IntoElement, SharedString, WeakEntity, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::navigation::AppRoute;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Breakpoint, TypographyLevel, Variant, breakpoint_for_width, theme_spacing};

use super::{CARD_RADIUS, exit_support, navigate_support};
use crate::components::paper::{self, paper};
use crate::components::support::support_header::{SupportHeaderProps, support_header};
use crate::routes::authenticated::ChatView;

const SUPPORT_EMAIL: &str = "contact@mutualzz.com";
const PRIVACY_URL: &str = "https://mutualzz.com/privacy";
const TERMS_URL: &str = "https://mutualzz.com/tos";
const CARD_MAX_WIDTH: f32 = 760.0;
const CARD_PAGE_RADIUS: f32 = 16.0;
const CARD_SHADOW: usize = 2;
const QUICK_LINK_ICON_SIZE: f32 = 18.0;
const FAQ_KEYS: [&str; 4] = ["report", "appeal", "delete", "block"];
const QUICK_LINKS: [(&str, IconName); 3] = [
    ("report", IconName::ShieldWarning),
    ("appeals", IconName::Gavel),
    ("delete", IconName::Trash),
];

fn muted(text: impl Into<SharedString>, level: TypographyLevel, cx: &App) -> gpui::Div {
    div()
        .typography(level)
        .text_color(cx.theme().typography.colors.muted)
        .child(text.into())
}

fn section(title: String, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .w_full()
        .mt(theme_spacing(2.0))
        .child(div().typography(TypographyLevel::H6).child(title))
        .child(content)
        .into_any_element()
}

fn faq_card(key: &str, cx: &App) -> AnyElement {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(2.0))
    .flex_col()
    .gap(theme_spacing(0.75))
    .child(
        div()
            .typography(TypographyLevel::BodyMd)
            .font_weight(FontWeight::SEMIBOLD)
            .child(t(&format!("common:support.faqItems.{key}.q"))),
    )
    .child(muted(
        t(&format!("common:support.faqItems.{key}.a")),
        TypographyLevel::BodySm,
        cx,
    ))
    .into_any_element()
}

fn quick_link(key: &str, icon: IconName, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(theme_spacing(1.25))
        .child(Icon::new(icon).size(px(QUICK_LINK_ICON_SIZE)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t(&format!("common:support.quickLinkItems.{key}.label"))),
                )
                .child(muted(
                    t(&format!("common:support.quickLinkItems.{key}.hint")),
                    TypographyLevel::BodySm,
                    cx,
                )),
        )
        .into_any_element()
}

pub fn support_home(chat: WeakEntity<ChatView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let compact = breakpoint_for_width(f32::from(window.viewport_size().width)) == Breakpoint::Xs;
    let exit_chat = chat.clone();
    let header = support_header(
        SupportHeaderProps {
            title: t("settings:helpAndSupport").into(),
            icon: Some(IconName::Lifebuoy),
            back: None,
            on_exit: Some(Rc::new(move |window, cx| {
                exit_support(&exit_chat, window, cx)
            })),
        },
        window,
        cx,
    );
    let soft = || ButtonProps {
        variant: Variant::Soft,
        ..crate::components::button::default_props()
    };
    let tickets_chat = chat.clone();
    let contact_chat = chat;
    let actions = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(1.0))
        .child(
            Button::new(
                "support-my-tickets",
                t("common:support.myTickets"),
                crate::components::button::default_props(),
            )
            .start_decorator(Icon::new(IconName::ChatsCircle))
            .on_click(move |_event, window, cx| {
                navigate_support(
                    &tickets_chat,
                    AppRoute::SupportTickets { new: false },
                    window,
                    cx,
                )
            }),
        )
        .child(
            Button::new(
                "support-contact",
                t("common:support.contactSupport"),
                soft(),
            )
            .on_click(move |_event, window, cx| {
                navigate_support(
                    &contact_chat,
                    AppRoute::SupportTickets { new: true },
                    window,
                    cx,
                )
            }),
        )
        .child(
            Button::new("support-privacy", t("common:support.privacyPolicy"), soft())
                .on_click(|_event, _window, cx| cx.open_url(PRIVACY_URL)),
        )
        .child(
            Button::new("support-terms", t("common:support.termsOfService"), soft())
                .on_click(|_event, _window, cx| cx.open_url(TERMS_URL)),
        );
    let faq = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .children(FAQ_KEYS.iter().map(|key| faq_card(key, cx)))
        .into_any_element();
    let quick_links = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .children(
            QUICK_LINKS
                .iter()
                .map(|(key, icon)| quick_link(key, *icon, cx)),
        )
        .into_any_element();
    let contact = div()
        .typography(TypographyLevel::BodyMd)
        .child(t_args(
            "common:support.contactEmailLoggedIn",
            &[("email", &SUPPORT_EMAIL)],
        ))
        .into_any_element();
    let card = paper(paper::default_props(), cx)
        .w_full()
        .max_w(px(CARD_MAX_WIDTH))
        .rounded(px(CARD_PAGE_RADIUS))
        .shadow(cx.theme().shadow(CARD_SHADOW))
        .px(theme_spacing(if compact { 5.0 } else { 8.0 }))
        .py(theme_spacing(if compact { 7.0 } else { 12.0 }))
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .typography(TypographyLevel::H3)
                .child(t("settings:helpAndSupport")),
        )
        .child(muted(
            t("common:support.pageIntro"),
            TypographyLevel::BodyLg,
            cx,
        ))
        .child(actions)
        .child(section(t("common:support.faq"), faq))
        .child(section(t("common:support.quickLinks"), quick_links))
        .child(section(t("common:support.contactUs"), contact));
    div()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .id("support-home-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .min_h_full()
                        .py(theme_spacing(if compact { 4.0 } else { 8.0 }))
                        .child(card),
                ),
        )
        .into_any_element()
}
