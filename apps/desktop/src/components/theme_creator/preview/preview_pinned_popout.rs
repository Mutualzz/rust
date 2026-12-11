use std::rc::Rc;

use chrono::{Local, Timelike};
use gpui::{
    AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px, relative, rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::theme_creator::preview_data::PreviewPerson;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    Color, ColorValue, SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing,
};

use super::super::ThemeCreatorPage;
use crate::components::channel::pinned_message_card::{
    PinnedMessageCardProps, pinned_message_card,
};
use crate::stores::account_settings_store;

const PANEL_WIDTH: f32 = 432.0;
const PANEL_ELEVATION: i8 = 8;
const PANEL_RADIUS: f32 = 4.0;
const PANEL_OFFSET: f32 = 2.5;
const HEADER_ICON_SIZE: f32 = 18.0;
const HEADER_BORDER: u32 = 0xFFFF_FF0F;
const PINNED_DATE_FORMAT: &str = "M/D/YYYY h:mm A";

impl ThemeCreatorPage {
    pub(super) fn preview_pinned_popout(
        &self,
        person: &PreviewPerson,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let text_colors = cx.theme().typography.colors;
        let show_role_colors = account_settings_store::messages(cx).show_role_colors_in_messages;
        let author_color = mutualzz_client::message_author_color(
            show_role_colors,
            person.role_color.as_deref(),
            person.accent_color.as_deref(),
        )
        .and_then(|color| mutualzz_ui_core::parse_color(&color))
        .or(Some(text_colors.primary));
        let now = Local::now();
        let pinned_at = now
            .with_hour(12)
            .and_then(|time| time.with_minute(30))
            .unwrap_or(now);
        let content = self.preview_markdown(
            "theme-creator-preview-pinned",
            &t("settings:themeCreator.mock.messages.first"),
            crate::components::markdown::markdown_renderer::MarkdownLook {
                role: mutualzz_client::markdown::MarkdownRole::Chat,
                level: None,
                text_color: text_colors.primary,
            },
            window,
            cx,
        );
        let card = pinned_message_card(
            PinnedMessageCardProps {
                id: SharedString::from("theme-creator-preview-pinned-card"),
                author: self.preview_user(person, cx).cloned(),
                display_name: person.name.clone(),
                author_color,
                created_label: mutualzz_client::date_format::format_date(
                    PINNED_DATE_FORMAT,
                    &pinned_at,
                ),
                content,
                on_jump: Rc::new(|_window, _cx| {}),
            },
            &self.rest,
            cx,
        );
        let panel = mutualzz_ui::paper(
            PaperProps {
                color: ColorValue::Theme(Color::Primary),
                variant: PaperVariant::Elevation,
                elevation: PANEL_ELEVATION,
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)),
                ..PaperProps::default()
            },
            cx,
        )
        .relative()
        .flex_col()
        .w(px(PANEL_WIDTH))
        .rounded(px(PANEL_RADIUS))
        .overflow_hidden()
        .child(mutualzz_ui::occluder())
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(theme_spacing(0.75))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.75))
                .border_b_1()
                .border_color(rgba(HEADER_BORDER))
                .child(icon_slot(
                    HEADER_ICON_SIZE,
                    Icon::new(IconName::PushPin).weight(Weight::Fill),
                ))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .font_weight(FontWeight::BOLD)
                        .child(t("chat:header.pins")),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .pb(theme_spacing(0.5))
                .child(card),
        )
        .child(
            div()
                .id("theme-creator-preview-pinned-blocker")
                .absolute()
                .inset_0()
                .occlude(),
        );
        div()
            .absolute()
            .top(relative(1.0))
            .left(relative(0.5))
            .mt(theme_spacing(PANEL_OFFSET))
            .ml(px(-PANEL_WIDTH / 2.0))
            .w(px(PANEL_WIDTH))
            .child(panel)
            .into_any_element()
    }
}
