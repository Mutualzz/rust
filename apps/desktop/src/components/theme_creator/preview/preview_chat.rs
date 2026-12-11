use chrono::{Local, Timelike};
use gpui::{
    AnyElement, App, SharedString, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
    transparent_black,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};
use mutualzz_client::theme_creator::preview_data::{PreviewData, PreviewPerson, PreviewPersonKey};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ReactionEmoji, User};
use mutualzz_ui::{
    ActiveTheme, DividerColor, DividerProps, DividerText, IconButton, IconButtonProps, InputProps,
    PaperProps, PaperVariant, StyledTypography, divider_with_text, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyColor, TypographyLevel, Variant,
    WallpaperSurfaceRole, hex, theme_spacing, wallpaper_divider, with_alpha,
};

use super::super::ThemeCreatorPage;
use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::icon_button;
use crate::components::list_section::list_section_header;
use crate::components::markdown::markdown_renderer::{
    MarkdownContext, MarkdownLook, markdown_renderer,
};
use crate::components::message::message_reaction_emoji::message_reaction_emoji;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::{
    AvatarBadge, user_avatar_with_badge_without_menu, user_avatar_without_menu,
};
use crate::components::views::text_channel_view::message::message_layout;

const HEADER_MAX_HEIGHT: f32 = 47.2;
const HEADER_ICON_SIZE: f32 = 16.0;
const TOPIC_DIVIDER_MARGIN: f32 = 2.0;
const SEARCH_WIDTH: f32 = 160.0;
const MESSAGE_INFO_WIDTH: f32 = 62.0;
const MESSAGE_INFO_PADDING_TOP: f32 = 2.0;
const MESSAGE_CONTENT_PADDING_RIGHT: f32 = 12.0;
const MESSAGE_TIME_FONT_SIZE: f32 = 12.0;
const MESSAGE_AVATAR_SIZE: f32 = 48.0;
const MENTION_GRADIENT_ANGLE: f32 = 135.0;
const MENTION_HIGHLIGHT_ALPHA: u8 = 12;
const REPLY_CONNECTOR_AREA_WIDTH: f32 = 62.0;
const REPLY_CONNECTOR_PADDING_RIGHT: f32 = 4.0;
const REPLY_CONNECTOR_WIDTH: f32 = 26.0;
const REPLY_CONNECTOR_HEIGHT: f32 = 14.0;
const REPLY_CONNECTOR_RADIUS: f32 = 6.0;
const REPLY_CONNECTOR_OPACITY: f32 = 0.35;
const REPLY_CONTENT_GAP: f32 = 1.5;
const REPLY_AVATAR_SIZE: f32 = 28.0;
const REPLY_MARGIN_BOTTOM: f32 = 0.5;
const REACTION_HEIGHT: f32 = 28.0;
const REACTION_RADIUS: f32 = 8.0;
const REACTION_EMOJI_SIZE: f32 = 16.0;
const EMBED_WIDTH: f32 = 432.0;
const EMBED_RADIUS: f32 = 6.0;
const EMBED_ACCENT_WIDTH: f32 = 4.0;
const SYSTEM_ICON_SIZE: f32 = 20.0;
const LIST_FOOTER_HEIGHT: f32 = 30.0;
const DATE_SEPARATOR_TEXT_PADDING: f32 = 4.0;
const DATE_SEPARATOR_OPACITY: f32 = 0.75;
const COMPOSER_RADIUS: f32 = 6.0;
const TYPING_AVATAR_SIZE: f32 = 28.0;
const WALLPAPER_CONTENT_PADDING_LEFT: f32 = 3.0;
const WALLPAPER_CONTENT_PADDING_RIGHT: f32 = 3.5;
const WALLPAPER_CONTENT_PADDING_BOTTOM: f32 = 3.5;
const MEMBER_LIST_WIDTH: f32 = 240.0;
const MEMBER_ROW_MAX_WIDTH: f32 = 224.0;
const MEMBER_AVATAR_SIZE: f32 = 36.0;
const MEMBER_ROW_RADIUS: f32 = 8.0;
const OWNER_ICON_SIZE: f32 = 14.0;
const MOCK_MEMBER_NAME_COLOR: &str = "#99aab5";
const MOCK_FONT_URL: &str = "https://fonts.bunny.net/family/rubik";
const MOCK_ACCENT: &str = "#8b5cf6";
const MOCK_SURFACE: &str = "#1e1f22";

struct MockReaction {
    value: &'static str,
    count: u32,
    me: bool,
}

const MOCK_REACTIONS: [MockReaction; 2] = [
    MockReaction {
        value: "🎨",
        count: 3,
        me: true,
    },
    MockReaction {
        value: "🔥",
        count: 1,
        me: false,
    },
];

fn mock_time() -> String {
    let now = Local::now();
    let timestamp = now
        .with_hour(12)
        .and_then(|time| time.with_minute(30))
        .unwrap_or(now);
    mutualzz_i18n::calendar(0, &mutualzz_client::date_format::calendar_time(&timestamp))
}

fn surface_variant(embossed: bool) -> PaperVariant {
    if embossed {
        PaperVariant::Elevation
    } else {
        PaperVariant::Outlined
    }
}

struct PreviewMessage<'a> {
    id: &'static str,
    person: &'a PreviewPerson,
    content: String,
    mentions_you: bool,
    reply: Option<(&'a PreviewPerson, String)>,
    extra: Option<AnyElement>,
    grouped: bool,
    failed: bool,
    show_toolbar: bool,
    gap_after: bool,
}

impl<'a> PreviewMessage<'a> {
    fn new(id: &'static str, person: &'a PreviewPerson, content: String) -> Self {
        Self {
            id,
            person,
            content,
            mentions_you: false,
            reply: None,
            extra: None,
            grouped: false,
            failed: false,
            show_toolbar: false,
            gap_after: true,
        }
    }
}

impl ThemeCreatorPage {
    pub(super) fn preview_user<'state>(
        &self,
        person: &PreviewPerson,
        cx: &'state App,
    ) -> Option<&'state User> {
        let user_id = person.user_id.as_deref()?;
        self.client_state.read(cx).users.get(user_id)
    }

    pub(super) fn preview_markdown(
        &self,
        key: &str,
        content: &str,
        look: MarkdownLook,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let MarkdownLook {
            role,
            level,
            text_color,
        } = look;
        let blocks = parse_markdown_with_role(content, role);
        let users = self.client_state.read(cx).users.clone();
        markdown_renderer(
            &blocks,
            MarkdownContext {
                key,
                rest: &self.rest,
                users: &users,
                member_names: None,
                member_cosmetics: None,
                roles: &[],
                text_color,
                font_weight: None,
                level,
                emoji_only: false,
                font_scale: crate::stores::account_settings_store::messages(cx).chat_font_scale,
                on_open_profile: None,
                block_effect: None,
                block_fill: None,
                line_clamp: role.is_inline().then_some(1),
                line_height: None,
            },
            window,
            cx,
        )
    }

    pub(super) fn preview_header(
        &self,
        data: &PreviewData,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let pinned_popout =
            self.preview_pinned_popout(data.person(PreviewPersonKey::Alice), window, cx);
        let primary_text = cx.theme().typography.colors.primary;
        let channel_name = self.preview_markdown(
            "theme-creator-preview-channel-name",
            &data.channel_name,
            MarkdownLook {
                role: MarkdownRole::Label,
                level: Some(TypographyLevel::LabelSm),
                text_color: primary_text,
            },
            window,
            cx,
        );
        let topic = self.preview_markdown(
            "theme-creator-preview-topic",
            &data.topic,
            MarkdownLook {
                role: MarkdownRole::Channel,
                level: Some(TypographyLevel::BodyMd),
                text_color: primary_text,
            },
            window,
            cx,
        );
        let embossed = paper::prefer_embossed();
        let theme = cx.theme();
        let has_wallpaper = mutualzz_ui::has_wallpaper();
        let divider = wallpaper_divider(theme);
        let neutral = theme.colors.neutral;
        let icon_button = |id: &'static str, icon: IconName, color: Option<Color>| {
            IconButton::new(
                id,
                Icon::new(icon).weight(Weight::Fill),
                IconButtonProps {
                    color: color.map_or(icon_button::default_props(cx).color, Into::into),
                    ..icon_button::default_props(cx)
                },
            )
        };
        let search = ControlledInput::new(
            "theme-creator-preview-search",
            ControlledInputKind::Single(InputProps {
                size: SizeValue::Size(Size::Sm),
                read_only: true,
                ..InputProps::default()
            }),
        )
        .value("")
        .placeholder(t_args(
            "chat:search.placeholder",
            &[("space", &data.space_name)],
        ))
        .end_decorator(Icon::new(IconName::MagnifyingGlass).weight(Weight::Bold));
        paper(
            PaperProps {
                variant: surface_variant(embossed),
                elevation: paper::embossed(5, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_l_0()
        .border_r_0()
        .border_t_0()
        .shadow_none()
        .when(has_wallpaper, |header| {
            header
                .bg(transparent_black())
                .border_b_1()
                .border_color(divider)
        })
        .flex_row()
        .flex_none()
        .items_center()
        .justify_between()
        .p(theme_spacing(2.5))
        .max_h(px(HEADER_MAX_HEIGHT))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(icon_slot(HEADER_ICON_SIZE, Icon::new(IconName::Hash)))
                        .child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .font_weight(gpui::FontWeight::BOLD)
                                .min_w_0()
                                .child(channel_name),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .mx(theme_spacing(TOPIC_DIVIDER_MARGIN))
                                .w(px(1.0))
                                .h(px(HEADER_ICON_SIZE))
                                .bg(with_alpha(neutral, 50)),
                        )
                        .child(div().flex_1().min_w_0().child(topic)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_none()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .relative()
                        .child(icon_button(
                            "theme-creator-preview-pins",
                            IconName::PushPin,
                            None,
                        ))
                        .child(pinned_popout),
                )
                .child(icon_button(
                    "theme-creator-preview-members",
                    IconName::Users,
                    Some(Color::Success),
                ))
                .child(div().w(px(SEARCH_WIDTH)).child(search)),
        )
        .into_any_element()
    }

    fn preview_message(
        &self,
        message: PreviewMessage,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let text_colors = theme.typography.colors;
        let warning = theme.colors.warning;
        let header = !message.grouped;
        let is_mine = match message.person.user_id.as_deref() {
            Some(user_id) => self.account_id(cx).as_deref() == Some(user_id),
            None => message.person.key == PreviewPersonKey::Alice,
        };
        let toolbar = message
            .show_toolbar
            .then(|| self.preview_message_toolbar(message.id, is_mine, header, cx));
        let reply = message
            .reply
            .filter(|_| header)
            .map(|(reply_person, reply_content)| {
                let avatar = user_avatar_without_menu(
                    self.preview_user(reply_person, cx),
                    &self.rest,
                    REPLY_AVATAR_SIZE,
                    false,
                    cx,
                );
                let reply_text = self.preview_markdown(
                    &format!("{}-reply", message.id),
                    &reply_content,
                    MarkdownLook {
                        role: MarkdownRole::Preview,
                        level: Some(TypographyLevel::BodyXs),
                        text_color: text_colors.muted,
                    },
                    window,
                    cx,
                );
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .mb(theme_spacing(REPLY_MARGIN_BOTTOM))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_end()
                            .w(px(REPLY_CONNECTOR_AREA_WIDTH))
                            .pr(px(REPLY_CONNECTOR_PADDING_RIGHT))
                            .child(
                                div()
                                    .mt(px(REPLY_CONNECTOR_HEIGHT / 2.0))
                                    .w(px(REPLY_CONNECTOR_WIDTH))
                                    .h(px(REPLY_CONNECTOR_HEIGHT))
                                    .border_l_2()
                                    .border_t_2()
                                    .rounded_tl(px(REPLY_CONNECTOR_RADIUS))
                                    .border_color(text_colors.muted)
                                    .opacity(REPLY_CONNECTOR_OPACITY),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .min_w_0()
                            .gap(theme_spacing(REPLY_CONTENT_GAP))
                            .child(avatar)
                            .child(
                                div()
                                    .flex_none()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(text_colors.muted)
                                    .child(reply_person.name.clone()),
                            )
                            .child(div().min_w_0().overflow_hidden().child(reply_text)),
                    )
            });
        let avatar = header.then(|| {
            user_avatar_without_menu(
                self.preview_user(message.person, cx),
                &self.rest,
                MESSAGE_AVATAR_SIZE,
                false,
                cx,
            )
        });
        let body = self.preview_markdown(
            message.id,
            &message.content,
            MarkdownLook {
                role: MarkdownRole::Chat,
                level: None,
                text_color: if message.failed {
                    theme.colors.danger
                } else {
                    text_colors.primary
                },
            },
            window,
            cx,
        );
        let layout = message_layout(cx);
        div()
            .flex()
            .flex_col()
            .when(message.gap_after, |group| group.pb(px(layout.group_gap)))
            .child(
                div()
                    .relative()
                    .when(header, |row| row.mt(px(layout.header_margin_top)))
                    .py(px(layout.padding_y))
                    .flex()
                    .flex_col()
                    .when(message.mentions_you, |row| {
                        row.border_l_2().border_color(warning).bg(linear_gradient(
                            MENTION_GRADIENT_ANGLE,
                            linear_color_stop(with_alpha(warning, MENTION_HIGHLIGHT_ALPHA), 0.0),
                            linear_color_stop(transparent_black(), 1.0),
                        ))
                    })
                    .children(toolbar)
                    .children(reply)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .justify_center()
                                    .w(px(MESSAGE_INFO_WIDTH))
                                    .pt(px(MESSAGE_INFO_PADDING_TOP))
                                    .children(avatar),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .pr(theme_spacing(MESSAGE_CONTENT_PADDING_RIGHT))
                                    .when(header, |content| {
                                        content.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(theme_spacing(0.75))
                                                .child(
                                                    div()
                                                        .typography(TypographyLevel::BodyMd)
                                                        .child(message.person.name.clone()),
                                                )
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
                                    })
                                    .child(body)
                                    .children(message.extra),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn preview_reactions(&self, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let primary = theme.colors.primary;
        let neutral = theme.colors.neutral;
        let surface = theme.colors.surface.solid();
        let text_colors = theme.typography.colors;
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .mt(theme_spacing(0.5))
            .gap(theme_spacing(0.75))
            .children(MOCK_REACTIONS.iter().map(|reaction| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .h(px(REACTION_HEIGHT))
                    .px(theme_spacing(2.0))
                    .rounded(px(REACTION_RADIUS))
                    .border_1()
                    .border_color(if reaction.me {
                        primary
                    } else {
                        with_alpha(neutral, 24)
                    })
                    .bg(if reaction.me {
                        with_alpha(primary, 18)
                    } else {
                        with_alpha(surface, 80)
                    })
                    .child(message_reaction_emoji(
                        &ReactionEmoji::Unicode {
                            value: reaction.value.to_owned(),
                        },
                        REACTION_EMOJI_SIZE,
                        &self.rest,
                    ))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(if reaction.me {
                                text_colors.primary
                            } else {
                                text_colors.muted
                            })
                            .child(reaction.count.to_string()),
                    )
            }))
            .into_any_element()
    }

    fn preview_embed(&self, cx: &App) -> AnyElement {
        let embossed = paper::prefer_embossed();
        let theme = cx.theme();
        let primary = theme.colors.primary;
        let secondary = theme.typography.colors.secondary;
        div()
            .pb(theme_spacing(0.25))
            .child(
                paper(
                    PaperProps {
                        variant: surface_variant(embossed),
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_col()
                .w(px(EMBED_WIDTH))
                .max_w_full()
                .rounded(px(EMBED_RADIUS))
                .p(theme_spacing(2.0))
                .gap(theme_spacing(1.0))
                .border_l(px(EMBED_ACCENT_WIDTH))
                .border_color(primary)
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(secondary)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(t("settings:themeCreator.mock.embed.siteName")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(t("settings:themeCreator.mock.embed.title")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(secondary)
                        .line_clamp(4)
                        .child(t("settings:themeCreator.mock.embed.description")),
                ),
            )
            .into_any_element()
    }

    pub(super) fn preview_chat(
        &self,
        data: &PreviewData,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let embossed = paper::prefer_embossed();
        let has_wallpaper = mutualzz_ui::has_wallpaper();
        let composer_elevation = paper::embossed(5, 1);
        let theme = cx.theme().clone();
        let text_colors = theme.typography.colors;
        let alice = data.person(PreviewPersonKey::Alice);
        let bob = data.person(PreviewPersonKey::Bob);
        let charlie = data.person(PreviewPersonKey::Charlie);
        let dana = data.person(PreviewPersonKey::Dana);

        let separator = divider_with_text(
            DividerProps {
                line_color: DividerColor::Typography(TypographyColor::Muted),
                ..DividerProps::default()
            },
            DividerText {
                text: t("chat:dateSeparator.today").into(),
                color: DividerColor::Typography(TypographyColor::Accent),
                padding: DATE_SEPARATOR_TEXT_PADDING,
                level: TypographyLevel::BodySm,
                font_weight: gpui::FontWeight::NORMAL,
            },
            cx,
        )
        .flex_none()
        .w_full()
        .my(theme_spacing(2.0))
        .px(theme_spacing(4.0))
        .opacity(DATE_SEPARATOR_OPACITY);

        let first_message = t("settings:themeCreator.mock.messages.first");
        let announcement = self.preview_message(
            PreviewMessage::new(
                "theme-creator-preview-announcement",
                charlie,
                [
                    format!(
                        "## [effect=glow]{}[/effect]",
                        t("settings:themeCreator.mock.messages.announcement")
                    ),
                    format!(
                        "- {}",
                        t("settings:themeCreator.mock.messages.announcementFirst")
                    ),
                    format!(
                        "- {}",
                        t("settings:themeCreator.mock.messages.announcementSecond")
                    ),
                ]
                .join("\n"),
            ),
            window,
            cx,
        );
        let reactions = self.preview_reactions(cx);
        let first = self.preview_message(
            PreviewMessage {
                extra: Some(reactions),
                ..PreviewMessage::new("theme-creator-preview-first", alice, first_message.clone())
            },
            window,
            cx,
        );
        let embed = self.preview_embed(cx);
        let second = self.preview_message(
            PreviewMessage {
                mentions_you: true,
                reply: Some((alice, first_message.clone())),
                extra: Some(embed),
                ..PreviewMessage::new(
                    "theme-creator-preview-second",
                    bob,
                    format!(
                        "{} {MOCK_FONT_URL}",
                        t("settings:themeCreator.mock.messages.second")
                    ),
                )
            },
            window,
            cx,
        );
        let spoiler = format!(
            "||{}||",
            t("settings:themeCreator.mock.messages.thirdSpoiler")
        );
        let quote = self.preview_message(
            PreviewMessage {
                show_toolbar: true,
                ..PreviewMessage::new(
                    "theme-creator-preview-quote",
                    dana,
                    format!(
                        "> {first_message}\n{}",
                        t_args(
                            "settings:themeCreator.mock.messages.third",
                            &[("spoiler", &spoiler)]
                        )
                    ),
                )
            },
            window,
            cx,
        );
        let accent = format!("`{MOCK_ACCENT}`");
        let code = self.preview_message(
            PreviewMessage {
                gap_after: false,
                ..PreviewMessage::new(
                    "theme-creator-preview-code",
                    alice,
                    format!(
                        "{}\n```css\n--accent: {MOCK_ACCENT};\n--surface: {MOCK_SURFACE};\n```",
                        t_args(
                            "settings:themeCreator.mock.messages.fourth",
                            &[("accent", &accent)]
                        )
                    ),
                )
            },
            window,
            cx,
        );
        let failed = self.preview_message(
            PreviewMessage {
                grouped: true,
                failed: true,
                ..PreviewMessage::new(
                    "theme-creator-preview-failed",
                    alice,
                    t("settings:themeCreator.mock.messages.failed"),
                )
            },
            window,
            cx,
        );
        let layout = message_layout(cx);
        let pinned = div().pb(px(layout.group_gap)).child(
            div()
                .mt(px(layout.header_margin_top))
                .py(px(layout.padding_y))
                .flex()
                .flex_row()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(px(MESSAGE_INFO_WIDTH))
                        .child(icon_slot(
                            SYSTEM_ICON_SIZE,
                            Icon::new(IconName::PushPin).weight(Weight::Fill),
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.secondary)
                        .child(t_args(
                            "chat:system.pinnedMessage",
                            &[("name", &charlie.name)],
                        )),
                ),
        );

        let typing_avatar = user_avatar_without_menu(
            self.preview_user(bob, cx),
            &self.rest,
            TYPING_AVATAR_SIZE,
            false,
            cx,
        );
        let typing = paper(
            PaperProps {
                variant: surface_variant(embossed),
                elevation: composer_elevation,
                ..paper::default_props()
            },
            cx,
        )
        .rounded_t(px(COMPOSER_RADIUS))
        .rounded_b_none()
        .flex_row()
        .items_center()
        .p(theme_spacing(1.25))
        .gap(theme_spacing(0.75))
        .child(typing_avatar)
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .text_color(text_colors.secondary)
                .child(t_args("chat:typing.one", &[("name", &bob.name)])),
        );
        let composer_button = |id: &'static str, icon: IconName| {
            IconButton::new(
                id,
                Icon::new(icon).weight(Weight::Fill),
                IconButtonProps {
                    variant: Variant::Plain,
                    ..icon_button::default_props(cx)
                },
            )
        };
        let composer = paper(
            PaperProps {
                variant: surface_variant(embossed),
                elevation: if has_wallpaper { 0 } else { composer_elevation },
                surface_role: has_wallpaper
                    .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Composer)),
                ..paper::default_props()
            },
            cx,
        )
        .rounded_t_none()
        .rounded_b(px(COMPOSER_RADIUS))
        .p(theme_spacing(1.75))
        .flex_row()
        .items_center()
        .child(div().mr(theme_spacing(2.5)).child(composer_button(
            "theme-creator-preview-plus",
            IconName::Plus,
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .p(px(4.0))
                .typography(TypographyLevel::BodyMd)
                .text_color(text_colors.muted)
                .opacity(0.75)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(t_args(
                    "chat:composer.placeholder.channel",
                    &[("channel", &data.channel_name)],
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.75))
                .child(composer_button(
                    "theme-creator-preview-sticker",
                    IconName::Sticker,
                ))
                .child(composer_button("theme-creator-preview-gif", IconName::Gif))
                .child(composer_button(
                    "theme-creator-preview-emoji",
                    IconName::Smiley,
                )),
        );

        paper(
            PaperProps {
                variant: surface_variant(embossed),
                elevation: 0,
                surface_role: has_wallpaper
                    .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Content)),
                ..paper::default_props()
            },
            cx,
        )
        .border_l_0()
        .border_r_0()
        .border_b_0()
        .rounded_none()
        .relative()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .when(has_wallpaper, |chat| {
            chat.pl(theme_spacing(WALLPAPER_CONTENT_PADDING_LEFT))
                .pr(theme_spacing(WALLPAPER_CONTENT_PADDING_RIGHT))
                .pb(theme_spacing(WALLPAPER_CONTENT_PADDING_BOTTOM))
        })
        .child(
            div()
                .id("theme-creator-preview-messages")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_x_hidden()
                .overflow_y_scroll()
                .track_scroll(&self.preview_scroll)
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .child(separator)
                        .child(announcement)
                        .child(first)
                        .child(second)
                        .child(pinned)
                        .child(quote)
                        .child(code)
                        .child(failed)
                        .child(div().flex_none().h(px(LIST_FOOTER_HEIGHT))),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .when(!has_wallpaper, |stack| {
                    stack
                        .ml(theme_spacing(1.25))
                        .mr(theme_spacing(1.75))
                        .mb(theme_spacing(3.5))
                })
                .child(typing)
                .child(composer),
        )
        .into_any_element()
    }

    pub(super) fn preview_member_list(&self, data: &PreviewData, cx: &App) -> AnyElement {
        let embossed = paper::prefer_embossed();
        let theme = cx.theme().clone();
        let cut_color = theme.colors.surface.solid();
        let groups = [("chat:online", true), ("chat:offline", false)]
            .into_iter()
            .filter_map(|(label_key, online)| {
                let members: Vec<&PreviewPerson> = data
                    .people
                    .iter()
                    .filter(|person| person.is_online() == online)
                    .collect();
                if members.is_empty() {
                    return None;
                }
                let rows = members.into_iter().map(|person| {
                    let name_color = person
                        .role_color
                        .as_deref()
                        .map(hex)
                        .unwrap_or_else(|| hex(MOCK_MEMBER_NAME_COLOR));
                    let avatar = user_avatar_with_badge_without_menu(
                        self.preview_user(person, cx),
                        &self.rest,
                        MEMBER_AVATAR_SIZE,
                        false,
                        AvatarBadge {
                            member_cosmetics: None,
                            member_avatar: None,
                            status: &person.status,
                            cut_color,
                            show_offline: false,
                        },
                        cx,
                    );
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .w_full()
                        .max_w(px(MEMBER_ROW_MAX_WIDTH))
                        .p(theme_spacing(1.0))
                        .gap(theme_spacing(1.75))
                        .rounded(px(MEMBER_ROW_RADIUS))
                        .when(!online, |row| row.opacity(0.5))
                        .child(avatar)
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .flex_1()
                                .min_w_0()
                                .gap(theme_spacing(0.75))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .typography(TypographyLevel::LabelSm)
                                        .text_color(name_color)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(person.name.clone()),
                                )
                                .when(person.is_owner, |row| {
                                    row.child(icon_slot(
                                        OWNER_ICON_SIZE,
                                        Icon::new(IconName::CrownSimple)
                                            .weight(Weight::Fill)
                                            .color(theme.colors.warning),
                                    ))
                                }),
                        )
                });
                let count = data
                    .people
                    .iter()
                    .filter(|person| person.is_online() == online)
                    .count();
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().pt(theme_spacing(6.0)).px(theme_spacing(2.0)).child(
                            list_section_header(
                                SharedString::from(format!("theme-creator-preview-{label_key}")),
                                format!("{} - {count}", t(label_key)),
                                true,
                                |_window, _cx| {},
                            ),
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .px(theme_spacing(2.0))
                                .gap(theme_spacing(1.25))
                                .children(rows),
                        ),
                )
            });
        paper(
            PaperProps {
                variant: surface_variant(embossed),
                elevation: 0,
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_r_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .w(px(MEMBER_LIST_WIDTH))
        .overflow_hidden()
        .children(groups)
        .into_any_element()
    }
}
