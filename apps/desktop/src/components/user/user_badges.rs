use gpui::{AnyElement, App, ObjectFit, SharedString, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::{BadgeSettings, User};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{dynamic_elevation, theme_spacing, with_alpha};

const BADGE_HOVER_TRANSITION: std::time::Duration = std::time::Duration::from_millis(150);
const BADGE_HOVER_LIFT: f32 = -1.0;
const BADGE_HOVER_SCALE: f32 = 1.1;
const TRAY_PADDING_X: f32 = 6.0;
const TRAY_PADDING_Y: f32 = 4.0;
const TRAY_MARGIN_TOP: f32 = 4.0;
const TRAY_ELEVATION: u8 = 5;
const TRAY_ALPHA: u8 = 60;
const TRAY_BORDER_ALPHA: u8 = 15;

pub fn badge_label(badge: &str) -> String {
    t(&format!("common:badges.{badge}"))
}

pub fn user_badges(
    id_prefix: &str,
    user: &User,
    settings: Option<&BadgeSettings>,
    size: f32,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let badges = user.visible_badges(settings);
    if badges.is_empty() {
        return None;
    }
    let reduced_motion = mutualzz_ui::reduced_motion();
    let tray_background = with_alpha(
        dynamic_elevation(cx.theme().colors.surface.solid(), TRAY_ELEVATION),
        TRAY_ALPHA,
    );
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .self_start()
            .mt(px(TRAY_MARGIN_TOP))
            .px(px(TRAY_PADDING_X))
            .py(px(TRAY_PADDING_Y))
            .rounded_full()
            .bg(tray_background)
            .border_1()
            .border_color(with_alpha(cx.theme().colors.neutral, TRAY_BORDER_ALPHA))
            .gap(theme_spacing(1.5))
            .children(badges.into_iter().map(|badge| {
                mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("{id_prefix}-badge-{}-{badge}", user.id)),
                    crate::components::tooltip::props(badge_label(badge)),
                )
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "{id_prefix}-badge-icon-{}-{badge}",
                            user.id
                        )))
                        .flex()
                        .when(!reduced_motion, |icon| {
                            icon.transition_properties(
                                &[gpui::TransitionProperty::Transform],
                                BADGE_HOVER_TRANSITION,
                                gpui::css_ease,
                            )
                            .hover(|style| {
                                style
                                    .translate(px(0.0), px(BADGE_HOVER_LIFT))
                                    .scale(BADGE_HOVER_SCALE)
                            })
                        })
                        .child(
                            img(rest.badge_url(badge))
                                .size(px(size))
                                .object_fit(ObjectFit::Contain),
                        ),
                )
            }))
            .into_any_element(),
    )
}
