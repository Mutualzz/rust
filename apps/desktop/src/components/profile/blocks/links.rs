use gpui::{
    AnyElement, App, FontWeight, Hsla, SharedString, div, hsla, linear_color_stop, linear_gradient,
    prelude::*,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::profile::link::{
    ProfileLinkKind, ResolvedProfileUrl, format_profile_url_label, needs_profile_link_title,
    platform_color, resolve_profile_url,
};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_i18n::t;
use mutualzz_protocol::ProfileLinkItem;
use mutualzz_ui_core::parse_css_color;

use super::{BlockContext, BlockFrame, block_surface, element_key};
use crate::stores::query_client;

const LINK_TITLE_QUERY: &str = "profile-link-title";
const LINK_TITLE_GC: std::time::Duration = std::time::Duration::from_secs(30 * 60);

const PAPER_ELEVATION: i8 = 1;
const EMPTY_OPACITY: f32 = 0.55;
const ROW_GAP: f32 = 2.5;
const ROW_PADDING_Y: f32 = 2.0;
const ROW_PADDING_X: f32 = 2.5;
const ROW_RADIUS: f32 = 10.0;
const ICON_BOX: f32 = 32.0;
const ICON_BOX_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 18.0;
const OPEN_ICON_SIZE: f32 = 14.0;
const SUBTITLE_OPACITY: f32 = 0.65;

fn alpha_byte(color: Hsla, byte: u8) -> Hsla {
    Hsla {
        a: f32::from(byte) / 255.0,
        ..color
    }
}

pub(crate) fn kind_icon(kind: ProfileLinkKind) -> IconName {
    match kind {
        ProfileLinkKind::Youtube => IconName::YoutubeLogo,
        ProfileLinkKind::Twitch => IconName::TwitchLogo,
        ProfileLinkKind::Spotify => IconName::SpotifyLogo,
        ProfileLinkKind::Soundcloud => IconName::SoundcloudLogo,
        ProfileLinkKind::Apple => IconName::AppleLogo,
        ProfileLinkKind::Deezer | ProfileLinkKind::Bandcamp => IconName::MusicNotes,
        ProfileLinkKind::Github => IconName::GithubLogo,
        ProfileLinkKind::Discord => IconName::DiscordLogo,
        ProfileLinkKind::Twitter => IconName::TwitterLogo,
        ProfileLinkKind::Instagram => IconName::InstagramLogo,
        ProfileLinkKind::Tiktok => IconName::TiktokLogo,
        ProfileLinkKind::Linkedin => IconName::LinkedinLogo,
        ProfileLinkKind::Reddit => IconName::RedditLogo,
        ProfileLinkKind::Linktree => IconName::LinktreeLogo,
        ProfileLinkKind::Website => IconName::Globe,
    }
}

fn link_row(
    index: usize,
    link: &ProfileLinkItem,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let resolved = resolve_profile_url(&link.url);
    let label = link_display_label(link, resolved.as_ref(), context, cx);
    let kind = resolved
        .as_ref()
        .map_or(ProfileLinkKind::Website, |resolved| resolved.kind);
    let accent =
        parse_css_color(platform_color(kind)).unwrap_or_else(|| hsla(0.66, 0.85, 0.65, 1.0));
    let subtitle = resolved.as_ref().map(format_profile_url_label);
    let url = link.url.clone();
    let white = hsla(0.0, 0.0, 1.0, 1.0);
    let resting = linear_gradient(
        90.0,
        linear_color_stop(alpha_byte(accent, 0x18), 0.0),
        linear_color_stop(Hsla { a: 0.04, ..white }, 1.0),
    );
    let hovered = linear_gradient(
        90.0,
        linear_color_stop(alpha_byte(accent, 0x28), 0.0),
        linear_color_stop(Hsla { a: 0.08, ..white }, 1.0),
    );
    let hover_border = alpha_byte(accent, 0x88);
    div()
        .id(element_key(context, &format!("link-{index}")))
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(scale.spacing(ROW_GAP))
        .py(scale.spacing(ROW_PADDING_Y))
        .px(scale.spacing(ROW_PADDING_X))
        .rounded(scale.px(ROW_RADIUS))
        .cursor_pointer()
        .bg(resting)
        .border_1()
        .border_color(alpha_byte(accent, 0x44))
        .hover(move |style| style.bg(hovered).border_color(hover_border))
        .on_click(move |_event, window, cx| {
            crate::components::open_link::open_link(&url, window, cx)
        })
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(scale.px(ICON_BOX))
                .rounded(scale.px(ICON_BOX_RADIUS))
                .bg(alpha_byte(accent, 0x22))
                .border_1()
                .border_color(alpha_byte(accent, 0x55))
                .child(
                    Icon::new(kind_icon(kind))
                        .weight(Weight::Fill)
                        .size(scale.px(ICON_SIZE))
                        .text_color(accent),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(scale.font_sm())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(SharedString::from(label)),
                )
                .children(subtitle.map(|subtitle| {
                    div()
                        .text_size(scale.font_xs())
                        .opacity(SUBTITLE_OPACITY)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(subtitle)
                })),
        )
        .child(
            div().flex_none().opacity(SUBTITLE_OPACITY).child(
                Icon::new(IconName::ArrowSquareOut)
                    .size(scale.px(OPEN_ICON_SIZE))
                    .text_color(accent),
            ),
        )
        .into_any_element()
}

fn link_display_label(
    link: &ProfileLinkItem,
    resolved: Option<&ResolvedProfileUrl>,
    context: &BlockContext,
    cx: &mut App,
) -> String {
    let Some(resolved) =
        resolved.filter(|resolved| needs_profile_link_title(&link.label, resolved))
    else {
        return link.label.clone();
    };
    let key = QueryKey::new([LINK_TITLE_QUERY, link.url.as_str()]);
    let rest = context.rest.clone();
    let url = link.url.clone();
    query_client::ensure(
        &key,
        QueryOptions {
            stale_time: std::time::Duration::MAX,
            gc_time: LINK_TITLE_GC,
            retry: 0,
            refetch_after_error: false,
        },
        move || {
            let rest = rest.clone();
            let url = url.clone();
            async move { rest.profile_link_title(&url).await }
        },
        cx,
    );
    query_client::data::<Option<String>>(&key, cx)
        .and_then(Clone::clone)
        .unwrap_or_else(|| resolved.label.clone())
}

pub fn links_block(
    links: &[ProfileLinkItem],
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let visible: Vec<&ProfileLinkItem> = links
        .iter()
        .filter(|link| !link.label.trim().is_empty() && !link.url.trim().is_empty())
        .collect();
    let rows: Vec<AnyElement> = visible
        .iter()
        .enumerate()
        .map(|(index, link)| link_row(index, link, frame, context, cx))
        .collect();
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .id(element_key(context, "links-scroll"))
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .gap(scale.spacing(0.75))
                .p(frame.padding_or(1.25))
                .overflow_y_scroll()
                .when(visible.is_empty(), |list| {
                    list.child(
                        div()
                            .text_size(scale.font_sm())
                            .opacity(EMPTY_OPACITY)
                            .child(t("settings:profile.blocks.addLinksInInspector")),
                    )
                })
                .children(rows),
        )
        .into_any_element()
}
