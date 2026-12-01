use gpui::{App, Entity, FontWeight, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::ModeKey;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography, Tooltip, TooltipPlacement, TooltipProps};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::routes::authenticated::ChatView;

const MODE_HEIGHT: f32 = 28.0;
const MODE_ICON_SIZE: f32 = 14.0;
const ACTIVE_PADDING_INLINE: f32 = 10.0;
const INACTIVE_PADDING_INLINE: f32 = 6.0;
const PILL_RADIUS: f32 = 999.0;
const BRIDGE_DOT_SIZE: f32 = 7.0;
const BRIDGE_DOT_INSET: f32 = 2.0;
const BRIDGE_DOT_ACTIVE_LEFT: f32 = 18.0;

struct Mode {
    key: ModeKey,
    id: &'static str,
    label: &'static str,
    icon: IconName,
}

const MODES: [Mode; 3] = [
    Mode {
        key: ModeKey::Dms,
        id: "mode-dms",
        label: "space:sidebar.directMessages",
        icon: IconName::UsersThree,
    },
    Mode {
        key: ModeKey::Spaces,
        id: "mode-spaces",
        label: "space:sidebar.spaces",
        icon: IconName::Planet,
    },
    Mode {
        key: ModeKey::Feed,
        id: "mode-feed",
        label: "chat:feed.title",
        icon: IconName::Scribble,
    },
];

#[derive(IntoElement)]
pub struct TitleBarModeSwitcher {
    chat_view: Entity<ChatView>,
}

impl TitleBarModeSwitcher {
    pub fn new(chat_view: Entity<ChatView>) -> Self {
        Self { chat_view }
    }
}

impl RenderOnce for TitleBarModeSwitcher {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let text_colors = theme.typography.colors;
        let active = self.chat_view.read(cx).active_mode();
        let bridges_unread = self
            .chat_view
            .read(cx)
            .client_state()
            .read(cx)
            .bridge_chat
            .has_any_unread();

        div()
            .occlude()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.5))
            .p(theme_spacing(0.5))
            .rounded(px(PILL_RADIUS))
            .bg(with_alpha(colors.neutral, 12))
            .border_1()
            .border_color(with_alpha(colors.neutral, 18))
            .children(MODES.iter().map(|mode| {
                let is_active = mode.key == active;
                let key = mode.key;
                let chat_view = self.chat_view.clone();
                let key_chat_view = self.chat_view.clone();
                Tooltip::new(
                    format!("{}-tooltip", mode.id),
                    TooltipProps {
                        placement: TooltipPlacement::Bottom,
                        ..crate::components::tooltip::props(t(mode.label))
                    },
                )
                .child(
                    div()
                        .id(mode.id)
                        .role(gpui::accesskit::Role::Button)
                        .aria_label(t(mode.label))
                        .relative()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap(theme_spacing(0.75))
                        .h(px(MODE_HEIGHT))
                        .min_w(px(MODE_HEIGHT))
                        .px(px(if is_active {
                            ACTIVE_PADDING_INLINE
                        } else {
                            INACTIVE_PADDING_INLINE
                        }))
                        .rounded(px(PILL_RADIUS))
                        .cursor_pointer()
                        .text_color(if is_active {
                            colors.primary
                        } else {
                            text_colors.secondary
                        })
                        .when(is_active, |item| item.bg(with_alpha(colors.primary, 18)))
                        .hover(move |style| {
                            style.bg(if is_active {
                                with_alpha(colors.primary, 24)
                            } else {
                                with_alpha(colors.neutral, 14)
                            })
                        })
                        .child(
                            Icon::new(mode.icon)
                                .weight(Weight::Fill)
                                .size(px(MODE_ICON_SIZE)),
                        )
                        .when(key == ModeKey::Spaces && bridges_unread, |item| {
                            item.child(
                                div()
                                    .absolute()
                                    .top(px(BRIDGE_DOT_INSET))
                                    .map(|dot| {
                                        if is_active {
                                            dot.left(px(BRIDGE_DOT_ACTIVE_LEFT))
                                        } else {
                                            dot.right(px(BRIDGE_DOT_INSET))
                                        }
                                    })
                                    .size(px(BRIDGE_DOT_SIZE))
                                    .rounded_full()
                                    .bg(colors.primary),
                            )
                        })
                        .when(is_active, |item| {
                            item.child(
                                div()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(FontWeight::BOLD)
                                    .whitespace_nowrap()
                                    .child(t(mode.label)),
                            )
                        })
                        .child(
                            mutualzz_ui::KeyTarget::new("mode-key")
                                .radius(px(PILL_RADIUS))
                                .on_click(move |_event, window, cx| {
                                    key_chat_view.update(cx, |chat, cx| {
                                        chat.navigate_to_mode(key, window, cx)
                                    });
                                }),
                        )
                        .on_click(move |_event, window, cx| {
                            chat_view.update(cx, |chat, cx| chat.navigate_to_mode(key, window, cx));
                        }),
                )
            }))
    }
}
