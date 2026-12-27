use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, BoxShadow, MouseButton, MouseDownEvent, SharedString, Window, div, point,
    prelude::*, px,
};
use mutualzz_protocol::{ProfileBlock, ProfileBlockContent};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::profile_block_style::{
    ProfileBlockAppearanceInput, profile_block_appearance_style,
    resolve_profile_block_corner_radius, supports_profile_block_font,
    supports_profile_block_padding, supports_profile_block_text_align,
};
use mutualzz_ui_core::profile_canvas::{
    BlockRect, CanvasRect, ProfileBlockKind, align_rect_to_pixels,
    is_profile_block_not_shown_on_desktop, percent_to_pixels, profile_block_rotation,
};
use mutualzz_ui_core::{parse_css_color, with_alpha};

use crate::components::markdown::text_effect::TextEffectKind;
use crate::components::profile::blocks::activity::{ActivityOptions, activity_block};
use crate::components::profile::blocks::connections::connections_block;
use crate::components::profile::blocks::countdown::countdown_block;
use crate::components::profile::blocks::divider::divider_block;
use crate::components::profile::blocks::draw::draw_block;
use crate::components::profile::blocks::embed::embed_block;
use crate::components::profile::blocks::gallery::gallery_block;
use crate::components::profile::blocks::header::{HeaderContent, header_block};
use crate::components::profile::blocks::image::{ImageFields, image_block};
use crate::components::profile::blocks::links::links_block;
use crate::components::profile::blocks::music::{MusicFields, music_block};
use crate::components::profile::blocks::mutual::mutual_block;
use crate::components::profile::blocks::now_playing::{listening_activity, now_playing_block};
use crate::components::profile::blocks::quote::{QuoteContent, quote_block};
use crate::components::profile::blocks::roles::roles_block;
use crate::components::profile::blocks::sticker::sticker_block;
use crate::components::profile::blocks::text::text_block;
use crate::components::profile::blocks::{
    BlockContext, BlockFrame, BlockScale, BlockShadow, BlockTextAlign, BlockTextEffect,
};

const EDITOR_HIDDEN_OPACITY: f32 = 0.35;
const SELECTION_OUTLINE_WIDTH: f32 = 2.0;
const SELECTION_OUTLINE_INSET: f32 = 4.0;

pub type BlockPointerHandler = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

pub struct BlockEditing {
    pub selected: bool,
    pub on_mouse_down: BlockPointerHandler,
    pub on_right_click: BlockPointerHandler,
    pub handles: Option<AnyElement>,
}

const ENTRANCE_DURATION: Duration = Duration::from_millis(450);
const ENTRANCE_SLIDE_DISTANCE: f32 = 24.0;
const ENTRANCE_ZOOM_START: f32 = 0.9;
const ENTRANCE_BLUR_START: f32 = 8.0;
const ENTRANCE_FLIP_START_DEGREES: f32 = 60.0;
const ENTRANCE_FLIP_PERSPECTIVE: f32 = 800.0;
const ENTRANCE_VIEWPORT_AMOUNT: f32 = 0.2;
const EASE_OUT: (f32, f32, f32, f32) = (0.0, 0.0, 0.58, 1.0);

#[derive(Default)]
struct EntranceState {
    started_at: Option<Instant>,
}

fn block_content(
    block: &ProfileBlock,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    Some(match &block.content {
        ProfileBlockContent::Divider { style } => divider_block(style.as_deref(), frame),
        ProfileBlockContent::Text { content } => text_block(
            content,
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Quote {
            content,
            variant,
            attribution,
        } => quote_block(
            QuoteContent {
                content,
                variant: variant.as_deref(),
                attribution: attribution.as_deref(),
                background_color: block.background_color.as_deref(),
            },
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Image {
            src,
            object_fit,
            focus_x,
            focus_y,
            zoom,
            ..
        } => image_block(
            ImageFields {
                source: src,
                object_fit: object_fit.as_deref(),
                crop: mutualzz_client::profile::image::ProfileImageCrop::from_block(
                    *focus_x, *focus_y, *zoom,
                ),
            },
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Sticker { expression_id } => sticker_block(
            expression_id,
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Countdown { target_at, title } => countdown_block(
            target_at,
            title.as_deref(),
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Links { links } => {
            links_block(links, block.background_color.as_deref(), frame, context, cx)
        }
        ProfileBlockContent::Header {
            banner_height,
            banner_focus_y,
        } => header_block(
            HeaderContent {
                banner_height: *banner_height,
                banner_focus_y: *banner_focus_y,
                background_color: block.background_color.clone(),
            },
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Roles { max_roles } => roles_block(
            *max_roles,
            block.background_color.as_deref(),
            frame,
            context,
            cx,
        ),
        ProfileBlockContent::Mutual { mode, max_items } => mutual_block(
            mode,
            *max_items,
            block.background_color.as_deref(),
            frame,
            context,
            cx,
        ),
        ProfileBlockContent::Connections {} => connections_block(
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Activity {
            show_custom_status,
            show_playing,
            show_listening,
        } => activity_block(
            ActivityOptions {
                show_custom_status: *show_custom_status,
                show_playing: *show_playing,
                show_listening: *show_listening,
            },
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Music {
            title,
            artists,
            image,
            preview_url,
            track_url,
            track,
            youtube_url,
            audio_hash,
            spotify_url: Some(spotify_url),
            ..
        } if audio_hash.is_none() && track.is_none() && youtube_url.is_none() => {
            return crate::components::profile::blocks::embed::spotify_music_block(
                spotify_url.as_str(),
                block.background_color.as_deref(),
                frame,
                context,
                cx,
            );
        }
        ProfileBlockContent::Music {
            title,
            artists,
            image,
            preview_url,
            track_url,
            track,
            youtube_url,
            audio_hash,
            ..
        } => music_block(
            MusicFields {
                title: title.as_deref(),
                artists: artists.as_deref(),
                image: image.as_deref(),
                preview_url: preview_url.as_deref(),
                track_url: track_url.as_deref(),
                track: track.as_ref(),
                youtube_url: youtube_url.as_deref(),
                audio_hash: audio_hash.as_deref(),
            },
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::Draw { svg_data, .. } => draw_block(
            svg_data.as_deref(),
            block.background_color.as_deref(),
            frame,
            context,
            cx,
        ),
        ProfileBlockContent::Embed { kind, url } => {
            return embed_block(
                kind,
                url.as_deref(),
                block.background_color.as_deref(),
                frame,
                context,
                cx,
            );
        }
        ProfileBlockContent::Gallery { images, layout } => gallery_block(
            images,
            layout.as_deref(),
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
        ProfileBlockContent::NowPlaying { .. } => now_playing_block(
            block.background_color.as_deref(),
            frame,
            context,
            window,
            cx,
        ),
    })
}

pub fn profile_block_renderer(
    block: &ProfileBlock,
    canvas: CanvasRect,
    scale: BlockScale,
    context: &BlockContext,
    editing: Option<BlockEditing>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if editing.is_none()
        && let ProfileBlockContent::NowPlaying {
            hide_when_idle: Some(true),
        } = &block.content
        && listening_activity(context, cx).is_none()
    {
        return None;
    }
    let type_name = block.content.type_name();
    let appearance = block.appearance.as_ref();
    let input = appearance.map(|appearance| ProfileBlockAppearanceInput {
        border_width: appearance.border_width,
        border_style: appearance.border_style.as_deref(),
        border_color: appearance.border_color.as_deref(),
        shadow: appearance.shadow.as_deref(),
        shadow_color: appearance.shadow_color.as_deref(),
        opacity: appearance.opacity,
        blur: appearance.blur,
        padding: appearance.padding,
        text_align: appearance.text_align.as_deref(),
    });
    let neutral = cx.theme().colors.neutral;
    let style = profile_block_appearance_style(input.as_ref(), "");
    let corner_radius = resolve_profile_block_corner_radius(type_name, block.corner_radius) as f32;
    let text_align = supports_profile_block_text_align(type_name)
        .then(|| appearance.and_then(|appearance| appearance.text_align.as_deref()))
        .flatten()
        .and_then(|align| match align {
            "center" => Some(BlockTextAlign::Center),
            "right" => Some(BlockTextAlign::Right),
            "left" => Some(BlockTextAlign::Left),
            _ => None,
        });
    let frame = BlockFrame {
        scale,
        corner_radius,
        padding: style
            .padding
            .filter(|_| supports_profile_block_padding(type_name))
            .map(|padding| padding as f32),
        glass: style.glass,
        hide_outline: appearance
            .and_then(|appearance| appearance.hide_outline)
            .unwrap_or(false),
        glass_blur: style.backdrop_blur.map(|blur| blur as f32),
        text_align,
        rotation: ProfileBlockKind::from_type_name(type_name)
            .map(|kind| profile_block_rotation(kind, block.rotation) as f32)
            .filter(|degrees| *degrees != 0.0),
        border: style.border.as_ref().map(|border| {
            (
                f32::from(scale.px(border.width as f32)),
                parse_css_color(&border.color).unwrap_or(neutral),
                border.style != "solid",
            )
        }),
        shadow: style.shadow.as_ref().and_then(|shadow| {
            let color = parse_css_color(&shadow.color)?;
            Some(BlockShadow {
                offset_y: scale.px(shadow.offset_y as f32),
                blur: scale.px(shadow.blur as f32),
                spread: scale.px(shadow.spread as f32),
                color: with_alpha(color, shadow.alpha_percent),
            })
        }),
        text_effect: matches!(type_name, "text" | "quote")
            .then(|| appearance)
            .flatten()
            .and_then(|appearance| {
                let kind = TextEffectKind::from_name(appearance.text_effect.as_deref()?)?;
                Some(BlockTextEffect {
                    kind,
                    color: appearance
                        .text_effect_color
                        .as_deref()
                        .and_then(parse_css_color),
                })
            }),
    };
    let rotated = frame.rotation.is_some();
    let content = block_content(block, &frame, context, window, cx)?;
    let rect = percent_to_pixels(
        BlockRect {
            x: block.x,
            y: block.y,
            width: block.width,
            height: block.height,
        },
        canvas,
    );
    let rect = if rotated {
        rect
    } else {
        align_rect_to_pixels(rect, f64::from(scale.0 * window.scale_factor()))
    };
    let block_font = supports_profile_block_font(type_name)
        .then(|| appearance.and_then(|appearance| appearance.font.as_deref()))
        .flatten()
        .and_then(|font| {
            crate::stores::font_store::resolved_family(Some(font), Some(context.owner_id), cx)
        });
    let shadow = frame.shadow.map(|shadow| BoxShadow {
        color: shadow.color,
        offset: point(scale.px(0.0), shadow.offset_y),
        blur_radius: shadow.blur,
        spread_radius: shadow.spread,
        inset: false,
    });
    let entrance = appearance
        .and_then(|appearance| appearance.entrance.as_deref())
        .filter(|_| !mutualzz_ui::reduced_motion() && editing.is_none())
        .map(str::to_owned);
    let entrance_state = entrance.as_ref().map(|_| {
        window.use_keyed_state(
            SharedString::from(format!("{}-entrance", context.key)),
            cx,
            |_window, _cx| EntranceState::default(),
        )
    });
    let entrance_progress = entrance_state.as_ref().map(|state| {
        let progress = state.read(cx).started_at.map_or(0.0, |started_at| {
            (started_at.elapsed().as_secs_f32() / ENTRANCE_DURATION.as_secs_f32()).min(1.0)
        });
        if state.read(cx).started_at.is_some() && progress < 1.0 {
            window.request_animation_frame();
        }
        mutualzz_ui::cubic_bezier(EASE_OUT, progress)
    });
    let (offset_x, offset_y) = match (entrance.as_deref(), entrance_progress) {
        (Some(kind), Some(progress)) => {
            let remaining = ENTRANCE_SLIDE_DISTANCE * (1.0 - progress);
            match kind {
                "slide" => (0.0, remaining),
                "slideDown" => (0.0, -remaining),
                "slideLeft" => (-remaining, 0.0),
                "slideRight" => (remaining, 0.0),
                _ => (0.0, 0.0),
            }
        }
        _ => (0.0, 0.0),
    };
    let entrance_scale = match (entrance.as_deref(), entrance_progress) {
        (Some("zoom"), Some(progress)) => {
            ENTRANCE_ZOOM_START + (1.0 - ENTRANCE_ZOOM_START) * progress
        }
        _ => 1.0,
    };
    let entrance_blur = match (entrance.as_deref(), entrance_progress) {
        (Some("blur"), Some(progress)) if progress > 0.0 => ENTRANCE_BLUR_START * (1.0 - progress),
        _ => 0.0,
    };
    let entrance_tilt = match (entrance.as_deref(), entrance_progress) {
        (Some("flip"), Some(progress)) if progress > 0.0 => {
            ENTRANCE_FLIP_START_DEGREES * (1.0 - progress)
        }
        _ => 0.0,
    };
    let editor_hidden_opacity = if editing.is_some()
        && is_profile_block_not_shown_on_desktop(
            block.hidden,
            block.visibility.as_deref(),
            block.hidden_on_desktop,
        ) {
        EDITOR_HIDDEN_OPACITY
    } else {
        1.0
    };
    let block_opacity = editor_hidden_opacity * style.opacity.map_or(1.0, |opacity| opacity as f32);
    let shell_opacity = match entrance_progress {
        Some(progress) => Some(block_opacity * progress),
        None => (block_opacity < 1.0).then_some(block_opacity),
    };
    let entrance_watcher = entrance_state
        .filter(|state| state.read(cx).started_at.is_none())
        .map(|state| {
            gpui::canvas(
                move |bounds, window, cx| {
                    let visible = bounds.intersect(&window.content_mask().bounds);
                    let block_area = f32::from(bounds.size.width) * f32::from(bounds.size.height);
                    let visible_area = f32::from(visible.size.width).max(0.0)
                        * f32::from(visible.size.height).max(0.0);
                    if block_area > 0.0 && visible_area / block_area >= ENTRANCE_VIEWPORT_AMOUNT {
                        state.update(cx, |state, _cx| {
                            state.started_at.get_or_insert_with(Instant::now);
                        });
                        window.refresh();
                    }
                },
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .inset_0()
        });
    let border = style.border.as_ref().map(|border| {
        (
            border.width as f32,
            border.style.clone(),
            parse_css_color(&border.color).unwrap_or(neutral),
        )
    });
    let radius = frame.radius();
    let (selected, locked, handles, on_mouse_down, on_right_click) = match editing {
        Some(editing) => (
            editing.selected,
            block.locked == Some(true),
            editing.handles,
            Some(editing.on_mouse_down),
            Some(editing.on_right_click),
        ),
        None => (false, false, None, None, None),
    };
    let shell = div()
        .relative()
        .size_full()
        .flex()
        .min_w_0()
        .when(!rotated, |shell| shell.overflow_hidden().rounded(radius))
        .when_some(shadow.filter(|_| !rotated), |shell, shadow| {
            shell.shadow(vec![shadow])
        })
        .when_some(
            border.filter(|_| !rotated),
            |shell, (width, border_style, color)| {
                shell
                    .border(scale.px(width))
                    .border_color(color)
                    .when(border_style != "solid", |shell| shell.border_dashed())
            },
        )
        .when_some(block_font, |shell, font| shell.font_family(font))
        .when(entrance_blur > 0.0, |shell| {
            shell.filter_blur(scale.px(entrance_blur))
        })
        .when(entrance_tilt > 0.0, |shell| {
            shell.perspective_tilt(entrance_tilt, scale.px(ENTRANCE_FLIP_PERSPECTIVE))
        })
        .child(content)
        .children(entrance_watcher)
        .children(handles);
    let primary = cx.theme().colors.primary;
    Some(
        div()
            .id(SharedString::from(format!("{}-shell", context.key)))
            .absolute()
            .left(scale.px(rect.left as f32 + offset_x))
            .top(scale.px(rect.top as f32 + offset_y))
            .w(scale.px(rect.width as f32))
            .h(scale.px(rect.height as f32))
            .when_some(shell_opacity, |outer, opacity| outer.opacity(opacity))
            .when(entrance_scale < 1.0, |outer| outer.scale(entrance_scale))
            .when(locked, |outer| outer.cursor_default())
            .when_some(on_mouse_down, |outer, handler| {
                outer.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            })
            .when_some(on_right_click, |outer, handler| {
                outer.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            })
            .child(shell)
            .when(selected, |outer| {
                outer.child(
                    div()
                        .absolute()
                        .top(-px(SELECTION_OUTLINE_INSET))
                        .left(-px(SELECTION_OUTLINE_INSET))
                        .right(-px(SELECTION_OUTLINE_INSET))
                        .bottom(-px(SELECTION_OUTLINE_INSET))
                        .rounded(radius + px(SELECTION_OUTLINE_INSET))
                        .border(px(SELECTION_OUTLINE_WIDTH))
                        .border_color(primary),
                )
            })
            .into_any_element(),
    )
}
