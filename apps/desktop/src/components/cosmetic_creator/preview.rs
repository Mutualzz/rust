use std::rc::Rc;

use chrono::{Local, Timelike};
use gpui::{AnyElement, App, Context, FontWeight, Hsla, SharedString, Window, div, prelude::*, px};
use mutualzz_client::{highest_role, message_author_color};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    CosmeticKind, CosmeticSpec, EquippedCosmetics, SpaceMember, User, UserProfile,
};
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    PaperVariant, SurfaceRole, TypographyLevel, WallpaperSurfaceRole, parse_color, theme_spacing,
};

use super::CosmeticCreatorPage;
use crate::components::cosmetics::cosmetic_decoration::AvatarCosmeticOverrides;
use crate::components::cosmetics::cosmetic_motion::cosmetic_hover_scope;
use crate::components::cosmetics::cosmetic_nameplate::CosmeticNameplate;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::paper::{self, paper};
use crate::components::profile::popout::{
    PopoutCosmeticOverrides, PopoutProfile, PopoutProps, user_profile_popout,
};
use crate::components::user::user_avatar::{
    AvatarBadge, AvatarCosmetics, user_avatar_with_badge_and_overrides,
    user_avatar_with_cosmetics_without_menu,
};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::stores::{account_settings_store, cosmetic_creator_store, profile_store};

const PREVIEW_SIZES: [f32; 4] = [24.0, 32.0, 40.0, 56.0];
const PREVIEW_RADIUS: f32 = 12.0;
const LIST_WIDTH: f32 = 240.0;
const LIST_RADIUS: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const MEMBER_AVATAR_SIZE: f32 = 36.0;
const DM_AVATAR_SIZE: f32 = 40.0;
const MESSAGE_AVATAR_SIZE: f32 = 48.0;
const MESSAGE_INFO_WIDTH: f32 = 62.0;
const MESSAGE_INFO_PADDING_TOP: f32 = 2.0;
const MESSAGE_PADDING_Y: f32 = 3.2;
const MESSAGE_HEADER_MARGIN_TOP: f32 = 10.0;
const MESSAGE_CONTENT_PADDING_RIGHT: f32 = 12.0;
const MESSAGE_TIME_FONT_SIZE: f32 = 12.0;
const CHAT_MIN_WIDTH: f32 = 360.0;
const MOCK_MEMBER_NAME_COLOR: &str = "#99aab5";

struct PreviewYou {
    user: User,
    name: String,
    status: String,
    member_cosmetics: Option<EquippedCosmetics>,
    role_color: Option<String>,
}

fn mock_time() -> String {
    let now = Local::now();
    let timestamp = now
        .with_hour(12)
        .and_then(|time| time.with_minute(30))
        .unwrap_or(now);
    mutualzz_i18n::calendar(0, &mutualzz_client::date_format::calendar_time(&timestamp))
}

fn section(label: String, child: impl IntoElement, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::LabelXs)
                .text_color(cx.theme().typography.colors.muted)
                .child(label),
        )
        .child(child)
        .into_any_element()
}

fn surface_variant(embossed: bool) -> PaperVariant {
    if embossed {
        PaperVariant::Elevation
    } else {
        PaperVariant::Outlined
    }
}

fn list_paper(child: impl IntoElement, cx: &App) -> AnyElement {
    paper(
        PaperProps {
            variant: surface_variant(paper::prefer_embossed()),
            elevation: 0,
            surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded(px(LIST_RADIUS))
    .p(theme_spacing(1.0))
    .w(px(LIST_WIDTH))
    .child(child)
    .into_any_element()
}

fn preview_name(
    id: &str,
    you: &PreviewYou,
    level: TypographyLevel,
    color: Hsla,
    weight: Option<FontWeight>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(id.to_owned()),
            text: &you.name,
            user_id: Some(&you.user.id),
            style: you.user.display_name_style.as_ref(),
            fallback_color: Some(color),
        },
        move || {
            div()
                .typography(level)
                .text_color(color)
                .when_some(weight, |name, weight| name.font_weight(weight))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
        },
        window,
        cx,
    )
}

impl CosmeticCreatorPage {
    fn preview_you(&self, cx: &App) -> Option<PreviewYou> {
        let client_state = self.client_state.read(cx);
        let user = client_state.current_user.clone()?;
        let space_id = cosmetic_creator_store::read(cx).space_id.clone();
        let space = space_id.as_ref().and_then(|space_id| {
            client_state
                .spaces
                .iter()
                .find(|space| &space.id == space_id)
        });
        let member: Option<&SpaceMember> = space
            .and_then(|space| space.members.as_ref())
            .and_then(|members| members.iter().find(|member| member.user_id == user.id));
        let role_color = space.zip(member).and_then(|(space, member)| {
            let role_ids: Vec<&str> = member
                .roles
                .iter()
                .flatten()
                .map(|role| role.role_id.as_str())
                .collect();
            highest_role(space, role_ids).and_then(|role| role.color.clone())
        });
        let member_cosmetics = space_id
            .as_deref()
            .and_then(|space_id| client_state.known_member_cosmetics(space_id, &user.id))
            .cloned();
        let name = member
            .and_then(|member| member.nickname.clone())
            .unwrap_or_else(|| user.display_name().to_owned());
        let status = client_state.presence_status_for_user(&user.id).to_owned();
        Some(PreviewYou {
            user,
            name,
            status,
            member_cosmetics,
            role_color,
        })
    }

    fn preview_popout(
        &self,
        you: &PreviewYou,
        overrides: PopoutCosmeticOverrides,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        profile_store::resolve_own(&self.rest, cx);
        profile_store::resolve_connections(&you.user.id, &self.rest, cx);
        profile_store::resolve_recent_activities(&you.user.id, &self.rest, cx);
        let profile: UserProfile = profile_store::own_profile_or_default(&you.user.id, cx);
        let store = profile_store::read(cx);
        let connections = store.connections(&you.user.id);
        let recent = store.recent_activities(&you.user.id);
        let summary = crate::components::presence::summarize(None, false, &self.rest, cx);
        let scoped_theme = profile
            .theme
            .as_ref()
            .and_then(crate::contexts::profile_theme::build_profile_theme);
        let props = PopoutProps {
            on_edit_part: None,
            view_as: None,
            cosmetic_overrides: overrides,
            member_cosmetics: you.member_cosmetics.clone(),
            user: &you.user,
            display_name: you.name.clone(),
            pronouns_override: None,
            profile: PopoutProfile::Loaded(Box::new(profile)),
            connections,
            recent,
            recent_expanded: false,
            on_toggle_recent: Rc::new(|_window, _cx| {}),
            opened_at: self.preview_opened_at,
            summary,
            is_self: true,
            composer: None,
            expanded: false,
            now_ms: chrono::Utc::now().timestamp_millis(),
            on_toggle_expanded: Rc::new(|_window, _cx| {}),
            on_open_profile_page: None,
            avatar_hash_override: None,
            view_switch: None,
            roles: None,
        };
        let rest = self.rest.clone();
        let popout = mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let primary_text = cx.theme().typography.colors.primary;
            div()
                .text_color(primary_text)
                .child(user_profile_popout(props, &rest, window, cx))
                .into_any_element()
        });
        div().flex_none().child(popout).into_any_element()
    }

    fn preview_message(
        &self,
        you: &PreviewYou,
        spec: &CosmeticSpec,
        kind: CosmeticKind,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let text_colors = theme.typography.colors;
        let show_role_colors = account_settings_store::messages(cx).show_role_colors_in_messages;
        let name_color = message_author_color(
            show_role_colors,
            you.role_color.as_deref(),
            you.user.accent_color.as_deref(),
        )
        .and_then(|color| parse_color(&color))
        .unwrap_or(text_colors.primary);
        let avatar = user_avatar_with_cosmetics_without_menu(
            Some(&you.user),
            &self.rest,
            MESSAGE_AVATAR_SIZE,
            false,
            AvatarCosmetics {
                member: you.member_cosmetics.as_ref(),
                member_avatar: None,
                overrides: AvatarCosmeticOverrides {
                    decoration: Some(Some(spec.clone())),
                },
            },
            cx,
        );
        let content = t(&format!(
            "settings:cosmeticCreator.kindText.{}.message",
            kind.value()
        ));
        let blocks = mutualzz_client::markdown::parse_markdown_with_role(
            &content,
            mutualzz_client::markdown::MarkdownRole::Chat,
        );
        let users = self.client_state.read(cx).users.clone();
        let body = markdown_renderer(
            &blocks,
            MarkdownContext {
                key: "cosmetic-creator-preview-message",
                rest: &self.rest,
                users: &users,
                member_names: None,
                member_cosmetics: None,
                roles: &[],
                text_color: text_colors.primary,
                font_weight: None,
                level: None,
                emoji_only: false,
                font_scale: account_settings_store::messages(cx).chat_font_scale,
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
                line_clamp: None,
                line_height: None,
            },
            window,
            cx,
        );
        let name = preview_name(
            "cosmetic-creator-preview-message-name",
            you,
            TypographyLevel::BodyMd,
            name_color,
            None,
            window,
            cx,
        );
        div()
            .relative()
            .mt(px(MESSAGE_HEADER_MARGIN_TOP))
            .py(px(MESSAGE_PADDING_Y))
            .flex()
            .flex_row()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(px(MESSAGE_INFO_WIDTH))
                    .pt(px(MESSAGE_INFO_PADDING_TOP))
                    .child(avatar),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .pr(theme_spacing(MESSAGE_CONTENT_PADDING_RIGHT))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .flex_none()
                            .min_w_0()
                            .gap(theme_spacing(0.75))
                            .child(name)
                            .child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .text_color(text_colors.muted)
                                    .child("·"),
                            )
                            .child(
                                div()
                                    .text_size(px(MESSAGE_TIME_FONT_SIZE))
                                    .text_color(text_colors.muted)
                                    .child(mock_time()),
                            ),
                    )
                    .child(body),
            )
            .into_any_element()
    }

    fn member_row(
        &self,
        you: &PreviewYou,
        decoration: Option<Option<CosmeticSpec>>,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, AnyElement) {
        let name_color = you
            .role_color
            .as_deref()
            .and_then(parse_color)
            .or_else(|| parse_color(MOCK_MEMBER_NAME_COLOR))
            .unwrap_or(cx.theme().typography.colors.primary);
        let cut_color = cx.theme().colors.surface.solid();
        let avatar = user_avatar_with_badge_and_overrides(
            Some(&you.user),
            &self.rest,
            MEMBER_AVATAR_SIZE,
            AvatarBadge {
                member_cosmetics: you.member_cosmetics.as_ref(),
                member_avatar: None,
                status: &you.status,
                cut_color,
                show_offline: false,
            },
            AvatarCosmeticOverrides { decoration },
            cx,
        )
        .into_any_element();
        let name = div()
            .flex()
            .flex_1()
            .min_w_0()
            .child(preview_name(
                "cosmetic-creator-preview-member-name",
                you,
                TypographyLevel::LabelSm,
                name_color,
                None,
                window,
                cx,
            ))
            .into_any_element();
        (avatar, name)
    }

    fn nameplate_row(
        &self,
        id: &str,
        spec: &CosmeticSpec,
        children: Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let hover_key = SharedString::from(format!("{id}-hover"));
        let hovered = *window
            .use_keyed_state(hover_key.clone(), cx, |_window, _cx| false)
            .read(cx);
        let primary_text = cx.theme().typography.colors.primary;
        let row = div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .w_full()
            .min_w_0()
            .py(theme_spacing(0.75))
            .px(theme_spacing(1.25))
            .rounded(px(ROW_RADIUS))
            .text_color(primary_text)
            .child(CosmeticNameplate {
                user_cosmetics: None,
                member_cosmetics: None,
                spec_override: Some(Some(spec.clone())),
                hovered,
                active: false,
                radius: ROW_RADIUS,
                rest: self.rest.clone(),
            })
            .children(
                children
                    .into_iter()
                    .map(|child| div().relative().flex().child(child)),
            );
        cosmetic_hover_scope(hover_key, row, window, cx).into_any_element()
    }

    pub(super) fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(you) = self.preview_you(cx) else {
            return div().into_any_element();
        };
        let state = cosmetic_creator_store::read(cx);
        let kind = state.values.kind;
        let spec = state.preview_spec().clone();
        let library_preview = state
            .showing_library_preview()
            .then(|| state.library_preview.clone())
            .flatten();
        let theme = cx.theme().clone();
        let muted = theme.typography.colors.muted;
        let muted_text = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(text)
                .into_any_element()
        };

        let mut heading = div().flex().flex_col().gap(theme_spacing(0.5)).child(
            div()
                .typography(TypographyLevel::TitleMd)
                .font_weight(FontWeight::BOLD)
                .child(t("settings:cosmeticCreator.preview")),
        );
        if let Some(cosmetic) = &library_preview {
            let author = cosmetic.author.as_ref().map(|author| {
                author
                    .global_name
                    .clone()
                    .unwrap_or_else(|| author.username.clone())
            });
            heading = heading.child(muted_text(match author {
                Some(author) => t_args(
                    "settings:cosmeticCreator.library.previewingBy",
                    &[("name", &cosmetic.name), ("author", &author)],
                ),
                None => t_args(
                    "settings:cosmeticCreator.library.previewing",
                    &[("name", &cosmetic.name)],
                ),
            }));
        }

        let content = match kind {
            CosmeticKind::ProfileEffect | CosmeticKind::ProfileFrame => {
                let overrides = if kind == CosmeticKind::ProfileFrame {
                    PopoutCosmeticOverrides {
                        profile_frame: Some(Some(spec.clone())),
                        ..PopoutCosmeticOverrides::default()
                    }
                } else {
                    PopoutCosmeticOverrides {
                        profile_effect: Some(Some(spec.clone())),
                        ..PopoutCosmeticOverrides::default()
                    }
                };
                let popout = self.preview_popout(&you, overrides, window, cx);
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .gap(theme_spacing(4.0))
                    .child(section(
                        t("settings:cosmeticCreator.previewPlaces.profile"),
                        popout,
                        cx,
                    ))
                    .when(
                        kind == CosmeticKind::ProfileEffect && spec.layers.is_empty(),
                        |row| {
                            row.child(muted_text(t(
                                "settings:cosmeticCreator.previewPlaces.addEffectImage",
                            )))
                        },
                    )
                    .into_any_element()
            }
            CosmeticKind::Nameplate => {
                let (member_avatar, member_name) = self.member_row(&you, None, window, cx);
                let member_row = self.nameplate_row(
                    "cosmetic-creator-preview-member",
                    &spec,
                    vec![member_avatar, member_name],
                    window,
                    cx,
                );
                let cut_color = theme.colors.surface.solid();
                let dm_avatar = user_avatar_with_badge_and_overrides(
                    Some(&you.user),
                    &self.rest,
                    DM_AVATAR_SIZE,
                    AvatarBadge {
                        member_cosmetics: None,
                        member_avatar: None,
                        status: &you.status,
                        cut_color,
                        show_offline: false,
                    },
                    AvatarCosmeticOverrides::default(),
                    cx,
                )
                .into_any_element();
                let dm_name = div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(preview_name(
                        "cosmetic-creator-preview-dm-name",
                        &you,
                        TypographyLevel::LabelSm,
                        theme.typography.colors.secondary,
                        Some(FontWeight::SEMIBOLD),
                        window,
                        cx,
                    ))
                    .into_any_element();
                let dm_row = self.nameplate_row(
                    "cosmetic-creator-preview-dm",
                    &spec,
                    vec![dm_avatar, dm_name],
                    window,
                    cx,
                );
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(3.0))
                    .child(muted_text(t(
                        "settings:cosmeticCreator.previewPlaces.hoverHint",
                    )))
                    .child(section(
                        t("settings:cosmeticCreator.previewPlaces.memberList"),
                        list_paper(member_row, cx),
                        cx,
                    ))
                    .child(section(
                        t("settings:cosmeticCreator.previewPlaces.dmList"),
                        list_paper(dm_row, cx),
                        cx,
                    ))
                    .into_any_element()
            }
            _ => {
                let message = self.preview_message(&you, &spec, kind, window, cx);
                let chat = paper(
                    PaperProps {
                        variant: surface_variant(paper::prefer_embossed()),
                        elevation: 0,
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_col()
                .rounded(px(LIST_RADIUS))
                .py(theme_spacing(1.5))
                .child(message);
                let (member_avatar, member_name) =
                    self.member_row(&you, Some(Some(spec.clone())), window, cx);
                let member_row = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.75))
                    .w_full()
                    .p(theme_spacing(1.0))
                    .rounded(px(ROW_RADIUS))
                    .child(member_avatar)
                    .child(member_name);
                let sizes: Vec<AnyElement> = PREVIEW_SIZES
                    .iter()
                    .map(|size| {
                        let avatar = user_avatar_with_cosmetics_without_menu(
                            Some(&you.user),
                            &self.rest,
                            *size,
                            false,
                            AvatarCosmetics {
                                member: you.member_cosmetics.as_ref(),
                                member_avatar: None,
                                overrides: AvatarCosmeticOverrides {
                                    decoration: Some(Some(spec.clone())),
                                },
                            },
                            cx,
                        );
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(theme_spacing(1.0))
                            .child(avatar)
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(format!("{size} px")),
                            )
                            .into_any_element()
                    })
                    .collect();
                let popout = self.preview_popout(
                    &you,
                    PopoutCosmeticOverrides {
                        decoration: Some(Some(spec.clone())),
                        ..PopoutCosmeticOverrides::default()
                    },
                    window,
                    cx,
                );
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .gap(theme_spacing(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(CHAT_MIN_WIDTH))
                            .gap(theme_spacing(3.0))
                            .child(section(
                                t("settings:cosmeticCreator.previewPlaces.chat"),
                                chat,
                                cx,
                            ))
                            .child(section(
                                t("settings:cosmeticCreator.previewPlaces.memberList"),
                                list_paper(member_row, cx),
                                cx,
                            ))
                            .child(section(
                                t("settings:cosmeticCreator.previewPlaces.sizes"),
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(theme_spacing(4.0))
                                    .children(sizes),
                                cx,
                            )),
                    )
                    .child(section(
                        t("settings:cosmeticCreator.previewPlaces.profile"),
                        popout,
                        cx,
                    ))
                    .into_any_element()
            }
        };

        paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: paper::embossed(5, 1),
                ..paper::default_props()
            },
            cx,
        )
        .id("cosmetic-creator-preview")
        .flex_col()
        .size_full()
        .gap(theme_spacing(3.0))
        .p(theme_spacing(3.0))
        .rounded(px(PREVIEW_RADIUS))
        .overflow_y_scroll()
        .child(heading)
        .child(content)
        .into_any_element()
    }
}
