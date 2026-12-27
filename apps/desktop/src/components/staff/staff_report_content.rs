use gpui::{AnyElement, App, Div, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::format_custom_font_id_ref;
use mutualzz_client::staff::{
    DATE_TIME_FORMAT, ReportContent, ReportedMessage, format_staff_date, user_display_name,
};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper;
use crate::components::space::space_icon::space_icon;
use crate::components::staff::shadowless_paper;
use crate::components::theme_list::{ThemeRow, theme_row};
use crate::components::user::user_avatar::user_avatar;
use crate::stores::{font_store, theme_store};

const CONTEXT_DATE_FORMAT: &str = "MMM D, h:mm A";
const CONTEXT_AVATAR_SIZE: f32 = 20.0;
const AUTHOR_AVATAR_SIZE: f32 = 24.0;
const USER_AVATAR_SIZE: f32 = 36.0;
const SPACE_ICON_SIZE: f32 = 40.0;
const CONTEXT_RADIUS: f32 = 8.0;

fn author_name(author: Option<&User>) -> String {
    author.map_or_else(
        || t("staff:report.content.unknown"),
        |author| {
            author
                .global_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or(&author.username)
                .to_owned()
        },
    )
}

fn message_text(content: Option<&str>) -> String {
    content
        .map(str::trim)
        .filter(|content| !content.is_empty())
        .map_or_else(|| t("staff:report.content.noText"), str::to_owned)
}

fn text(level: TypographyLevel, content: impl Into<SharedString>) -> Div {
    div().typography(level).child(content.into())
}

fn muted(level: TypographyLevel, content: impl Into<SharedString>, cx: &App) -> Div {
    text(level, content).text_color(cx.theme().typography.colors.muted)
}

fn context_message(
    message: &ReportedMessage,
    reported_message_id: Option<&str>,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let is_reported = reported_message_id == Some(message.id.as_str());
    let danger = cx.theme().colors.danger;
    shadowless_paper(
        PaperProps {
            variant: if is_reported {
                PaperVariant::Solid
            } else {
                PaperVariant::Soft
            },
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(CONTEXT_RADIUS))
    .p(theme_spacing(1.0))
    .flex_col()
    .gap(theme_spacing(0.25))
    .when(is_reported, |card| card.border_1().border_color(danger))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .when_some(message.author.as_ref(), |row, author| {
                row.child(user_avatar(
                    Some(author),
                    rest,
                    CONTEXT_AVATAR_SIZE,
                    false,
                    cx,
                ))
            })
            .child(
                text(
                    TypographyLevel::BodyXs,
                    author_name(message.author.as_ref()),
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(muted(
                TypographyLevel::BodyXs,
                format_staff_date(&message.created_at, CONTEXT_DATE_FORMAT),
                cx,
            ))
            .when(is_reported, |row| {
                row.child(
                    text(TypographyLevel::BodyXs, t("staff:report.content.reported"))
                        .text_color(danger)
                        .font_weight(FontWeight::BOLD)
                        .ml_auto(),
                )
            }),
    )
    .child(text(
        TypographyLevel::BodySm,
        message_text(message.content.as_deref()),
    ))
    .into_any_element()
}

fn authored_content(item: &ReportedMessage, rest: &RestClient, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.75))
                .when_some(item.author.as_ref(), |row, author| {
                    row.child(user_avatar(
                        Some(author),
                        rest,
                        AUTHOR_AVATAR_SIZE,
                        false,
                        cx,
                    ))
                })
                .child(
                    text(TypographyLevel::BodySm, author_name(item.author.as_ref()))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(muted(
                    TypographyLevel::BodyXs,
                    format_staff_date(&item.created_at, DATE_TIME_FORMAT),
                    cx,
                )),
        )
        .child(text(
            TypographyLevel::BodySm,
            message_text(item.content.as_deref()),
        ))
        .into_any_element()
}

pub fn staff_report_content(
    content: &ReportContent,
    reported_message_id: Option<&str>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    match content {
        ReportContent::Unavailable { message } => {
            Some(muted(TypographyLevel::BodySm, message.clone(), cx).into_any_element())
        }
        ReportContent::Message { data } => {
            let mut heading = if data.is_direct_message {
                t("staff:report.content.dmContext")
            } else {
                t("staff:report.content.messageContext")
            };
            if data.is_direct_message {
                heading.push_str(" — ");
                heading.push_str(&t("staff:report.content.dmContextHint"));
            }
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(muted(TypographyLevel::BodyXs, heading, cx))
                    .children(
                        data.context
                            .iter()
                            .map(|message| context_message(message, reported_message_id, rest, cx))
                            .collect::<Vec<_>>(),
                    )
                    .into_any_element(),
            )
        }
        ReportContent::Post { data } => Some(authored_content(&data.post, rest, cx)),
        ReportContent::Comment { data } => Some(authored_content(&data.comment, rest, cx)),
        ReportContent::User { data } => Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(user_avatar(
                    Some(&data.user),
                    rest,
                    USER_AVATAR_SIZE,
                    false,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .child(
                            text(
                                TypographyLevel::BodySm,
                                user_display_name(&data.user).to_owned(),
                            )
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(muted(
                            TypographyLevel::BodyXs,
                            format!("@{}", data.user.username),
                            cx,
                        )),
                )
                .into_any_element(),
        ),
        ReportContent::Space { data } => {
            let space = &data.space;
            let owner = space.owner.as_ref().map_or_else(
                || t("staff:report.content.unknown"),
                |owner| owner.display_name().to_owned(),
            );
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(space_icon(
                                SharedString::from(format!("staff-report-space-{}", space.id)),
                                &space.name,
                                rest.staff_space_icon_url(&space.id, space.icon.as_deref()),
                                false,
                                SPACE_ICON_SIZE,
                                cx,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.1))
                                    .child(
                                        text(TypographyLevel::BodyMd, space.name.clone())
                                            .font_weight(FontWeight::BOLD),
                                    )
                                    .child(muted(
                                        TypographyLevel::BodyXs,
                                        t_count(
                                            "staff:report.content.membersOwnedBy",
                                            space.member_count,
                                            &[("owner", &owner)],
                                        ),
                                        cx,
                                    )),
                            ),
                    )
                    .when_some(space.description.clone(), |column, description| {
                        column.child(text(TypographyLevel::BodySm, description))
                    })
                    .into_any_element(),
            )
        }
        ReportContent::Theme { data } => {
            let theme = &data.theme;
            let author = theme.author.as_ref().map_or_else(
                || t("staff:report.content.unknown"),
                |author| author.display_name().to_owned(),
            );
            let row = theme_row(
                ThemeRow {
                    id: SharedString::from(format!("staff-report-theme-{}", theme.id)),
                    name: theme.name.clone().into(),
                    description: SharedString::default(),
                    theme: Some(theme_store::build_custom_theme(theme)),
                    selected: false,
                    detail: None,
                },
                |_window, _cx| {},
                None,
                window,
                cx,
            );
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(row)
                    .child(muted(
                        TypographyLevel::BodyXs,
                        t_args("staff:report.content.byAuthor", &[("author", &author)]),
                        cx,
                    ))
                    .when_some(theme.description.clone(), |column, description| {
                        column.child(text(TypographyLevel::BodySm, description))
                    })
                    .into_any_element(),
            )
        }
        ReportContent::Font { data } => {
            let font_ref = format_custom_font_id_ref(&data.font.id);
            font_store::ensure_font(Some(&font_ref), None, rest, cx);
            let family = font_store::resolved_family(Some(&font_ref), None, cx);
            let owner = data.owner.as_ref().map_or_else(
                || t("staff:report.content.unknown"),
                |owner| owner.display_name().to_owned(),
            );
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        text(TypographyLevel::TitleMd, data.font.display_name.clone())
                            .when_some(family, |title, family| title.font_family(family)),
                    )
                    .child(muted(
                        TypographyLevel::BodyXs,
                        format!(
                            "{} · {}",
                            t_args("staff:report.content.byAuthor", &[("author", &owner)]),
                            t(data.font.license_kind.label_key())
                        ),
                        cx,
                    ))
                    .into_any_element(),
            )
        }
        ReportContent::Cosmetic { data } => {
            let author = data.author.as_ref().map_or_else(
                || t("staff:report.content.unknown"),
                |author| author.display_name().to_owned(),
            );
            let cosmetic = &data.cosmetic;
            let kind = serde_json::from_value::<mutualzz_protocol::CosmeticKind>(
                serde_json::Value::String(cosmetic.kind.clone()),
            )
            .unwrap_or(mutualzz_protocol::CosmeticKind::Unknown);
            let row = crate::components::cosmetic_creator::cosmetic_row::cosmetic_row(
                crate::components::cosmetic_creator::cosmetic_row::CosmeticRow {
                    id: SharedString::from(format!("staff-report-cosmetic-{}", cosmetic.id)),
                    kind,
                    name: cosmetic.name.clone().into(),
                    detail: Some(
                        t(&format!(
                            "staff:report.content.cosmeticKinds.{}",
                            cosmetic.kind
                        ))
                        .into(),
                    ),
                    spec: cosmetic.spec.clone(),
                    selected: false,
                    disabled: false,
                    actions: Vec::new(),
                    on_select: None,
                },
                None,
                rest,
                window,
                cx,
            );
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(row)
                    .child(muted(
                        TypographyLevel::BodyXs,
                        t_args("staff:report.content.byAuthor", &[("author", &author)]),
                        cx,
                    ))
                    .when_some(cosmetic.description.clone(), |column, description| {
                        column.child(text(TypographyLevel::BodySm, description))
                    })
                    .into_any_element(),
            )
        }
        ReportContent::Unknown => None,
    }
}
