use gpui::{AnyElement, App, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::discovery::SpaceDiscoveryRequirement;
use mutualzz_i18n::{t_args, t_count};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const ICON_SIZE: f32 = 18.0;

pub fn discovery_requirement_list(
    requirements: &[SpaceDiscoveryRequirement],
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let success = theme.colors.success;
    let danger = theme.colors.danger;
    let muted = theme.typography.colors.muted;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .children(requirements.iter().map(|requirement| {
            let (icon, color) = if requirement.met {
                (IconName::CheckCircle, success)
            } else {
                (IconName::XCircle, danger)
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .flex_none()
                        .text_color(color)
                        .child(Icon::new(icon).weight(Weight::Fill).size(px(ICON_SIZE))),
                )
                .child(div().typography(TypographyLevel::BodySm).child(t_count(
                    &requirement.label_key(),
                    requirement.required.unwrap_or_default() as i64,
                    &[],
                )))
                .children(requirement.progress().map(|(current, required)| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t_args(
                            "space:discovery.progress",
                            &[
                                ("current", &current.to_string()),
                                ("required", &required.to_string()),
                            ],
                        ))
                }))
        }))
        .into_any_element()
}
