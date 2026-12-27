use gpui::{
    AnyElement, App, BoxShadow, CursorStyle, Entity, Hsla, ObjectFit, SharedString, div, img,
    point, prelude::*, px,
};
use mutualzz_client::RestClient;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, paper as ui_paper};
use mutualzz_ui_core::{ColorValue, ThemeKind, dynamic_elevation, parse_css_color, theme_spacing};

use crate::components::avatar::use_default_avatar::{DEFAULT_AVATAR_TYPES, DefaultAvatarState};

const AVATAR_SIZE: f32 = 128.0;
const AVATAR_CDN_SIZE: u32 = 128;
const RING_WIDTH: f32 = 2.0;
const DEFAULT_SWATCH_ELEVATION: i8 = 10;

const UNSELECTED_SHADOW_LEVEL: usize = 5;

pub(crate) fn selection_ring(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(RING_WIDTH),
        inset: false,
    }]
}

pub(crate) fn selection_ring_color(cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme.kind == ThemeKind::Dark {
        theme.colors.common.white
    } else {
        theme.colors.common.black
    }
}

pub(crate) fn avatar_image(url: String) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .size(px(AVATAR_SIZE))
        .rounded_full()
        .overflow_hidden()
        .child(
            img(url)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        )
}

const KEY_RING_RADIUS: f32 = 999.0;

pub fn avatar_default_grid(
    state: &Entity<DefaultAvatarState>,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let selected_type = snapshot.selected_type;
    let version = snapshot.version(cx);
    let cursor = if snapshot.saving {
        CursorStyle::OperationNotAllowed
    } else {
        CursorStyle::PointingHand
    };
    let ring_color = selection_ring_color(cx);
    let swatch = snapshot
        .custom_color
        .as_deref()
        .and_then(parse_css_color)
        .unwrap_or_else(|| {
            dynamic_elevation(cx.theme().colors.surface.solid(), DEFAULT_SWATCH_ELEVATION)
        });
    let tiles = DEFAULT_AVATAR_TYPES.map(|avatar_type| {
        let is_selected = selected_type == Some(avatar_type);
        let select_state = state.clone();
        let key_state = state.clone();
        ui_paper(
            PaperProps {
                variant: PaperVariant::Solid,
                color: ColorValue::Custom(swatch),
                ..PaperProps::default()
            },
            cx,
        )
        .id(SharedString::from(format!("default-avatar-{avatar_type}")))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .relative()
        .rounded_full()
        .shadow(if is_selected {
            selection_ring(ring_color)
        } else {
            cx.theme().shadow(UNSELECTED_SHADOW_LEVEL)
        })
        .cursor(cursor)
        .on_click(move |_event, _window, cx| {
            select_state.update(cx, |state, cx| state.select(avatar_type, cx));
        })
        .child(
            mutualzz_ui::KeyTarget::new("default-avatar-key")
                .radius(px(KEY_RING_RADIUS))
                .on_click(move |_event, _window, cx| {
                    key_state.update(cx, |state, cx| state.select(avatar_type, cx));
                }),
        )
        .child(avatar_image(rest.default_avatar_url(
            avatar_type,
            version,
            AVATAR_CDN_SIZE,
        )))
    });
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(theme_spacing(2.5))
        .items_center()
        .justify_center()
        .children(tiles)
        .into_any_element()
}
