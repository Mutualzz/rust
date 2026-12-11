use mutualzz_i18n::t;

use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper::{self, embossed, paper};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar, user_avatar_with_badge};

const PREVIEW_WIDTH: f32 = 168.0;
const PANEL_RADIUS: f32 = 12.0;
const CARD_RADIUS: f32 = 10.0;
const DESCRIPTION_OPACITY: f32 = 0.7;
const LABEL_OPACITY: f32 = 0.75;
const PREVIEW_PROFILE_SIZE: f32 = 128.0;
const PREVIEWS: [(&str, f32); 4] = [
    ("settings:profile.previewMemberList", 32.0),
    ("settings:profile.previewSidebar", 48.0),
    ("settings:profile.previewMessages", 40.0),
    ("settings:profile.previewProfile", 72.0),
];

pub fn avatar_preview_panel(
    account: &User,
    status: &str,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    let rows: Vec<AnyElement> = PREVIEWS
        .iter()
        .map(|(label, size)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .opacity(LABEL_OPACITY)
                        .child(t(label)),
                )
                .child(user_avatar(Some(account), rest, *size, false, cx))
                .into_any_element()
        })
        .collect();
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_shrink_0()
    .w(px(PREVIEW_WIDTH))
    .min_w(px(PREVIEW_WIDTH))
    .h_full()
    .gap(theme_spacing(1.25))
    .p(theme_spacing(1.25))
    .rounded(px(PANEL_RADIUS))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .font_weight(FontWeight::SEMIBOLD)
            .px(theme_spacing(0.5))
            .child(t("settings:profile.preview")),
    )
    .child(
        div()
            .typography(TypographyLevel::BodyXs)
            .px(theme_spacing(0.5))
            .opacity(DESCRIPTION_OPACITY)
            .child(t("settings:profile.previewDescription")),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .children(rows),
    )
    .child(
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.0))
        .p(theme_spacing(1.25))
        .rounded(px(CARD_RADIUS))
        .child(user_avatar_with_badge(
            Some(account),
            rest,
            PREVIEW_PROFILE_SIZE,
            false,
            AvatarBadge {
                member_cosmetics: None,
                member_avatar: None,
                status,
                cut_color: surface,
                show_offline: false,
            },
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_center()
                .opacity(LABEL_OPACITY)
                .child(SharedString::from(account.display_name().to_owned())),
        ),
    )
    .into_any_element()
}
