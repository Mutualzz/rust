use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::changelogs::CHANGELOG_PLATFORM;
use mutualzz_client::{Changelog, RestClient};
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::changelog::changelog_detail::{ChangelogDetailProps, changelog_detail};
use crate::components::paper::{self, paper};

const CARD_MAX_WIDTH: f32 = 600.0;
const CARD_RADIUS: f32 = 20.0;
const CARD_ELEVATION: i8 = 3;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const BODY_MAX_HEIGHT: f32 = 360.0;
const BUTTON_MARGIN_TOP: f32 = 14.0;
const BUTTON_MIN_HEIGHT: f32 = 46.0;

pub type WhatsNewAck = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct WhatsNewModalProps<'modal> {
    pub changelog: &'modal Changelog,
    pub rest: &'modal RestClient,
    pub missed_count: u32,
    pub on_ack: WhatsNewAck,
    pub on_see_all: Option<WhatsNewAck>,
}

fn see_all_row(missed_count: u32, on_see_all: WhatsNewAck, cx: &App) -> AnyElement {
    let missed = (missed_count > 0).then(|| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(cx.theme().typography.colors.muted)
            .child(t_count(
                "common:whatsNew.missed",
                i64::from(missed_count),
                &[],
            ))
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .map(|row| {
            if missed_count > 0 {
                row.justify_between()
            } else {
                row.justify_end()
            }
        })
        .gap(theme_spacing(1.0))
        .mt(theme_spacing(1.5))
        .children(missed)
        .child(
            Button::new(
                "whats-new-see-all",
                t("common:whatsNew.seeAll"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    color: Color::Primary.into(),
                    ..crate::components::button::default_props()
                },
            )
            .end_decorator(Icon::new(IconName::ArrowRight))
            .on_click(move |_event, window, cx| on_see_all(window, cx)),
        )
        .into_any_element()
}

pub fn whats_new_modal(props: WhatsNewModalProps, window: &mut Window, cx: &mut App) -> AnyElement {
    let WhatsNewModalProps {
        changelog,
        rest,
        missed_count,
        on_ack,
        on_see_all,
    } = props;
    let see_all = on_see_all.map(|on_see_all| see_all_row(missed_count, on_see_all, cx));
    let footer = div()
        .flex()
        .flex_col()
        .children(see_all)
        .child(
            div()
                .mt(px(BUTTON_MARGIN_TOP))
                .min_h(px(BUTTON_MIN_HEIGHT))
                .flex()
                .flex_col()
                .child(
                    Button::new(
                        "whats-new-ack",
                        t("common:gotIt"),
                        ButtonProps {
                            variant: Variant::Solid,
                            color: Color::Primary.into(),
                            expand: true,
                            size: SizeValue::Size(Size::Lg),
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, window, cx| on_ack(window, cx)),
                ),
        )
        .into_any_element();
    let detail = changelog_detail(
        ChangelogDetailProps {
            changelog,
            rest,
            badge_label: Some(t("common:whatsNew.title")),
            platforms: &[CHANGELOG_PLATFORM],
            body_max_height: Some(BODY_MAX_HEIGHT),
            footer: Some(footer),
        },
        window,
        cx,
    );
    paper(
        PaperProps {
            color: ColorValue::Theme(Color::Neutral),
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .max_w(px(CARD_MAX_WIDTH))
    .rounded(px(CARD_RADIUS))
    .overflow_hidden()
    .child(detail)
    .into_any_element()
}
