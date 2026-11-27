pub mod inventory;
pub mod minecraft_avatar;
pub mod player_model;
pub mod remote_avatar;

use gpui::{AnyElement, App, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, AvatarProps, PaperVariant, resolve_avatar_styles};

const AVATAR_ICON_RATIO: f32 = 2.2;

pub fn cube_avatar(size: f32, cx: &App) -> impl Fn() -> AnyElement + 'static {
    let styles = resolve_avatar_styles(
        cx.theme(),
        &AvatarProps {
            variant: PaperVariant::Soft,
            ..AvatarProps::default()
        },
        true,
    );
    move || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded_full()
            .when_some(styles.background, |avatar, background| {
                avatar.bg(background)
            })
            .when_some(styles.text_color, |avatar, color| avatar.text_color(color))
            .child(
                Icon::new(IconName::Cube)
                    .weight(Weight::Fill)
                    .size(px(size / AVATAR_ICON_RATIO)),
            )
            .into_any_element()
    }
}
