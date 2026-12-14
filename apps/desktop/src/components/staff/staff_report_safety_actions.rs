use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::staff::{ReportContent, ReportMediaRemoval};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper;
use crate::components::staff::shadowless_paper;

const CARD_RADIUS: f32 = 8.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportSafetyAction {
    SetNsfw { nsfw: bool, locked: bool },
    RemoveMedia(ReportMediaRemoval),
}

pub type ReportSafetyHandler = Rc<dyn Fn(ReportSafetyAction, &mut Window, &mut App)>;

fn action_button(
    id: SharedString,
    label: String,
    color: Color,
    busy: bool,
    action: ReportSafetyAction,
    on_action: &ReportSafetyHandler,
) -> Button {
    let on_action = on_action.clone();
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: color.into(),
            variant: Variant::Soft,
            disabled: busy,
            ..crate::components::button::default_props()
        },
    )
    .on_click(move |_event, window, cx| on_action(action.clone(), window, cx))
}

fn media_row(label: String, detail: Option<String>, button: Button, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(theme_spacing(0.5))
                .min_w_0()
                .overflow_hidden()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .truncate()
                        .child(label),
                )
                .when_some(detail, |row, detail| {
                    row.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .flex_shrink_0()
                            .child(format!("· {detail}")),
                    )
                }),
        )
        .child(div().flex_shrink_0().child(button))
        .into_any_element()
}

pub fn staff_report_safety_actions(
    content: &ReportContent,
    busy: bool,
    on_action: ReportSafetyHandler,
    cx: &App,
) -> Option<AnyElement> {
    let nsfw_state = content.nsfw_state();
    let media = content.reported_media();
    let removable_attachments: Vec<_> = media
        .map(|media| {
            media
                .attachments
                .iter()
                .filter(|attachment| attachment.is_removable())
                .collect()
        })
        .unwrap_or_default();
    let removable_embeds: Vec<_> = media
        .map(|media| {
            media
                .embeds
                .iter()
                .enumerate()
                .filter(|(_index, embed)| embed.is_removable())
                .collect()
        })
        .unwrap_or_default();

    if nsfw_state.is_none() && removable_attachments.is_empty() && removable_embeds.is_empty() {
        return None;
    }

    let nsfw_row = nsfw_state.map(|state| {
        let target = t(state.target.label_key());
        let buttons = if state.nsfw {
            vec![
                action_button(
                    "staff-report-safety-lock".into(),
                    if state.locked {
                        t("staff:report.safety.unlock")
                    } else {
                        t("staff:report.safety.lock")
                    },
                    Color::Neutral,
                    busy,
                    ReportSafetyAction::SetNsfw {
                        nsfw: true,
                        locked: !state.locked,
                    },
                    &on_action,
                ),
                action_button(
                    "staff-report-safety-unmark".into(),
                    t("staff:report.safety.unmark"),
                    Color::Neutral,
                    busy,
                    ReportSafetyAction::SetNsfw {
                        nsfw: false,
                        locked: false,
                    },
                    &on_action,
                ),
            ]
        } else {
            vec![
                action_button(
                    "staff-report-safety-mark-lock".into(),
                    t("staff:report.safety.markAndLock"),
                    Color::Danger,
                    busy,
                    ReportSafetyAction::SetNsfw {
                        nsfw: true,
                        locked: true,
                    },
                    &on_action,
                ),
                action_button(
                    "staff-report-safety-mark".into(),
                    t("staff:report.safety.mark"),
                    Color::Neutral,
                    busy,
                    ReportSafetyAction::SetNsfw {
                        nsfw: true,
                        locked: false,
                    },
                    &on_action,
                ),
            ]
        };
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t_args(state.status_key(), &[("target", &target)])),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .children(buttons),
            )
    });

    let attachment_rows = removable_attachments.into_iter().map(|attachment| {
        media_row(
            attachment.filename.clone(),
            Some(attachment.content_type.clone()),
            action_button(
                SharedString::from(format!("staff-report-remove-file-{}", attachment.id)),
                t("staff:report.safety.removeFile"),
                Color::Danger,
                busy,
                ReportSafetyAction::RemoveMedia(ReportMediaRemoval::Attachment(
                    attachment.id.clone(),
                )),
                &on_action,
            ),
            cx,
        )
    });

    let embed_rows = removable_embeds.into_iter().map(|(index, embed)| {
        media_row(
            embed.label(),
            None,
            action_button(
                SharedString::from(format!("staff-report-remove-preview-{index}")),
                t("staff:report.safety.removePreview"),
                Color::Danger,
                busy,
                ReportSafetyAction::RemoveMedia(ReportMediaRemoval::Embed {
                    index,
                    url: embed.url.clone().unwrap_or_default(),
                }),
                &on_action,
            ),
            cx,
        )
    });

    Some(
        shadowless_paper(
            PaperProps {
                variant: PaperVariant::Outlined,
                ..paper::default_props()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(1.25))
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("staff:report.safety.title")),
        )
        .children(nsfw_row)
        .children(attachment_rows)
        .children(embed_rows)
        .into_any_element(),
    )
}
