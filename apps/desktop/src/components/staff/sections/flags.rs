use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::staff::{STAFF_TOGGLEABLE_USER_FLAGS, StaffUser};
use mutualzz_i18n::t;
use mutualzz_ui::{Checkbox, CheckboxProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::staff::{StaffUserUpdated, section_title, spawn_staff_request};
use crate::components::toast;

const CONTENT_MAX_WIDTH: f32 = 480.0;
const CURRENT_FLAGS_OPACITY: f32 = 0.75;

pub struct StaffUserFlagsSection {
    rest: RestClient,
    user: StaffUser,
    viewer_is_founder: bool,
    setting_flag: bool,
    on_updated: StaffUserUpdated,
}

impl StaffUserFlagsSection {
    pub fn new(
        rest: RestClient,
        user: StaffUser,
        viewer_is_founder: bool,
        on_updated: StaffUserUpdated,
    ) -> Self {
        Self {
            rest,
            user,
            viewer_is_founder,
            setting_flag: false,
            on_updated,
        }
    }

    pub fn sync(&mut self, user: StaffUser, viewer_is_founder: bool) {
        self.user = user;
        self.viewer_is_founder = viewer_is_founder;
    }

    fn set_flag(&mut self, flag: &'static str, enabled: bool, cx: &mut Context<Self>) {
        self.setting_flag = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user.user.id.clone();
        spawn_staff_request(
            async move { rest.staff_set_flag(&user_id, flag, enabled).await },
            |section: &mut Self, result, cx| {
                section.setting_flag = false;
                match result {
                    Ok(updated) => (section.on_updated)(updated, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserFlagsSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let flag_names = self.user.flag_names();
        let current = if flag_names.is_empty() {
            t("staff:user.flags.none")
        } else {
            flag_names.join(", ")
        };
        let checkboxes = STAFF_TOGGLEABLE_USER_FLAGS.map(|flag| {
            let section = cx.weak_entity();
            Checkbox::new(
                SharedString::from(format!("staff-user-flag-{flag}")),
                CheckboxProps {
                    checked: self.user.has_flag(flag),
                    disabled: self.setting_flag,
                    ..CheckboxProps::default()
                },
            )
            .label(flag)
            .on_change(move |enabled, _window, cx| {
                let _ = section.update(cx, |section, cx| section.set_flag(flag, enabled, cx));
            })
        });

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(section_title(t("staff:user.flags.current")))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .opacity(CURRENT_FLAGS_OPACITY)
                            .child(current),
                    ),
            )
            .when(self.viewer_is_founder, |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.75))
                        .child(section_title(t("staff:user.flags.manage")))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.75))
                                .children(checkboxes),
                        ),
                )
            })
    }
}
