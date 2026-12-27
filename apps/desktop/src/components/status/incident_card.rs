use gpui::{AnyElement, App, FontWeight, div, prelude::*};
use mutualzz_client::status::{
    Incident, StatusMonitor, format_window_time, incident_tone, monitor_display_name,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, DividerProps, StyledTypography, divider};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::{accent_card, tone_color};

pub fn incident_card(
    incident: &Incident,
    monitors: &[StatusMonitor],
    trailing: Option<AnyElement>,
    footer: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let color = tone_color(incident_tone(incident), cx);
    let muted = cx.theme().typography.colors.muted;
    let affected_names: Vec<String> = incident
        .monitor_ids
        .iter()
        .map(|monitor_id| monitor_display_name(monitor_id, monitors))
        .collect();
    let mut summary = t(incident.impact.label_key());
    if !affected_names.is_empty() {
        summary.push_str(" · ");
        summary.push_str(&t_args(
            "common:statusPage.affects",
            &[("services", &affected_names.join(", "))],
        ));
    }
    let updates = incident
        .updates
        .iter()
        .enumerate()
        .flat_map(|(index, update)| {
            let separator = (index > 0).then(|| divider(DividerProps::default(), cx));
            let entry = div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .gap(theme_spacing(1.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::BOLD)
                                .when(index == 0, |label| label.text_color(color))
                                .child(t(update.status.label_key())),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(format_window_time(update.created_at)),
                        ),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(update.body.clone()),
                );
            separator
                .map(IntoElement::into_any_element)
                .into_iter()
                .chain(std::iter::once(entry.into_any_element()))
        });
    accent_card(color, cx)
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::BOLD)
                                .child(incident.title.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .child(summary),
                        ),
                )
                .children(trailing),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.5))
                .children(updates),
        )
        .children(footer)
        .into_any_element()
}
