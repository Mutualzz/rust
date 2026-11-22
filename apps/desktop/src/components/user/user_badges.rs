use gpui::{AnyElement, ObjectFit, SharedString, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui_core::theme_spacing;

const BADGE_HOVER_TRANSITION: std::time::Duration = std::time::Duration::from_millis(150);
const BADGE_HOVER_LIFT: f32 = -1.0;
const BADGE_HOVER_SCALE: f32 = 1.1;

pub fn badge_label(badge: &str) -> String {
    t(&format!("common:badges.{badge}"))
}

pub fn user_badges(
    id_prefix: &str,
    user: &User,
    size: f32,
    rest: &RestClient,
) -> Option<AnyElement> {
    let badges = user.badges();
    if badges.is_empty() {
        return None;
    }
    let reduced_motion = mutualzz_ui::reduced_motion();
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .self_start()
            .gap(theme_spacing(0.75))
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
