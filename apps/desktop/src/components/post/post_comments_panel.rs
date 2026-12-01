use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::icon_button;
use crate::components::post::post_comments::PostComments;

pub const FEED_COMMENTS_WIDTH: f32 = 420.0;
const BORDER_ALPHA: f32 = 0x33 as f32 / 255.0;

pub type CloseComments = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn post_comments_panel(
    comment_count: u32,
    comments: Entity<PostComments>,
    on_close: CloseComments,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let mut border = theme.typography.colors.muted;
    border.a *= BORDER_ALPHA;
    let title = if comment_count > 0 {
        format!("{} · {comment_count}", t("chat:feed.comments.title"))
    } else {
        t("chat:feed.comments.title").to_owned()
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(FEED_COMMENTS_WIDTH))
        .min_w(px(FEED_COMMENTS_WIDTH))
        .h_full()
        .bg(theme.colors.surface.solid())
        .border_l_1()
        .border_color(border)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .w_full()
                .px(theme_spacing(2.5))
                .py(theme_spacing(2.0))
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(border)
                .child(div().typography(TypographyLevel::H6).child(title))
                .child(
                    IconButton::new(
                        "post-comments-close",
                        Icon::new(IconName::X),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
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
