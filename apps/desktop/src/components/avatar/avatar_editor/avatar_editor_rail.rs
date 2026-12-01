use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::avatar::AvatarEditorMethod;
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, PaperProps, PaperVariant, StyledTypography,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, embossed, paper};

const PANEL_RADIUS: f32 = 12.0;
const RAIL_LABEL_SIZE: f32 = 11.0;

pub type MethodChange = Rc<dyn Fn(AvatarEditorMethod, &mut Window, &mut App)>;

fn rail_item(method: AvatarEditorMethod) -> (String, String, IconName) {
    match method {
        AvatarEditorMethod::Upload => (
            t("settings:profile.methodUpload"),
            t("settings:profile.methodUploadShort"),
            IconName::UploadSimple,
        ),
        AvatarEditorMethod::Draw => (
            t("settings:profile.methodDraw"),
            t("settings:profile.methodDrawShort"),
            IconName::PaintBrush,
        ),
        AvatarEditorMethod::Avatars => (
            t("settings:profile.methodAvatars"),
            t("settings:profile.methodDefaultsShort"),
            IconName::Images,
        ),
        AvatarEditorMethod::Previous => (
            t("settings:profile.methodPrevious"),
            t("settings:profile.methodPreviousShort"),
            IconName::ClockCounterClockwise,
        ),
    }
}

pub fn avatar_editor_rail(
    method: AvatarEditorMethod,
    on_method_change: MethodChange,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: embossed(5, 1),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_none()
    .h_full()
    .items_center()
    .gap(theme_spacing(1.25))
    .px(theme_spacing(0.5))
    .py(theme_spacing(1.0))
    .rounded(px(PANEL_RADIUS))
    .children(AvatarEditorMethod::ALL.map(|item| {
        let (label, hint, icon) = rail_item(item);
        let active = method == item;
        let change = on_method_change.clone();
        let key_change = on_method_change.clone();
        let query = item.as_query();
        mutualzz_ui::Tooltip::new(
            SharedString::from(format!("avatar-editor-rail-{query}")),
            TooltipProps {
                placement: TooltipPlacement::Right,
                ..crate::components::tooltip::props(hint)
            },
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "avatar-editor-rail-item-{query}"
                )))
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(0.25))
                .cursor_pointer()
                .on_click(move |_event, window, cx| change(item, window, cx))
                .child(
                    IconButton::new(
                        SharedString::from(format!("avatar-editor-rail-icon-{query}")),
                        Icon::new(icon),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Md),
                            variant: if active {
                                Variant::Soft
                            } else {
                                Variant::Plain
                            },
                            color: if active {
                                Color::Primary.into()
                            } else {
                                icon_button::default_props(cx).color
                            },
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_key_click(move |_event, window, cx| key_change(item, window, cx))
                    .aria_label(label.clone()),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_size(px(RAIL_LABEL_SIZE))
                        .font_weight(if active {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active {
                            theme.typography.colors.primary
                        } else {
                            theme.typography.colors.muted
                        })
                        .child(label),
                ),
        )
    }))
    .into_any_element()
}
