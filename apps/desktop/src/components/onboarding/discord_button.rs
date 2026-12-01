use gpui::{AnyElement, App, ClickEvent, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{
    Button, ButtonProps, DividerColor, DividerProps, DividerText, divider_with_text,
};
use mutualzz_ui_core::{SizeValue, TypographyColor, TypographyLevel, Variant};

use crate::components::button;

const DIVIDER_PADDING: f32 = 8.0;
const ICON_SIZE: f32 = 20.0;

pub fn or_divider(cx: &App) -> AnyElement {
    div()
        .w_full()
        .child(divider_with_text(
            DividerProps {
                line_color: DividerColor::Typography(TypographyColor::Muted),
                ..DividerProps::default()
            },
            DividerText {
                text: t("auth:onboarding.joinSpace.or").into(),
                color: DividerColor::Typography(TypographyColor::Muted),
                padding: DIVIDER_PADDING,
                level: TypographyLevel::BodyMd,
                font_weight: FontWeight::NORMAL,
            },
            cx,
        ))
        .into_any_element()
}

pub fn discord_button(
    id: &'static str,
    size: SizeValue,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(
        id,
        t("settings:discord.continueWithDiscord"),
        ButtonProps {
            variant: Variant::Soft,
            size,
            full_width: true,
            ..button::default_props()
        },
    )
    .start_decorator(
        Icon::new(IconName::DiscordLogo)
            .weight(Weight::Fill)
            .size(px(ICON_SIZE)),
    )
    .on_click(on_click)
    .into_any_element()
}
