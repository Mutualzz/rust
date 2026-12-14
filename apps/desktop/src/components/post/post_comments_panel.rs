use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, Window, div, prelude::*, px, rgba};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{IconButton, IconButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole, theme_spacing,
};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::post::post_comments::PostComments;

pub const FEED_COMMENTS_WIDTH: f32 = 420.0;
const HEADER_PADDING_TOP: f32 = 3.5;
const HEADER_PADDING_X: f32 = 3.0;
const HEADER_PADDING_BOTTOM: f32 = 2.5;
const HEADER_DIVIDER_COLOR: u32 = 0xFFFF_FF0F;
const HEADER_ICON_SIZE: f32 = 16.0;
const HEADER_ICON_OPACITY: f32 = 0.45;

pub type CloseComments = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn post_comments_panel(
    comment_count: u32,
    comments: Entity<PostComments>,
    on_close: CloseComments,
    cx: &App,
) -> AnyElement {
    let title = if comment_count > 0 {
        format!("{} · {comment_count}", t("chat:feed.comments.title"))
    } else {
        t("chat:feed.comments.title").to_owned()
    };
    paper(
        PaperProps {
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
    .w(px(FEED_COMMENTS_WIDTH))
    .min_h_0()
    .overflow_hidden()
    .child(
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(theme_spacing(1.0))
            .pt(theme_spacing(HEADER_PADDING_TOP))
            .px(theme_spacing(HEADER_PADDING_X))
            .pb(theme_spacing(HEADER_PADDING_BOTTOM))
            .border_b_1()
            .border_color(rgba(HEADER_DIVIDER_COLOR))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.75))
                    .min_w_0()
                    .child(
                        div().opacity(HEADER_ICON_OPACITY).child(
                            Icon::new(IconName::ChatCircle)
                                .weight(Weight::Bold)
                                .size(px(HEADER_ICON_SIZE)),
                        ),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    ),
            )
            .child(
                IconButton::new(
                    "post-comments-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("chat:feed.comments.close"))
                .on_click(move |_event, window, cx| on_close(window, cx)),
            ),
    )
    .child(
        div()
            .flex()
            .flex_1()
            .p(theme_spacing(2.5))
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(comments),
    )
    .into_any_element()
}
