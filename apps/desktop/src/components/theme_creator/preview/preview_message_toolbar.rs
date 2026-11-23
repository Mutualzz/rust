use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;
use mutualzz_ui::{ButtonColor, DividerOrientation, DividerProps, PaperProps, divider};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SurfaceRole, WallpaperSurfaceRole, theme_spacing,
};

use super::super::ThemeCreatorPage;
use crate::components::message::message_quick_reactions::{
    TOOLBAR_BUTTON_SIZE, quick_reaction_button,
};
use crate::components::paper::{self, paper};
use crate::components::views::text_channel_view::message::toolbar_action;
use crate::components::views::text_channel_view::{
    COMPACT_TOOLBAR_TOP, HEADER_TOOLBAR_TOP, QUICK_DIVIDER_OPACITY, TOOLBAR_ELEVATION,
    TOOLBAR_ELEVATION_EMBOSSED, TOOLBAR_INSET_RIGHT, TOOLBAR_RADIUS,
};
use crate::stores::account_settings_store;
use crate::stores::recent_emoji_store::RecentEmojiStore;
use crate::utils::quick_reactions::{TOOLBAR_QUICK_REACTION_LIMIT, quick_reaction_items};

impl ThemeCreatorPage {
    pub(super) fn preview_message_toolbar(
        &self,
        id: &str,
        is_mine: bool,
        header: bool,
        cx: &mut App,
    ) -> AnyElement {
        let preferences = account_settings_store::messages(cx).clone();
        let recents = cx.global::<RecentEmojiStore>().recents.clone();
        let quick_items = quick_reaction_items(
            &preferences,
            &recents,
            &self.rest,
            TOOLBAR_QUICK_REACTION_LIMIT,
            cx,
        );
        let has_quick_reactions = !quick_items.is_empty();
        let quick_buttons: Vec<AnyElement> = quick_items
            .iter()
            .map(|item| {
                quick_reaction_button(
                    SharedString::from(format!("{id}-quick-react-{}", item.key)),
                    item,
                    TOOLBAR_BUTTON_SIZE,
                    |_window, _cx| {},
                    cx,
                )
            })
            .collect();
        let reactions = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .children(quick_buttons)
            .when(has_quick_reactions, |group| {
                group.child(
                    div()
                        .self_stretch()
                        .opacity(QUICK_DIVIDER_OPACITY)
                        .child(divider(
                            DividerProps {
                                orientation: DividerOrientation::Vertical,
                                ..DividerProps::default()
                            },
                            cx,
                        )),
                )
            })
            .child(toolbar_action(
                format!("{id}-react"),
                &t("chat:actions.addReaction"),
                IconName::Smiley,
                None,
                |_event, _window, _cx| {},
                cx,
            ));
        let actions: Vec<AnyElement> = if is_mine {
            vec![
                toolbar_action(
                    format!("{id}-edit"),
                    &t("chat:actions.edit"),
                    IconName::PencilSimple,
                    None,
                    |_event, _window, _cx| {},
                    cx,
                ),
                toolbar_action(
                    format!("{id}-delete"),
                    &t("chat:actions.delete"),
                    IconName::Trash,
                    Some(ButtonColor::from(Color::Danger)),
                    |_event, _window, _cx| {},
                    cx,
                ),
            ]
        } else {
            vec![toolbar_action(
                format!("{id}-reply"),
                &t("chat:actions.reply"),
                IconName::ArrowBendUpLeft,
                None,
                |_event, _window, _cx| {},
                cx,
            )]
        };
        div()
            .absolute()
            .top(px(if header {
                HEADER_TOOLBAR_TOP
            } else {
                COMPACT_TOOLBAR_TOP
            }))
            .right(px(TOOLBAR_INSET_RIGHT))
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(TOOLBAR_ELEVATION_EMBOSSED, TOOLBAR_ELEVATION),
                        surface_role: Some(if mutualzz_ui::has_wallpaper() {
                            SurfaceRole::Wallpaper(WallpaperSurfaceRole::Popout)
                        } else {
                            SurfaceRole::Overlay(OverlaySurfaceRole::Toolbar)
                        }),
                        ..paper::default_props()
                    },
                    cx,
                )
                .p(theme_spacing(2.0))
                .rounded(px(TOOLBAR_RADIUS))
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(reactions)
                .children(actions),
            )
            .into_any_element()
    }
}
