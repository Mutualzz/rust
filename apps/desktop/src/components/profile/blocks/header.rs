use gpui::{
    AnyElement, App, FontWeight, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use mutualzz_ui::{ActiveTheme, PaperProps};
use mutualzz_ui_core::{parse_css_color, with_alpha};

use super::{BlockContext, BlockFrame, element_key, profile_markdown};
use crate::components::paper::{self, paper};
use crate::components::profile::display_name::profile_display_name;
use crate::components::user::user_avatar::{AvatarBadge, profile_avatar_with_badge};
use crate::components::user::user_badges::user_badges;

const AVATAR_SIZE: f32 = 72.0;
const DEFAULT_BANNER_HEIGHT: f64 = 58.0;
const DEFAULT_BANNER_FOCUS_Y: f64 = 50.0;
const BANNER_MIN_HEIGHT: f32 = 64.0;
const BADGE_SIZE: f32 = 22.0;
const HEADER_MAX_BADGES: usize = 8;
const NAME_LINE_HEIGHT: f32 = 1.25;
const BIO_MARGIN_TOP: f32 = 1.0;
const SCRIM_SURFACE_ALPHA: u8 = 72;
const SCRIM_BORDER_ALPHA: u8 = 15;
const SCRIM_RADIUS: f32 = 10.0;
const PAPER_ELEVATION: i8 = 1;
const PAPER_ELEVATION_EMBOSSED: i8 = 5;

pub struct HeaderContent {
    pub banner_height: Option<f64>,
    pub banner_focus_y: Option<f64>,
    pub background_color: Option<String>,
}

pub fn header_block(
    header: HeaderContent,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let theme = cx.theme().clone();
    let owner = context.owner;
    let profile = context.profile;
    let banner_url = profile.banner.as_deref().map(|hash| {
        context
            .rest
            .profile_banner_url(&owner.id, hash, 1024, !mutualzz_ui::reduced_motion())
    });
    let bio = profile.bio.clone().filter(|bio| !bio.is_empty());
    let pronouns = match context.pronouns_override {
        Some(pronouns) => pronouns.map(str::to_owned),
        None => owner.pronouns.clone().or_else(|| profile.pronouns.clone()),
    }
    .filter(|pronouns| !pronouns.is_empty());
    let banner_height = header.banner_height.unwrap_or(DEFAULT_BANNER_HEIGHT) as f32;
    let focus_y =
        (header.banner_focus_y.unwrap_or(DEFAULT_BANNER_FOCUS_Y) as f32 / 100.0).clamp(0.0, 1.0);
    let banner_box = window.use_keyed_state(
        element_key(context, "header-banner-box"),
        cx,
        |_window, _cx| None::<gpui::Size<gpui::Pixels>>,
    );
    let measured_box = *banner_box.read(cx);
    let image_size = banner_url
        .as_deref()
        .and_then(|url| super::image_pixel_size(url, window, cx));
    let accent = owner.accent_color.as_deref().and_then(parse_css_color);
    let background = header
        .background_color
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color);
    let avatar_size = AVATAR_SIZE * scale.0;
    let overlap = scale.px(AVATAR_SIZE / 2.0);
    let muted = theme.typography.colors.muted;
    let name_font = profile
        .display_name_style
        .as_ref()
        .and_then(|style| style.font.as_deref())
        .and_then(|font| {
            crate::stores::font_store::resolved_family(Some(font), Some(&owner.id), cx)
        });
    let title_size = scale.font_title();
    let name = profile_display_name(
        context
            .display_name_override
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| owner.display_name()),
        profile.display_name_style.as_ref(),
        Some(context.opened_at),
        None,
        move || {
            div()
                .text_size(title_size)
                .line_height(gpui::relative(NAME_LINE_HEIGHT))
                .font_weight(FontWeight::MEDIUM)
                .when_some(name_font.clone(), |name, font| name.font_family(font))
        },
        window,
        cx,
    );
    let bio_element = bio.map(|bio| {
        div()
            .id(element_key(context, "header-bio"))
            .flex_1()
            .min_h_0()
            .mt(scale.spacing(BIO_MARGIN_TOP))
            .overflow_y_scroll()
            .text_size(scale.font_sm())
            .child(profile_markdown(
                &bio,
                &element_key(context, "header-bio-text"),
                scale.font_sm(),
                None,
                context,
                window,
                cx,
            ))
    });
    let badges = user_badges(
        &element_key(context, "header-badges"),
        owner,
        profile.badge_settings.as_ref(),
        BADGE_SIZE * scale.0,
        HEADER_MAX_BADGES,
        context.rest,
    );
    let avatar = profile_avatar_with_badge(
        Some(owner),
        context.rest,
        avatar_size,
        context.avatar_hash_override,
        AvatarBadge {
            member_cosmetics: None,
            member_avatar: None,
            status: context.status,
            cut_color: theme.colors.surface.solid(),
            show_offline: false,
        },
        cx,
    );
    super::without_outline(
        paper(
            PaperProps {
                elevation: paper::embossed(PAPER_ELEVATION_EMBOSSED, PAPER_ELEVATION),
                ..paper::default_props()
            },
            cx,
        ),
        frame,
    )
    .relative()
    .flex_col()
    .size_full()
    .overflow_hidden()
    .rounded(frame.radius())
    .children(background.map(|background| div().absolute().inset_0().bg(background)))
    .child(
        div()
            .relative()
            .flex()
            .flex_none()
            .w_full()
            .h(gpui::relative(banner_height / 100.0))
            .min_h(scale.px(BANNER_MIN_HEIGHT))
            .overflow_hidden()
            .when(banner_url.is_none(), |banner| {
                banner.when_some(accent, |banner, accent| banner.bg(accent))
            })
            .on_children_prepainted(move |bounds, _window, cx| {
                if let Some(bounds) = bounds.first() {
                    let size = bounds.size;
                    banner_box.update(cx, |box_size, _cx| *box_size = Some(size));
                }
            })
            .child(div().absolute().inset_0())
            .children(banner_url.map(|url| {
                match (measured_box, image_size) {
                    (Some(box_size), Some((image_width, image_height))) => {
                        let box_width = f32::from(box_size.width);
                        let box_height = f32::from(box_size.height);
                        let cover = (box_width / image_width).max(box_height / image_height);
                        let width = image_width * cover;
                        let height = image_height * cover;
                        img(url)
                            .absolute()
                            .left(px((box_width - width) / 2.0))
                            .top(px((box_height - height) * focus_y))
                            .w(px(width))
                            .h(px(height))
                            .object_fit(ObjectFit::Fill)
                            .into_any_element()
                    }
                    _ => img(url)
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                }
            })),
    )
    .child(
        div()
            .relative()
            .flex()
            .flex_row()
            .items_start()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(scale.spacing(1.5))
            .px(scale.spacing(2.0))
            .pb(scale.spacing(1.5))
            .mt(-overlap)
            .child(div().flex_none().child(avatar))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .pt(overlap)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_h_0()
                            .px(scale.spacing(1.25))
                            .py(scale.spacing(1.0))
                            .rounded(scale.px(SCRIM_RADIUS))
                            .bg(with_alpha(
                                theme.colors.surface.solid(),
                                SCRIM_SURFACE_ALPHA,
                            ))
                            .backdrop_blur(scale.px(super::SCRIM_BACKDROP_BLUR))
                            .backdrop_saturate(super::SCRIM_BACKDROP_SATURATION)
                            .border_1()
                            .border_color(with_alpha(theme.colors.neutral, SCRIM_BORDER_ALPHA))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(scale.spacing(0.75))
                                    .min_w_0()
                                    .child(name)
                                    .children(pronouns.map(|pronouns| {
                                        div()
                                            .flex()
                                            .gap(scale.spacing(0.75))
                                            .text_size(scale.font_sm())
                                            .line_height(gpui::relative(NAME_LINE_HEIGHT))
                                            .text_color(muted)
                                            .child("\u{b7}")
                                            .child(SharedString::from(pronouns))
                                    })),
                            )
                            .children(badges)
                            .children(bio_element),
                    ),
            ),
    )
    .into_any_element()
}
