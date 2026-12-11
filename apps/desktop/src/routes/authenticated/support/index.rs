use gpui::{AnyElement, App, FontWeight, WeakEntity, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::navigation::AppRoute;
use mutualzz_client::support::{TicketPages, merge_ticket_pages, pending_ticket};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::{exit_action, navigate_action, tickets_key, user_ticket_row};
use crate::components::support::support_faq::support_faq;
use crate::components::support::support_layout::{SupportLayoutProps, support_layout};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const SUPPORT_EMAIL: &str = "contact@mutualzz.com";
const PRIVACY_URL: &str = "https://mutualzz.com/privacy";
const TERMS_URL: &str = "https://mutualzz.com/tos";
const MAX_WIDTH: f32 = 760.0;
const PAGE_GAP: f32 = 8.0;
const PADDING_TOP: f32 = 9.0;
const PADDING_X: f32 = 7.0;
const PADDING_BOTTOM: f32 = 6.0;
const HERO_GAP: f32 = 3.0;
const INTRO_MAX_WIDTH: f32 = 460.0;
const ACTIONS_GAP: f32 = 2.5;
const ACTIONS_MARGIN: f32 = 2.0;
const SECTION_GAP: f32 = 3.0;
const PENDING_RADIUS: f32 = 12.0;
const PENDING_ALPHA: f32 = 0.06;
const FOOTER_GAP: f32 = 1.5;

fn section(title: String, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .gap(theme_spacing(SECTION_GAP))
        .child(
            div()
                .typography(TypographyLevel::TitleMd)
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .child(content)
        .into_any_element()
}

fn legal_button(id: &'static str, label_key: &str, url: &'static str) -> Button {
    Button::new(
        id,
        t(label_key),
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: Variant::Plain,
            color: Color::Neutral.into(),
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, cx| cx.open_url(url))
}

fn hero(chat: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let new_ticket = navigate_action(chat, AppRoute::SupportNewTicket);
    let my_tickets = navigate_action(chat, AppRoute::SupportTickets);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .w_full()
        .gap(theme_spacing(HERO_GAP))
        .child(
            div()
                .typography(TypographyLevel::H3)
                .text_center()
                .child(t("common:support.pageTitle")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(cx.theme().typography.colors.secondary)
                .text_center()
                .max_w(px(INTRO_MAX_WIDTH))
                .child(t("common:support.pageIntro")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_center()
                .gap(theme_spacing(ACTIONS_GAP))
                .mt(theme_spacing(ACTIONS_MARGIN))
                .child(
                    Button::new(
                        "support-home-new-ticket",
                        t("common:support.newTicket"),
                        ButtonProps::default(),
                    )
                    .start_decorator(Icon::new(IconName::Plus).weight(Weight::Bold))
                    .on_click(move |_event, window, cx| new_ticket(window, cx)),
                )
                .child(
                    Button::new(
                        "support-home-my-tickets",
                        t("common:support.myTickets"),
                        ButtonProps {
                            variant: Variant::Soft,
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ChatsCircle))
                    .on_click(move |_event, window, cx| my_tickets(window, cx)),
                ),
        )
        .into_any_element()
}

fn footer(cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .w_full()
        .gap(theme_spacing(FOOTER_GAP))
        .mt_auto()
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(cx.theme().typography.colors.muted)
                .text_center()
                .child(t_args(
                    "common:support.contactEmailLoggedIn",
                    &[("email", &SUPPORT_EMAIL)],
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_center()
                .child(legal_button(
                    "support-privacy",
                    "common:support.privacyPolicy",
                    PRIVACY_URL,
                ))
                .child(legal_button(
                    "support-terms",
                    "common:support.termsOfService",
                    TERMS_URL,
                )),
        )
        .into_any_element()
}

pub(super) fn support_home(
    chat: &WeakEntity<ChatView>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let tickets = query_client::data::<TicketPages>(&tickets_key(), cx)
        .map(merge_ticket_pages)
        .unwrap_or_default();
    let pending = pending_ticket(&tickets).map(|ticket| {
        section(
            t("common:support.yourOpenTicket"),
            div()
                .w_full()
                .rounded(px(PENDING_RADIUS))
                .bg(cx.theme().typography.colors.primary.opacity(PENDING_ALPHA))
                .child(user_ticket_row(ticket, false, chat, cx))
                .into_any_element(),
        )
    });
    let faq = support_faq(window, cx);
    let content = div()
        .id("support-home-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .min_h_full()
                .gap(theme_spacing(PAGE_GAP))
                .pt(theme_spacing(PADDING_TOP))
                .px(theme_spacing(PADDING_X))
                .pb(theme_spacing(PADDING_BOTTOM))
                .child(hero(chat, cx))
                .children(pending)
                .child(section(t("common:support.faq"), faq))
                .child(footer(cx)),
        )
        .into_any_element();
    support_layout(
        SupportLayoutProps {
            title: t("settings:helpAndSupport").into(),
            max_width: MAX_WIDTH,
            on_back: None,
            on_exit: exit_action(chat),
        },
        content,
        cx,
    )
}
