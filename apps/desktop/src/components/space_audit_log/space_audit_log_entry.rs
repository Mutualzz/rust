use gpui::{
    AnyElement, App, ClickEvent, FontWeight, HighlightStyle, SharedString, StrikethroughStyle,
    StyledText, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::date_format::format_date;
use mutualzz_client::recent_activity::relative_time_from_now;
use mutualzz_client::space_audit_log::{
    AuditChangeDisplay, AuditNames, AuditTone, SpaceAuditLogEntry, audit_category, audit_tone,
    bridge_change_text, is_automod_actor, sentence_text, visible_changes,
};
use mutualzz_i18n::{rich_segments, t, t_args};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper;
use crate::components::staff::shadowless_paper;
use crate::components::tooltip;
use crate::components::user::user_avatar::user_avatar;

const CARD_RADIUS: f32 = 10.0;
const AVATAR_SIZE: f32 = 28.0;
const ICON_SIZE: f32 = 16.0;
const AUTOMOD_ICON_SIZE: f32 = 20.0;
const CARET_OPACITY: f32 = 0.6;
const CHANGES_INDENT: f32 = 5.25;
const DATE_FORMAT: &str = "MMM D, YYYY h:mm A";

fn category_icon(action: &str) -> IconName {
    if matches!(action, "member.ban" | "member.unban") {
        return IconName::Gavel;
    }
    match audit_category(action) {
        "channel" => IconName::Hash,
        "thread" => IconName::ChatsCircle,
        "role" => IconName::Shield,
        "member" => IconName::User,
        "invite" => IconName::PaperPlaneTilt,
        "expression" => IconName::Smiley,
        "message" => IconName::ChatText,
        "theme" => IconName::Palette,
        "bridge" => IconName::Cube,
        "automod" => IconName::Robot,
        _ => IconName::GearSix,
    }
}

fn sentence_element(text: &str) -> StyledText {
    let mut plain = String::new();
    let mut highlights = Vec::new();
    for segment in rich_segments(text) {
        let start = plain.len();
        plain.push_str(&segment.text);
        if segment.tag.as_deref() == Some("bold") {
            highlights.push((
                start..plain.len(),
                HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..HighlightStyle::default()
                },
            ));
        }
    }
    StyledText::new(plain).with_highlights(highlights)
}

fn diff_element(old: Option<String>, new: Option<String>) -> StyledText {
    let mut text = String::new();
    let mut highlights = Vec::new();
    if let Some(old) = &old {
        text.push_str(old);
        if new.is_some() {
            highlights.push((
                0..text.len(),
                HighlightStyle {
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.0),
                        color: None,
                    }),
                    ..HighlightStyle::default()
                },
            ));
            text.push_str(" → ");
        }
    }
    if let Some(new) = &new {
        text.push_str(new);
    }
    StyledText::new(text).with_highlights(highlights)
}

fn change_row(label: String, display: AuditChangeDisplay, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let muted_line = |content: AnyElement| {
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(content)
            .into_any_element()
    };
    let lines: Vec<AnyElement> = match display {
        AuditChangeDisplay::Summary(text) => vec![muted_line(text.into_any_element())],
        AuditChangeDisplay::Diff { old, new } => {
            vec![muted_line(diff_element(old, new).into_any_element())]
        }
        AuditChangeDisplay::Permissions { added, removed } => {
            let mut lines = Vec::new();
            if !added.is_empty() {
                lines.push(muted_line(
                    format!("{}: {}", t("space:auditLog.added"), added.join(", "))
                        .into_any_element(),
                ));
            }
            if !removed.is_empty() {
                lines.push(muted_line(
                    format!("{}: {}", t("space:auditLog.removed"), removed.join(", "))
                        .into_any_element(),
                ));
            }
            lines
        }
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.25))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
        .children(lines)
        .into_any_element()
}

fn created_at_millis(created_at: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(created_at)
        .ok()
        .map(|instant| instant.timestamp_millis())
}

fn exact_date(created_at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(created_at)
        .map(|instant| format_date(DATE_FORMAT, &instant.with_timezone(&chrono::Local)))
        .unwrap_or_else(|_| created_at.to_owned())
}

pub struct EntryProps<'a> {
    pub entry: &'a SpaceAuditLogEntry,
    pub names: &'a AuditNames<'a>,
    pub rest: &'a RestClient,
    pub expanded: bool,
    pub now_ms: i64,
}

pub fn space_audit_log_entry(
    props: EntryProps,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let EntryProps {
        entry,
        names,
        rest,
        expanded,
        now_ms,
    } = props;
    let theme = cx.theme();
    let muted = theme.typography.colors.muted;
    let tone_color = match audit_tone(&entry.action) {
        AuditTone::Success => theme.colors.success,
        AuditTone::Danger => theme.colors.danger,
        AuditTone::Neutral => muted,
    };
    let changes = visible_changes(entry, names);
    let can_expand = !changes.is_empty();
    let actor = entry
        .actor_id
        .as_deref()
        .and_then(|actor_id| names.users.get(actor_id));
    let relative = created_at_millis(&entry.created_at)
        .map(|millis| relative_time_from_now(millis, now_ms))
        .unwrap_or_default();
    let entry_id = entry.id.clone();

    let caret = can_expand.then(|| {
        Tooltip::new(
            SharedString::from(format!("space-audit-log-caret-{entry_id}")),
            tooltip::props(if expanded {
                t("space:auditLog.hideChanges")
            } else {
                t("space:auditLog.showChanges")
            }),
        )
        .child(
            div().opacity(CARET_OPACITY).child(
                Icon::new(if expanded {
                    IconName::CaretUp
                } else {
                    IconName::CaretDown
                })
                .size(px(ICON_SIZE)),
            ),
        )
    });

    let header = div()
        .id(SharedString::from(format!(
            "space-audit-log-entry-{entry_id}"
        )))
        .flex()
        .flex_row()
        .gap(theme_spacing(1.25))
        .items_start()
        .when(can_expand, |row| row.cursor_pointer().on_click(on_toggle))
        .child(if is_automod_actor(entry) {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(AVATAR_SIZE))
                .child(
                    mutualzz_ui::icon_slot(
                        AUTOMOD_ICON_SIZE,
                        Icon::new(IconName::Robot).weight(Weight::Fill),
                    )
                    .text_color(cx.theme().typography.colors.accent),
                )
                .into_any_element()
        } else {
            user_avatar(actor, rest, AVATAR_SIZE, false, cx).into_any_element()
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(sentence_element(&sentence_text(entry, names))),
                )
                .when_some(bridge_change_text(entry), |column, text| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(text),
                    )
                })
                .when_some(entry.reason.clone(), |column, reason| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t_args("space:auditLog.reason", &[("reason", &reason)])),
                    )
                })
                .child(
                    div().flex().child(
                        Tooltip::new(
                            SharedString::from(format!("space-audit-log-time-{entry_id}")),
                            tooltip::props(exact_date(&entry.created_at)),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(relative),
                        ),
                    ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.75))
                .child(
                    Icon::new(category_icon(&entry.action))
                        .weight(Weight::Fill)
                        .size(px(ICON_SIZE))
                        .text_color(tone_color),
                )
                .children(caret),
        );

    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Soft,
            elevation: paper::embossed(1, 0),
            ..PaperProps::default()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(1.5))
    .flex_col()
    .gap(theme_spacing(1.25))
    .child(header)
    .when(expanded && can_expand, |card| {
        card.child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .pl(theme_spacing(CHANGES_INDENT))
                .children(
                    changes
                        .into_iter()
                        .map(|(label, display)| change_row(label, display, cx))
                        .collect::<Vec<_>>(),
                ),
        )
    })
    .into_any_element()
}
