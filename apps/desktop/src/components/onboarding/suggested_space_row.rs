use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*};
use mutualzz_client::discovery::DiscoverableSpace;
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::space::space_icon::space_icon;

const SPACE_ICON_SIZE: f32 = 36.0;

pub struct SuggestedSpaceRowProps<'space> {
    pub space: &'space DiscoverableSpace,
    pub icon_url: Option<String>,
    pub disabled: bool,
}

pub fn suggested_space_row(
    props: SuggestedSpaceRowProps,
    on_join: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let discoverable = props.space;
    let space_id = &discoverable.space.id;
    let name = discoverable.space.name.clone();
    let muted = cx.theme().typography.colors.muted;
    let counts = format!(
        "{} · {}",
        t_count(
            "space:explore.onlineCount",
            discoverable.online_count as i64,
            &[]
        ),
        t_count(
            "space:roles.memberCount",
            discoverable.member_count as i64,
            &[]
        ),
    );
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(3.0))
        .child(space_icon(
            SharedString::from(format!("onboarding-suggested-{space_id}")),
            &name,
            props.icon_url,
            false,
            SPACE_ICON_SIZE,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(counts),
                ),
        )
        .child(
            Button::new(
                SharedString::from(format!("onboarding-join-{space_id}")),
                t("space:explore.join"),
                ButtonProps {
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    disabled: props.disabled,
                    ..button::default_props()
                },
            )
            .on_click(move |_event, window, cx| on_join(window, cx)),
        )
        .into_any_element()
}
