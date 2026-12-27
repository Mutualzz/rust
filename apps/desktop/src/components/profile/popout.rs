use mutualzz_i18n::t;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Entity, Hsla, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_client::presence::PresenceActivity;
use mutualzz_client::recent_activity::RecentActivity;
use mutualzz_protocol::{ProfileConnection, User, UserProfile};
use mutualzz_ui::{
    ActiveTheme, PaperProps, Skeleton, SkeletonProps, SkeletonVariant, StyledTypography,
};
use mutualzz_ui_core::{TypographyLevel, parse_color, theme_spacing, with_alpha};

use crate::components::cosmetics::cosmetic_decoration::AvatarCosmeticOverrides;
use crate::components::cosmetics::cosmetic_frame::{CosmeticProfileFrame, frame_card_radius};
use crate::components::cosmetics::cosmetic_motion::cosmetic_hover_scope;
use crate::components::cosmetics::cosmetic_profile_effect::CosmeticProfileEffect;
use crate::components::markdown::markdown_renderer::{
    MarkdownContext, PROFILE_MARKDOWN_LINE_HEIGHT, markdown_renderer,
};
use crate::components::paper::{self, paper};
use crate::components::presence::ActivitySummary;
use crate::components::presence::activities_list::{
    ActivitiesListProps, ToggleExpanded, presence_activities_list,
};
use crate::components::profile::display_name::profile_display_name;
use crate::components::profile::popout_composer::PopoutComposer;
use crate::components::profile::shared::recent_activities_section::{
    RecentActivitiesProps, recent_activities_section,
};
use crate::components::small_activity_status::{SmallActivityOptions, small_activity_status};
use crate::components::user::user_avatar::{AvatarBadge, profile_avatar_with_badge_and_overrides};
use crate::components::user::user_badges::user_badges;
use crate::stores::cosmetic_store;
use mutualzz_protocol::{COSMETIC_FRAME_UNIT, CosmeticKind, CosmeticSpec, EquippedCosmetics};

pub const POPOUT_WIDTH: f32 = 360.0;
const POPOUT_RADIUS: f32 = 12.0;
const POPOUT_ELEVATION: i8 = 2;
const POPOUT_ELEVATION_EMBOSSED: i8 = 5;
const BANNER_HEIGHT: f32 = 108.0;
const AVATAR_SIZE: f32 = 80.0;
const AVATAR_HOVER_DIM: f32 = 0.1;
const BANNER_MARGIN_BOTTOM: f32 = 40.0;
const SCRIM_RADIUS: f32 = 10.0;
const SCRIM_SURFACE_ALPHA: u8 = 72;
const SCRIM_BORDER_ALPHA: u8 = 15;
const SCRIM_BACKDROP_BLUR: f32 = 12.0;
const SCRIM_BACKDROP_SATURATION: f32 = 1.2;
const USERNAME_OPACITY: f32 = 0.7;
const CARD_RADIUS: f32 = 8.0;
const CARD_ELEVATION: i8 = 1;
const ACTIVITY_ICON_SIZE: f32 = 36.0;
const BIO_LINES: usize = 3;
const SKELETON_LINES: usize = 2;
const SKELETON_FONT_SIZE: f32 = 13.0;
const BADGE_SIZE: f32 = 20.0;

const CHIP_ICON_SIZE: f32 = 14.0;
const CHIP_GAP: f32 = 1.5;
const CHIP_PADDING_X: f32 = 2.5;
const CHIP_PADDING_Y: f32 = 1.0;
const CHIP_OPACITY: f32 = 0.9;
const RECENT_ICON_SIZE: f32 = 28.0;

pub type OpenProfilePage = Rc<dyn Fn(&mut Window, &mut App)>;
pub type EditPartHandler = Rc<dyn Fn(ProfilePopoutEditPart, &mut Window, &mut App)>;

const EDIT_OUTLINE_WIDTH: f32 = 2.0;
const EDIT_OUTLINE_OFFSET: f32 = 2.0;
const BANNER_EDIT_OUTLINE_OFFSET: f32 = -2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfilePopoutEditPart {
    Banner,
    Avatar,
    Name,
    Pronouns,
    Bio,
}

impl ProfilePopoutEditPart {
    fn as_str(self) -> &'static str {
        match self {
            ProfilePopoutEditPart::Banner => "banner",
            ProfilePopoutEditPart::Avatar => "avatar",
            ProfilePopoutEditPart::Name => "name",
            ProfilePopoutEditPart::Pronouns => "pronouns",
            ProfilePopoutEditPart::Bio => "bio",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfilePopoutViewAs {
    pub profile_hidden: bool,
    pub can_dm: bool,
    pub show_activity: bool,
    pub show_recent_activity: bool,
}

fn edit_target(
    content: impl IntoElement,
    part: ProfilePopoutEditPart,
    outline_offset: f32,
    radius: f32,
    on_edit_part: Option<&EditPartHandler>,
    cx: &App,
) -> AnyElement {
    let Some(on_edit_part) = on_edit_part.cloned() else {
        return content.into_any_element();
    };
    let primary = cx.theme().colors.primary;
    let group = SharedString::from(format!("popout-edit-{}", part.as_str()));
    let reach = outline_offset + EDIT_OUTLINE_WIDTH;
    let key_edit = on_edit_part.clone();
    div()
        .id(SharedString::from(format!("popout-edit-{}", part.as_str())))
        .relative()
        .flex()
        .flex_col()
        .group(group.clone())
        .cursor_pointer()
        .child(content)
        .child(
            div()
                .absolute()
                .top(px(-reach))
                .left(px(-reach))
                .right(px(-reach))
                .bottom(px(-reach))
                .rounded(px((radius + reach).max(0.0)))
                .border(px(EDIT_OUTLINE_WIDTH))
                .border_dashed()
                .border_color(gpui::transparent_black())
                .group_hover(group, |outline| outline.border_color(primary)),
        )
        .child(
            mutualzz_ui::KeyTarget::new(SharedString::from(format!(
                "popout-edit-key-{}",
                part.as_str()
            )))
            .radius(px(radius))
            .ring_offset(outline_offset)
            .on_click(move |_event, window, cx| key_edit(part, window, cx)),
        )
        .on_click(move |_event, window, cx| on_edit_part(part, window, cx))
        .into_any_element()
}

pub enum PopoutProfile {
    Loading,
    Loaded(Box<UserProfile>),
    Restricted,
}

pub struct PopoutProps<'props> {
    pub user: &'props User,
    pub display_name: String,
    pub profile: PopoutProfile,
    pub connections: Vec<ProfileConnection>,
    pub recent: Option<Vec<RecentActivity>>,
    pub recent_expanded: bool,
    pub on_toggle_recent: ToggleExpanded,
    pub opened_at: Instant,
    pub summary: Option<ActivitySummary>,
    pub is_self: bool,
    pub composer: Option<Entity<PopoutComposer>>,
    pub expanded: bool,
    pub now_ms: i64,
    pub on_toggle_expanded: ToggleExpanded,
    pub on_open_profile_page: Option<OpenProfilePage>,
    pub avatar_hash_override: Option<String>,
    pub pronouns_override: Option<String>,
    pub view_switch: Option<AnyElement>,
    pub roles: Option<AnyElement>,
    pub member_cosmetics: Option<EquippedCosmetics>,
    pub cosmetic_overrides: PopoutCosmeticOverrides,
    pub on_edit_part: Option<EditPartHandler>,
    pub view_as: Option<ProfilePopoutViewAs>,
}

#[derive(Clone, Default)]
pub struct PopoutCosmeticOverrides {
    pub decoration: Option<Option<CosmeticSpec>>,
    pub profile_effect: Option<Option<CosmeticSpec>>,
    pub profile_frame: Option<Option<CosmeticSpec>>,
}

pub(crate) fn scrim(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .px(theme_spacing(1.25))
        .py(theme_spacing(1.0))
        .rounded(px(SCRIM_RADIUS))
        .bg(with_alpha(
            theme.colors.surface.solid(),
            SCRIM_SURFACE_ALPHA,
        ))
        .backdrop_blur(px(SCRIM_BACKDROP_BLUR))
        .backdrop_saturate(SCRIM_BACKDROP_SATURATION)
        .border_1()
        .border_color(with_alpha(theme.colors.neutral, SCRIM_BORDER_ALPHA))
}

fn is_visible_status(status: &str) -> bool {
    matches!(status, "online" | "idle" | "dnd")
}

fn connection_label(provider: &str) -> String {
    match provider {
        "github" => t("settings:connections.github.name").to_owned(),
        "twitch" => t("settings:connections.twitch.name").to_owned(),
        "steam" => t("settings:connections.steam.name").to_owned(),
        other => other.to_owned(),
    }
}

fn connection_icon(provider: &str) -> Option<gpui_phosphor::IconName> {
    match provider {
        "github" => Some(gpui_phosphor::IconName::GithubLogo),
        "twitch" => Some(gpui_phosphor::IconName::TwitchLogo),
        "steam" => Some(gpui_phosphor::IconName::SteamLogo),
        _ => None,
    }
}

pub(crate) fn connection_chips(
    connections: &[ProfileConnection],
    user_id: &str,
    scale: f32,
    cx: &App,
) -> Option<AnyElement> {
    let items: Vec<&ProfileConnection> = connections
        .iter()
        .filter(|connection| connection.external_url.is_some())
        .collect();
    if items.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let background = with_alpha(theme.colors.surface.solid(), SCRIM_SURFACE_ALPHA);
    let border = with_alpha(theme.colors.neutral, SCRIM_BORDER_ALPHA);
    Some(
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(CHIP_GAP) * scale)
            .children(items.into_iter().map(|connection| {
                let label = connection_label(&connection.provider);
                let tooltip = match &connection.display_name {
                    Some(name) => format!("{label} · {name}"),
                    None => label.clone(),
                };
                let text = connection.display_name.clone().unwrap_or(label);
                let url = connection.external_url.clone().unwrap_or_default();
                mutualzz_ui::Tooltip::new(
                    SharedString::from(format!("connection-{user_id}-{}", connection.provider)),
                    crate::components::tooltip::props(tooltip),
                )
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "connection-chip-{user_id}-{}",
                            connection.provider
                        )))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(CHIP_GAP) * scale)
                        .px(theme_spacing(CHIP_PADDING_X) * scale)
                        .py(theme_spacing(CHIP_PADDING_Y) * scale)
                        .rounded_full()
                        .bg(background)
                        .border_1()
                        .border_color(border)
                        .opacity(CHIP_OPACITY)
                        .hover(|chip| chip.opacity(1.0))
                        .cursor_pointer()
                        .children(connection_icon(&connection.provider).map(|icon| {
                            gpui_phosphor::Icon::new(icon)
                                .weight(gpui_phosphor::Weight::Fill)
                                .size(px(CHIP_ICON_SIZE * scale))
                        }))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_size(px(TypographyLevel::BodyXs.style().font_size * scale))
                                .line_height(gpui::relative(1.0))
                                .child(text),
                        )
                        .on_click(move |_event, _window, cx| cx.open_url(&url)),
                )
            }))
            .into_any_element(),
    )
}

pub fn user_profile_popout(
    props: PopoutProps,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme().clone();
    let user = props.user;
    let frame_spec = match props.cosmetic_overrides.profile_frame.clone() {
        Some(spec) => spec,
        None => cosmetic_store::equipped_spec(
            CosmeticKind::ProfileFrame,
            user.equipped_cosmetics.as_ref(),
            props.member_cosmetics.as_ref(),
            rest,
            cx,
        ),
    };
    let card_radius = frame_card_radius(frame_spec.as_ref(), COSMETIC_FRAME_UNIT, POPOUT_RADIUS);
    let restricted = props.view_as.map_or(
        matches!(props.profile, PopoutProfile::Restricted),
        |view_as| view_as.profile_hidden,
    );
    let profile = match &props.profile {
        PopoutProfile::Loaded(profile) if !restricted => Some(profile.as_ref()),
        _ => None,
    };
    let show_activity = props.view_as.is_none_or(|view_as| view_as.show_activity);
    let show_recent_activity = props
        .view_as
        .is_none_or(|view_as| view_as.show_recent_activity);
    let on_edit_part = props.on_edit_part.clone();
    let background_color: Hsla = profile
        .and_then(|profile| profile.background_color.as_deref())
        .and_then(mutualzz_ui_core::parse_css_color)
        .unwrap_or_else(|| {
            if profile.is_some_and(|profile| profile.theme.is_some()) {
                theme.colors.background.solid()
            } else {
                theme.colors.surface.solid()
            }
        });
    let background_image = profile
        .and_then(|profile| profile.background_image.as_deref())
        .map(|hash| rest.profile_background_url(&user.id, hash, !mutualzz_ui::reduced_motion()));
    let banner_url = profile
        .and_then(|profile| profile.banner.as_deref())
        .map(|hash| rest.profile_banner_url(&user.id, hash, 512, !mutualzz_ui::reduced_motion()));
    let accent: Option<Hsla> = user.accent_color.as_deref().and_then(parse_color);
    let pronouns = props
        .pronouns_override
        .clone()
        .or_else(|| user.pronouns.clone())
        .or_else(|| profile.and_then(|profile| profile.pronouns.clone()))
        .filter(|pronouns| !pronouns.trim().is_empty() && !restricted);
    let bio = profile
        .and_then(|profile| profile.bio.clone())
        .filter(|bio| !bio.trim().is_empty() && !restricted);
    let status = props
        .summary
        .as_ref()
        .map_or("offline".to_owned(), |summary| summary.status.clone());
    let activities: Vec<PresenceActivity> = props
        .summary
        .as_ref()
        .filter(|summary| is_visible_status(&summary.status) && !restricted)
        .map(|summary| summary.activities.clone())
        .unwrap_or_default();
    let surface = theme.colors.surface.solid();
    let loading = matches!(props.profile, PopoutProfile::Loading);
    let page_font_value = profile
        .filter(|_| !restricted)
        .and_then(|profile| profile.page_font_family.clone());
    let name_font_value = profile
        .and_then(|profile| profile.display_name_style.as_ref())
        .and_then(|style| style.font.clone());
    crate::stores::font_store::ensure_font(page_font_value.as_deref(), Some(&user.id), rest, cx);
    crate::stores::font_store::ensure_font(name_font_value.as_deref(), Some(&user.id), rest, cx);
    let page_font =
        crate::stores::font_store::resolved_family(page_font_value.as_deref(), Some(&user.id), cx);
    let name_font =
        crate::stores::font_store::resolved_family(name_font_value.as_deref(), Some(&user.id), cx);
    let has_bio = bio.is_some();
    let bio_element = bio.map(|bio| {
        let blocks = parse_markdown_with_role(&bio, MarkdownRole::Profile);
        let users = HashMap::new();
        let rendered = markdown_renderer(
            &blocks,
            MarkdownContext {
                line_clamp: Some(BIO_LINES),
                line_height: Some(PROFILE_MARKDOWN_LINE_HEIGHT),
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
                key: &format!("profile-bio-{}", user.id),
                rest,
                users: &users,
                member_names: None,
                member_cosmetics: None,
                roles: &[],
                text_color: theme.typography.colors.primary,
                font_weight: None,
                level: None,
                emoji_only: false,
                font_scale: 1.0,
            },
            window,
            cx,
        );
        div().mt(theme_spacing(2.0)).child(edit_target(
            div().flex().flex_col().child(rendered),
            ProfilePopoutEditPart::Bio,
            EDIT_OUTLINE_OFFSET,
            0.0,
            on_edit_part.as_ref(),
            cx,
        ))
    });
    let bio_placeholder = (on_edit_part.is_some() && !has_bio && !restricted).then(|| {
        div().mt(theme_spacing(2.0)).child(edit_target(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(theme.typography.colors.muted)
                .child(t("settings:onboarding.steps.profile.addBio")),
            ProfilePopoutEditPart::Bio,
            EDIT_OUTLINE_OFFSET,
            0.0,
            on_edit_part.as_ref(),
            cx,
        ))
    });
    let recent_presence: Vec<PresenceActivity> = props
        .recent
        .iter()
        .flatten()
        .map(RecentActivity::to_presence_activity)
        .collect();
    crate::components::presence::activity_icon::request_fallback_icons(
        activities.iter().chain(recent_presence.iter()),
        rest,
        cx,
    );
    let recent_card = props
        .recent
        .as_ref()
        .filter(|_| !restricted && show_recent_activity)
        .and_then(|rows| {
            recent_activities_section(
                RecentActivitiesProps {
                    id: SharedString::from(format!("recent-activities-{}", user.id)),
                    rows: Some(rows),
                    live: &activities,
                    hidden_types: &[],
                    icon_size: RECENT_ICON_SIZE,
                    show_empty: false,
                    compact: true,
                    expanded: props.recent_expanded,
                    now_ms: props.now_ms,
                    on_toggle: props.on_toggle_recent.clone(),
                    scale: 1.0,
                },
                rest,
                cx,
            )
        });
    let connections = (!restricted)
        .then(|| connection_chips(&props.connections, &user.id, 1.0, cx))
        .flatten();

    let banner_box = div()
        .flex()
        .h(px(BANNER_HEIGHT))
        .rounded_t(px(POPOUT_RADIUS))
        .overflow_hidden()
        .when_some(accent.filter(|_| banner_url.is_none()), |banner, accent| {
            banner.bg(accent)
        })
        .children(banner_url.map(|url| {
            img(url)
                .rounded_t(px(POPOUT_RADIUS))
                .size_full()
                .object_fit(ObjectFit::Cover)
        }));
    let banner = edit_target(
        banner_box,
        ProfilePopoutEditPart::Banner,
        BANNER_EDIT_OUTLINE_OFFSET,
        POPOUT_RADIUS,
        on_edit_part.as_ref(),
        cx,
    );

    let header = div()
        .relative()
        .mb(px(BANNER_MARGIN_BOTTOM))
        .child(banner)
        .child(
            div()
                .absolute()
                .left(theme_spacing(2.5))
                .top(px(BANNER_HEIGHT - AVATAR_SIZE / 2.0))
                .child(edit_target(
                    div()
                        .id(SharedString::from(format!("popout-avatar-{}", user.id)))
                        .relative()
                        .group("popout-avatar")
                        .child(profile_avatar_with_badge_and_overrides(
                            Some(user),
                            rest,
                            AVATAR_SIZE,
                            props.avatar_hash_override.as_deref(),
                            AvatarBadge {
                                member_cosmetics: props.member_cosmetics.as_ref(),
                                member_avatar: None,
                                status: &status,
                                cut_color: surface,
                                show_offline: true,
                            },
                            AvatarCosmeticOverrides {
                                decoration: props.cosmetic_overrides.decoration.clone(),
                            },
                            cx,
                        ))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size(px(AVATAR_SIZE))
                                .rounded_full()
                                .id("popout-avatar-dim")
                                .transition_properties(
                                    &[gpui::TransitionProperty::Background],
                                    std::time::Duration::from_millis(200),
                                    mutualzz_ui::css_ease_in_out,
                                )
                                .group_hover("popout-avatar", |dim| {
                                    dim.bg(gpui::black().opacity(AVATAR_HOVER_DIM))
                                }),
                        )
                        .cursor_pointer()
                        .when_some(props.on_open_profile_page.clone(), |avatar, open| {
                            let key_open = open.clone();
                            avatar
                                .child(
                                    mutualzz_ui::KeyTarget::new("popout-avatar-key")
                                        .radius(px(AVATAR_SIZE / 2.0))
                                        .on_click(move |_event, window, cx| key_open(window, cx)),
                                )
                                .on_click(move |_event, window, cx| open(window, cx))
                        }),
                    ProfilePopoutEditPart::Avatar,
                    EDIT_OUTLINE_OFFSET,
                    AVATAR_SIZE / 2.0,
                    on_edit_part.as_ref(),
                    cx,
                )),
        );

    let shown_pronouns = pronouns.or_else(|| {
        (on_edit_part.is_some() && !restricted)
            .then(|| t("settings:onboarding.steps.profile.addPronouns"))
    });

    let custom_status = small_activity_status(
        props.summary.as_ref().filter(|_| !restricted),
        SmallActivityOptions {
            custom_only: true,
            ..SmallActivityOptions::default()
        },
        rest,
        cx,
    );

    let identity = scrim(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(theme_spacing(0.75))
                        .min_w_0()
                        .child(edit_target(
                            profile_display_name(
                                &props.display_name,
                                profile.and_then(|profile| profile.display_name_style.as_ref()),
                                Some(props.opened_at),
                                None,
                                move || {
                                    div()
                                        .typography(TypographyLevel::TitleMd)
                                        .when_some(name_font.clone(), |name, font| {
                                            name.font_family(font)
                                        })
                                },
                                window,
                                cx,
                            ),
                            ProfilePopoutEditPart::Name,
                            EDIT_OUTLINE_OFFSET,
                            0.0,
                            on_edit_part.as_ref(),
                            cx,
                        ))
                        .children(shown_pronouns.map(|pronouns| {
                            div()
                                .flex()
                                .flex_row()
                                .gap(theme_spacing(0.75))
                                .typography(TypographyLevel::BodySm)
                                .text_color(theme.typography.colors.muted)
                                .child("·")
                                .child(edit_target(
                                    div().child(pronouns),
                                    ProfilePopoutEditPart::Pronouns,
                                    EDIT_OUTLINE_OFFSET,
                                    0.0,
                                    on_edit_part.as_ref(),
                                    cx,
                                ))
                        })),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .opacity(USERNAME_OPACITY)
                        .child(format!("@{}", user.username)),
                )
                .children(props.view_switch)
                .children(user_badges(
                    "popout",
                    user,
                    profile.map_or(user.badge_settings.as_ref(), |profile| {
                        profile.badge_settings.as_ref()
                    }),
                    BADGE_SIZE,
                    crate::components::user::user_badges::MAX_VISIBLE_BADGES,
                    rest,
                ))
                .children(custom_status),
        )
        .when(loading, |identity| {
            identity.child(div().mt(theme_spacing(2.0)).flex().flex_col().children(
                (0..SKELETON_LINES).map(|line| {
                    Skeleton::new(
                        SharedString::from(format!("popout-skeleton-{}-{line}", user.id)),
                        SkeletonProps {
                            variant: SkeletonVariant::Text,
                            font_size: Some(SKELETON_FONT_SIZE),
                            ..SkeletonProps::default()
                        },
                    )
                }),
            ))
        })
        .children(bio_element)
        .children(bio_placeholder);

    let presence_card = show_activity
        .then(|| {
            presence_activities_list(
                ActivitiesListProps {
                    id: SharedString::from(format!("popout-{}", user.id)),
                    activities: &activities,
                    icon_size: ACTIVITY_ICON_SIZE,
                    expanded: props.expanded,
                    now_ms: props.now_ms,
                    on_toggle: props.on_toggle_expanded.clone(),
                    scale: 1.0,
                    scroll_when_expanded: false,
                },
                rest,
                cx,
            )
        })
        .flatten()
        .map(|list| {
            paper(
                PaperProps {
                    elevation: CARD_ELEVATION,
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .gap(theme_spacing(1.0))
            .p(theme_spacing(1.25))
            .rounded(px(CARD_RADIUS))
            .bg(with_alpha(
                theme.colors.surface.solid(),
                SCRIM_SURFACE_ALPHA,
            ))
            .border_color(with_alpha(theme.colors.neutral, SCRIM_BORDER_ALPHA))
            .child(list)
        });

    let composer = props
        .composer
        .filter(|_| !props.is_self || props.view_as.is_some())
        .map(|composer| {
            mutualzz_ui::scoped_theme(cx.theme().clone(), mutualzz_ui::has_wallpaper(), composer)
        });

    let card = paper(
        PaperProps {
            elevation: paper::embossed(POPOUT_ELEVATION_EMBOSSED, POPOUT_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .id(SharedString::from(format!("profile-popout-{}", user.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .relative()
    .flex_col()
    .w(px(POPOUT_WIDTH))
    .rounded(px(card_radius))
    .overflow_hidden()
    .occlude()
    .child(mutualzz_ui::occluder())
    .child(
        div()
            .absolute()
            .inset_0()
            .flex()
            .rounded(px(card_radius))
            .bg(background_color)
            .children(background_image.map(|url| {
                img(url)
                    .size_full()
                    .rounded(px(card_radius))
                    .object_fit(ObjectFit::Cover)
            })),
    )
    .child(
        div()
            .relative()
            .flex()
            .flex_col()
            .when_some(page_font, |content, font| content.font_family(font))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .px(theme_spacing(2.0))
                    .pb(theme_spacing(2.0))
                    .child(identity)
                    .children(props.roles)
                    .children(presence_card)
                    .children(recent_card)
                    .children(connections)
                    .children(composer),
            ),
    )
    .child(CosmeticProfileEffect {
        user_cosmetics: user.equipped_cosmetics.clone(),
        member_cosmetics: props.member_cosmetics.clone(),
        spec_override: props.cosmetic_overrides.profile_effect.clone(),
        radius: card_radius,
        on_profile_page: false,
        rest: rest.clone(),
    });
    cosmetic_hover_scope(
        format!("cosmetic-popout-{}", user.id),
        CosmeticProfileFrame {
            spec: frame_spec,
            unit: COSMETIC_FRAME_UNIT,
            rest: rest.clone(),
            child: card.into_any_element(),
        },
        window,
        cx,
    )
    .into_any_element()
}
