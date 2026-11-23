use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::staff::StaffUser;
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::{Color, Variant, theme_spacing};

use super::{StaffModalOpener, StaffUserModalRequest};
use crate::components::staff::{StaffUserUpdated, muted_text, spawn_staff_request};
use crate::components::toast;

pub struct StaffUserActionsSection {
    rest: RestClient,
    user: StaffUser,
    protected_target: bool,
    viewer_is_founder: bool,
    lifting_restriction: bool,
    on_updated: StaffUserUpdated,
    open_modal: StaffModalOpener,
}

impl StaffUserActionsSection {
    pub fn new(
        rest: RestClient,
        user: StaffUser,
        protected_target: bool,
        viewer_is_founder: bool,
        on_updated: StaffUserUpdated,
        open_modal: StaffModalOpener,
    ) -> Self {
        Self {
            rest,
            user,
            protected_target,
            viewer_is_founder,
            lifting_restriction: false,
            on_updated,
            open_modal,
        }
    }

    pub fn sync(&mut self, user: StaffUser, protected_target: bool, viewer_is_founder: bool) {
        self.user = user;
        self.protected_target = protected_target;
        self.viewer_is_founder = viewer_is_founder;
    }

    fn lift_restriction(&mut self, cx: &mut Context<Self>) {
        self.lifting_restriction = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user.user.id.clone();
        spawn_staff_request(
            async move { rest.staff_lift_restriction(&user_id).await },
            |section: &mut Self, result, cx| {
                section.lifting_restriction = false;
                match result {
                    Ok(updated) => (section.on_updated)(updated, cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn modal_button(
        &self,
        id: &'static str,
        label_key: &str,
        color: Color,
        request: StaffUserModalRequest,
    ) -> Button {
        let open_modal = self.open_modal.clone();
        action_button(id, label_key, color, false)
            .on_click(move |_event, window, cx| open_modal(request, window, cx))
    }
}

fn action_button(id: &'static str, label_key: &str, color: Color, disabled: bool) -> Button {
    Button::new(
        id,
        t(label_key),
        ButtonProps {
            color: color.into(),
            variant: Variant::Soft,
            disabled,
            ..crate::components::button::default_props()
        },
    )
}

impl Render for StaffUserActionsSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.protected_target {
            return muted_text(t("staff:user.actions.founderProtectedBanner"), cx)
                .into_any_element();
        }
        let is_disabled = self.user.has_flag("Disabled");
        let is_deleted = self.user.has_flag("Deleted");
        let is_restricted = self.user.is_restricted(chrono::Utc::now());

        let content = if is_deleted {
            muted_text(t("staff:user.actions.softDeletedBanner"), cx).into_any_element()
        } else {
            let restriction = if is_restricted {
                action_button(
                    "staff-user-lift-restriction",
                    "staff:user.actions.liftRestriction",
                    Color::Warning,
                    self.lifting_restriction,
                )
                .on_click(cx.listener(|section, _event, _window, cx| section.lift_restriction(cx)))
            } else {
                self.modal_button(
                    "staff-user-restrict",
                    "staff:user.actions.restrictUser",
                    Color::Warning,
                    StaffUserModalRequest::Restrict,
                )
            };
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .child(self.modal_button(
                    "staff-user-disable",
                    if is_disabled {
                        "staff:user.actions.enableAccount"
                    } else {
                        "staff:user.actions.disableAccount"
                    },
                    Color::Danger,
                    StaffUserModalRequest::Disable {
                        disable: !is_disabled,
                    },
                ))
                .child(self.modal_button(
                    "staff-user-force-logout",
                    "staff:user.actions.forceLogout",
                    Color::Danger,
                    StaffUserModalRequest::ForceLogout,
                ))
                .child(self.modal_button(
                    "staff-user-warn",
                    "staff:user.actions.warnUser",
                    Color::Warning,
                    StaffUserModalRequest::Warn,
                ))
                .child(restriction)
                .child(self.modal_button(
                    "staff-user-soft-delete",
                    "staff:user.actions.softDeleteAccount",
                    Color::Danger,
                    StaffUserModalRequest::Delete { hard_only: false },
                ))
                .when(self.viewer_is_founder, |row| {
                    row.child(self.modal_button(
                        "staff-user-hard-delete",
                        "staff:user.actions.hardDeleteAccount",
                        Color::Danger,
                        StaffUserModalRequest::Delete { hard_only: true },
                    ))
                    .child(self.modal_button(
                        "staff-user-set-password",
                        "staff:user.actions.setPassword",
                        Color::Danger,
                        StaffUserModalRequest::SetPassword,
                    ))
                })
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .child(content)
            .into_any_element()
    }
}
