use mutualzz_i18n::t;
use std::time::Duration;

use super::*;
use gpui::FontWeight;
use mutualzz_ui::StyledTypography;
use mutualzz_ui_core::TypographyLevel;

const OVERLAY_BACKDROP_BLUR: f32 = 1.0;
const LOCKDOWN_TOAST_KEY: &str = "space-lockdown";
const LOCKDOWN_TOAST_DURATION: Duration = Duration::from_secs(4);
const OVERLAY_BACKGROUND: u32 = 0x0000_0073;
const CARD_RADIUS: f32 = 12.0;
const CARD_MAX_WIDTH: f32 = 352.0;
const CARD_SIDE_MARGIN: f32 = 32.0;
const LOCK_ICON_SIZE: f32 = 28.0;

pub(super) fn notify_space_lockdown_blocked(force: bool, cx: &mut App) {
    crate::components::toast::show_info_keyed(
        LOCKDOWN_TOAST_KEY,
        t("space:lockdown.toast"),
        LOCKDOWN_TOAST_DURATION,
        force,
        cx,
    );
}

impl ChatView {
    pub(super) fn lockdown_space(&self, cx: &App) -> Option<(String, bool)> {
        let Section::Space(space_id) = &self.selected_section else {
            return None;
        };
        let state = self.state.read(cx);
        let space = state.spaces.iter().find(|space| &space.id == space_id)?;
        if !space.is_in_lockdown() {
            return None;
        }
        let is_owner = space.owner_id.is_some()
            && space.owner_id.as_deref()
                == state.current_user.as_ref().map(|user| user.id.as_str());
        Some((space.id.clone(), is_owner))
    }

    pub(crate) fn blocked_by_lockdown(&self, cx: &mut App) -> bool {
        if self.lockdown_space(cx).is_none() {
            return false;
        }
        notify_space_lockdown_blocked(false, cx);
        true
    }

    pub(super) fn guard_space_lockdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locked_space = self
            .lockdown_space(cx)
            .map(|(space_id, _is_owner)| space_id);
        if locked_space == self.guarded_lockdown_space {
            return;
        }
        self.guarded_lockdown_space = locked_space.clone();
        if locked_space.is_none() {
            return;
        }
        notify_space_lockdown_blocked(true, cx);
        self.space_menu.update(cx, |menu, cx| menu.hide(window, cx));
        self.user_menu.update(cx, |menu, cx| menu.hide(window, cx));
        self.user_settings_open = false;
        self.quick_switcher = None;
        self.shortcuts_help_open = false;
        self.dm_create = None;
        self.channel_create = None;
        self.channel_settings = None;
        self.close_space_settings();
        self.category_create = None;
        self.channel_delete = None;
        self.space_invite_create = None;
    }

    pub(super) fn lockdown_overlay(
        &self,
        show_message: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (_space_id, is_owner) = self.lockdown_space(cx)?;
        let block = |cx: &mut App| {
            cx.stop_propagation();
            notify_space_lockdown_blocked(false, cx);
        };
        let card = show_message.then(|| {
            paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    color: mutualzz_ui_core::ColorValue::Theme(mutualzz_ui_core::Color::Warning),
                    ..crate::components::paper::default_props()
                },
                cx,
            )
            .shadow_none()
            .flex_col()
            .items_center()
            .gap(theme_spacing(0.75))
            .px(theme_spacing(2.0))
            .py(theme_spacing(1.75))
            .rounded(px(CARD_RADIUS))
            .max_w(px(CARD_MAX_WIDTH))
            .mx(px(CARD_SIDE_MARGIN / 2.0))
            .text_center()
            .child(
                Icon::new(IconName::LockSimple)
                    .weight(Weight::Fill)
                    .size(px(LOCK_ICON_SIZE)),
            )
            .child(
                div()
                    .typography(TypographyLevel::TitleSm)
                    .font_weight(FontWeight::BOLD)
                    .child(t("space:lockdown.title")),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(if is_owner {
                        t("space:lockdown.ownerMessage")
                    } else {
                        t("space:lockdown.memberMessage")
                    }),
            )
        });
        Some(
            div()
                .id(if show_message {
                    "space-lockdown-overlay"
                } else {
                    "space-lockdown-overlay-list"
                })
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(OVERLAY_BACKGROUND))
                .backdrop_blur(px(OVERLAY_BACKDROP_BLUR))
                .cursor_not_allowed()
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_event, _window, cx| block(cx))
                .on_mouse_down(MouseButton::Right, move |_event, _window, cx| block(cx))
                .children(card)
                .into_any_element(),
        )
    }
}
