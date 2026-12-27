use gpui::{AnyElement, App, FontWeight, HighlightStyle, StyledText, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_guide::split_welcome_message;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::{EquippedCosmetics, User};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{
    SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing, with_alpha,
};

use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};

const CARD_RADIUS: f32 = 12.0;
const COMPACT_CARD_RADIUS: f32 = 8.0;
const AVATAR_SIZE: f32 = 28.0;
const COMPACT_AVATAR_SIZE: f32 = 20.0;
const CROWN_SIZE: f32 = 14.0;
const COMPACT_CROWN_SIZE: f32 = 10.0;
const MENTION_BACKGROUND_ALPHA: u8 = 18;
const MENTION_PADDING: &str = "\u{2009}";

#[derive(Clone)]
pub struct WelcomeAuthor {
    pub user: User,
    pub display_name: String,
    pub member_avatar: Option<String>,
    pub cosmetics: Option<EquippedCosmetics>,
    pub is_owner: bool,
}

pub fn welcome_author(
    state: &ClientState,
    space_id: &str,
    author_id: &str,
) -> Option<WelcomeAuthor> {
    let known = state
        .known_space_members(space_id)
        .into_iter()
        .find(|member| member.user_id == author_id)?;
    let user = known.user.clone()?;
    let member = state.known_space_member(space_id, author_id);
    let owner_id = state
        .spaces
        .iter()
        .find(|space| space.id == space_id)
        .and_then(|space| space.owner_id.clone());
    Some(WelcomeAuthor {
        display_name: known.display_name(),
        member_avatar: member.as_ref().and_then(|member| member.avatar.clone()),
        cosmetics: known.equipped_cosmetics.clone(),
        is_owner: owner_id.as_deref() == Some(author_id),
        user,
    })
}

pub fn welcome_viewer_name(state: &ClientState, space_id: &str) -> String {
    state
        .own_space_member(space_id)
        .and_then(|member| member.nickname.clone())
        .filter(|nickname| !nickname.is_empty())
        .or_else(|| {
            state
                .current_user
                .as_ref()
                .map(|user| user.display_name().to_owned())
        })
        .unwrap_or_default()
}

pub struct GuideWelcomeCardProps {
    pub author: Option<WelcomeAuthor>,
    pub viewer_name: String,
    pub message: String,
    pub compact: bool,
    pub trailing: Option<AnyElement>,
}

pub fn guide_welcome_card(props: GuideWelcomeCardProps, rest: &RestClient, cx: &App) -> AnyElement {
    let GuideWelcomeCardProps {
        author,
        viewer_name,
        message,
        compact,
        trailing,
    } = props;
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let warning = theme.colors.warning;
    let text_level = if compact {
        TypographyLevel::BodyXs
    } else {
        TypographyLevel::BodyMd
    };
    let mention = format!("{MENTION_PADDING}@{viewer_name}{MENTION_PADDING}");
    let mut text = String::new();
    let mut highlights = Vec::new();
    for (index, part) in split_welcome_message(&message).into_iter().enumerate() {
        if index > 0 {
            let start = text.len();
            text.push_str(&mention);
            highlights.push((
                start..text.len(),
                HighlightStyle {
                    color: Some(primary),
                    background_color: Some(with_alpha(primary, MENTION_BACKGROUND_ALPHA)),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..HighlightStyle::default()
                },
            ));
        }
        text.push_str(part);
    }
    let author_row = author.map(|author| {
        let avatar = user_avatar_with_cosmetics(
            Some(&author.user),
            rest,
            if compact {
                COMPACT_AVATAR_SIZE
            } else {
                AVATAR_SIZE
            },
            false,
            AvatarCosmetics {
                member: author.cosmetics.as_ref(),
                member_avatar: author.member_avatar.as_deref(),
                ..AvatarCosmetics::default()
            },
            cx,
        );
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(if compact { 1.0 } else { 2.0 }))
            .child(avatar)
            .child(
                div()
                    .typography(if compact {
                        TypographyLevel::BodyXs
                    } else {
                        TypographyLevel::BodySm
                    })
                    .font_weight(FontWeight::BOLD)
                    .child(author.display_name),
            )
            .when(author.is_owner, |row| {
                row.child(
                    div().flex().text_color(warning).child(
                        Icon::new(IconName::CrownSimple)
                            .weight(Weight::Fill)
                            .size(px(if compact {
                                COMPACT_CROWN_SIZE
                            } else {
                                CROWN_SIZE
                            })),
                    ),
                )
            })
    });
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            surface_role: mutualzz_ui::has_wallpaper()
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_start()
    .gap(theme_spacing(2.0))
    .rounded(px(if compact {
        COMPACT_CARD_RADIUS
    } else {
        CARD_RADIUS
    }))
    .p(theme_spacing(if compact { 2.5 } else { 4.0 }))
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(if compact { 1.0 } else { 2.0 }))
            .children(author_row)
            .child(
                div()
                    .typography(text_level)
                    .child(StyledText::new(text).with_highlights(highlights)),
            ),
    )
    .children(trailing)
    .into_any_element()
}
