use std::rc::Rc;

use gpui::{App, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::staff::{STAFF_TOGGLEABLE_SPACE_FLAGS, StaffSpace, StaffSpaceFlags};
use mutualzz_i18n::t;
use mutualzz_protocol::{Opcode, SPACE_FLAG_NSFW_LOCKED};
use mutualzz_ui::{Checkbox, CheckboxProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::staff::staff_requests::spawn_staff_gateway;
use crate::components::staff::{section_title, spawn_staff_request};
use crate::components::toast;

const CONTENT_MAX_WIDTH: f32 = 480.0;
const CURRENT_FLAGS_OPACITY: f32 = 0.75;

pub type StaffSpaceUpdated = Rc<dyn Fn(StaffSpace, &mut App)>;

pub struct StaffSpaceFlagsSection {
    rest: RestClient,
    space: StaffSpace,
    viewer_is_founder: bool,
    setting_flag: bool,
    setting_nsfw: bool,
    on_updated: StaffSpaceUpdated,
}

impl StaffSpaceFlagsSection {
    pub fn new(
        rest: RestClient,
        space: StaffSpace,
        viewer_is_founder: bool,
        on_updated: StaffSpaceUpdated,
    ) -> Self {
        Self {
            rest,
            space,
            viewer_is_founder,
            setting_flag: false,
            setting_nsfw: false,
            on_updated,
        }
    }

    pub fn sync(&mut self, space: StaffSpace, viewer_is_founder: bool) {
        self.space = space;
        self.viewer_is_founder = viewer_is_founder;
    }

    fn set_nsfw(&mut self, nsfw: bool, locked: bool, cx: &mut Context<Self>) {
        self.setting_nsfw = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space.space.id.clone();
        spawn_staff_request(
            async move { rest.staff_set_space_nsfw(&space_id, nsfw, locked).await },
            |section: &mut Self, result, cx| {
                section.setting_nsfw = false;
                match result {
                    Ok(updated) => {
                        let mut space = section.space.clone();
                        space.space.nsfw = Some(updated.nsfw);
                        space.space.flags = Some(updated.flags);
                        (section.on_updated)(space, cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
                cx.notify();
            },
            cx,
        );
    }

    fn set_flag(&mut self, flag: &'static str, enabled: bool, cx: &mut Context<Self>) {
        self.setting_flag = true;
        cx.notify();
        spawn_staff_gateway::<Self, StaffSpaceFlags, _>(
            Opcode::StaffSpaceFlagSet,
            serde_json::json!({
                "spaceId": self.space.space.id,
                "flag": flag,
                "enabled": enabled,
            }),
            "staff:spaces.updateError",
            |section, result, cx| {
                section.setting_flag = false;
                match result {
                    Ok(updated) => {
                        let mut space = section.space.clone();
                        space.space.flags = Some(updated.flags);
                        (section.on_updated)(space, cx);
                    }
                    Err(message) => toast::show_error(message, cx),
                }
            },
            cx,
        );
    }
}

impl Render for StaffSpaceFlagsSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let flag_names = self.space.flag_names();
        let current = if flag_names.is_empty() {
            t("staff:user.flags.none")
        } else {
            flag_names.join(", ")
        };
        let bits = self.space.space.flag_bits();
        let checkboxes = STAFF_TOGGLEABLE_SPACE_FLAGS.map(|(flag, bit)| {
            let section = cx.weak_entity();
            Checkbox::new(
                SharedString::from(format!("staff-space-flag-{flag}")),
                CheckboxProps {
                    checked: bits & bit != 0,
                    disabled: self.setting_flag,
                    ..CheckboxProps::default()
                },
            )
            .label(flag)
            .on_change(move |enabled, _window, cx| {
                let _ = section.update(cx, |section, cx| section.set_flag(flag, enabled, cx));
            })
        });

        let space_nsfw = self.space.space.is_nsfw();
        let nsfw_locked = space_nsfw && bits & SPACE_FLAG_NSFW_LOCKED != 0;
        let marked_section = cx.weak_entity();
        let locked_section = cx.weak_entity();
        let nsfw_checkboxes = [
            Checkbox::new(
                "staff-space-nsfw-marked",
                CheckboxProps {
                    checked: space_nsfw,
                    disabled: self.setting_nsfw,
                    ..CheckboxProps::default()
                },
            )
            .label(t("staff:spaces.nsfw.marked"))
            .on_change(move |checked, _window, cx| {
                let _ = marked_section.update(cx, |section, cx| {
                    section.set_nsfw(checked, checked && nsfw_locked, cx)
                });
            }),
            Checkbox::new(
                "staff-space-nsfw-locked",
                CheckboxProps {
                    checked: nsfw_locked,
                    disabled: self.setting_nsfw || !space_nsfw,
                    ..CheckboxProps::default()
                },
            )
            .label(t("staff:spaces.nsfw.locked"))
            .on_change(move |checked, _window, cx| {
                let _ =
                    locked_section.update(cx, |section, cx| section.set_nsfw(true, checked, cx));
            }),
        ];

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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(section_title(t("staff:spaces.nsfw.title")))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.75))
                            .children(nsfw_checkboxes),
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
