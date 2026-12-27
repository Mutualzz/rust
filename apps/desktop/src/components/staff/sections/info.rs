use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use mutualzz_client::staff::{DATE_FORMAT, DATE_TIME_FORMAT, StaffUser, format_staff_date};
use mutualzz_client::{RestClient, rest_error};
use mutualzz_i18n::t;
use mutualzz_ui::{Button, ButtonProps, InputState, InputStateEvent, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::staff::{StaffUserUpdated, muted_text, section_title, spawn_staff_request};
use crate::components::toast;

const CONTENT_MAX_WIDTH: f32 = 480.0;

pub struct StaffUserInfoSection {
    rest: RestClient,
    user: StaffUser,
    protected_target: bool,
    username: Entity<InputState>,
    global_name: Entity<InputState>,
    username_error: Option<String>,
    global_name_error: Option<String>,
    saving: bool,
    sending_reminder: bool,
    on_updated: StaffUserUpdated,
    _subscriptions: Vec<Subscription>,
}

impl StaffUserInfoSection {
    pub fn new(
        rest: RestClient,
        user: StaffUser,
        protected_target: bool,
        on_updated: StaffUserUpdated,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let username = cx.new(InputState::new);
        let global_name =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("staff:user.info.noDisplayName")));
        let subscriptions = [&username, &global_name]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_section, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                })
            })
            .collect();
        let mut section = Self {
            rest,
            user: user.clone(),
            protected_target,
            username,
            global_name,
            username_error: None,
            global_name_error: None,
            saving: false,
            sending_reminder: false,
            on_updated,
            _subscriptions: subscriptions,
        };
        section.reset_inputs(window, cx);
        section
    }

    fn reset_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let username = self.user.user.username.clone();
        let global_name = self.user.user.global_name.clone().unwrap_or_default();
        self.username
            .update(cx, |input, cx| input.set_content(username, window, cx));
        self.global_name
            .update(cx, |input, cx| input.set_content(global_name, window, cx));
        self.username_error = None;
        self.global_name_error = None;
    }

    pub fn sync(
        &mut self,
        user: StaffUser,
        protected_target: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = user.user.id != self.user.user.id
            || user.user.username != self.user.user.username
            || user.user.global_name != self.user.user.global_name;
        self.user = user;
        self.protected_target = protected_target;
        if changed {
            self.reset_inputs(window, cx);
            cx.notify();
        }
    }

    fn trimmed(&self, cx: &Context<Self>) -> (String, String) {
        (
            self.username.read(cx).text().trim().to_owned(),
            self.global_name.read(cx).text().trim().to_owned(),
        )
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let (username, global_name) = self.trimmed(cx);
        let mut patch = serde_json::Map::new();
        if username != self.user.user.username {
            patch.insert("username".to_owned(), username.into());
        }
        if global_name != self.user.user.global_name.clone().unwrap_or_default() {
            patch.insert(
                "globalName".to_owned(),
                if global_name.is_empty() {
                    serde_json::Value::Null
                } else {
                    global_name.into()
                },
            );
        }
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user.user.id.clone();
        spawn_staff_request(
            async move {
                rest.staff_update_profile(&user_id, serde_json::Value::Object(patch))
                    .await
            },
            |section: &mut Self, result, cx| {
                section.saving = false;
                match result {
                    Ok(updated) => {
                        section.username_error = None;
                        section.global_name_error = None;
                        (section.on_updated)(updated, cx);
                    }
                    Err(error) => {
                        let field_errors = rest_error(&error)
                            .map(|rest_error| rest_error.errors.clone())
                            .unwrap_or_default();
                        section.username_error = None;
                        section.global_name_error = None;
                        for field_error in field_errors {
                            match field_error.path.as_str() {
                                "username" => section.username_error = Some(field_error.message),
                                "globalName" => {
                                    section.global_name_error = Some(field_error.message)
                                }
                                _ => {}
                            }
                        }
                        if section.username_error.is_none() && section.global_name_error.is_none() {
                            toast::show_error(mutualzz_client::rest_message(&error), cx);
                        }
                    }
                }
            },
            cx,
        );
    }

    fn send_verify_reminder(&mut self, cx: &mut Context<Self>) {
        self.sending_reminder = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user.user.id.clone();
        spawn_staff_request(
            async move { rest.staff_send_verify_reminder(&user_id).await },
            |section: &mut Self, result, cx| {
                section.sending_reminder = false;
                match result {
                    Ok(()) => toast::show_success(t("staff:user.info.verifyReminderSent"), cx),
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn detail_row(&self, label: String, value: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .child(muted_text(label, cx))
            .child(value)
            .into_any_element()
    }
}

fn body_sm(text: impl Into<SharedString>) -> gpui::Div {
    div().typography(TypographyLevel::BodySm).child(text.into())
}

impl Render for StaffUserInfoSection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let user = self.user.clone();
        let is_verified = user.has_flag("Verified");
        let (username, global_name) = self.trimmed(cx);
        let username_changed = username != user.user.username;
        let global_name_changed = global_name != user.user.global_name.clone().unwrap_or_default();

        let editor = if self.protected_target {
            muted_text(t("staff:user.actions.founderProtectedBanner"), cx).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(input_with_label(
                    InputWithLabelProps {
                        id: "staff-user-username".into(),
                        label: t("staff:user.info.username").into(),
                        description: None,
                        required: false,
                        api_error: self.username_error.clone().map(SharedString::from),
                        disabled: false,
                        end_decorator: None,
                    },
                    &self.username,
                    window,
                    cx,
                ))
                .child(input_with_label(
                    InputWithLabelProps {
                        id: "staff-user-global-name".into(),
                        label: t("staff:user.info.displayName").into(),
                        description: None,
                        required: false,
                        api_error: self.global_name_error.clone().map(SharedString::from),
                        disabled: false,
                        end_decorator: None,
                    },
                    &self.global_name,
                    window,
                    cx,
                ))
                .child(
                    div().flex().child(
                        Button::new(
                            "staff-user-save-profile",
                            t("staff:user.info.saveChanges"),
                            ButtonProps {
                                color: Color::Primary.into(),
                                disabled: self.saving
                                    || username.is_empty()
                                    || (!username_changed && !global_name_changed),
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(|section, _event, _window, cx| section.save(cx))),
                    ),
                )
                .into_any_element()
        };

        let verified = if is_verified {
            body_sm(t("staff:user.info.yes")).into_any_element()
        } else {
            Button::new(
                "staff-user-verify-reminder",
                t("staff:user.info.sendReminder"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Primary.into(),
                    variant: Variant::Soft,
                    disabled: self.sending_reminder,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(cx.listener(|section, _event, _window, cx| section.send_verify_reminder(cx)))
            .into_any_element()
        };

        let restricted_until = user
            .is_restricted(chrono::Utc::now())
            .then(|| user.restricted_until.clone())
            .flatten();

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(editor)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(section_title(t("staff:user.info.accountDetails")))
                    .child(self.detail_row(
                        t("staff:user.info.email"),
                        body_sm(user.user.email.clone().unwrap_or_default()),
                        cx,
                    ))
                    .child(self.detail_row(t("staff:user.info.emailVerified"), verified, cx))
                    .child(self.detail_row(
                        t("staff:user.info.userId"),
                        body_sm(user.user.id.clone()),
                        cx,
                    ))
                    .child(
                        self.detail_row(
                            t("staff:user.info.dateOfBirth"),
                            body_sm(
                                user.date_of_birth
                                    .as_deref()
                                    .map(|date| format_staff_date(date, DATE_FORMAT))
                                    .unwrap_or_default(),
                            ),
                            cx,
                        ),
                    )
                    .child(
                        self.detail_row(
                            t("staff:user.info.created"),
                            body_sm(
                                user.created_at
                                    .as_deref()
                                    .map(|date| format_staff_date(date, DATE_TIME_FORMAT))
                                    .unwrap_or_default(),
                            ),
                            cx,
                        ),
                    )
                    .child(
                        self.detail_row(
                            t("staff:user.info.ageVerified"),
                            body_sm(
                                user.age_verified_at
                                    .as_deref()
                                    .map(|date| format_staff_date(date, DATE_TIME_FORMAT))
                                    .unwrap_or_else(|| t("staff:user.info.no")),
                            ),
                            cx,
                        ),
                    )
                    .child(
                        self.detail_row(
                            t("staff:user.info.lastSeen"),
                            body_sm(
                                user.last_seen_at
                                    .as_deref()
                                    .map(|date| format_staff_date(date, DATE_TIME_FORMAT))
                                    .unwrap_or_else(|| t("staff:user.info.never")),
                            ),
                            cx,
                        ),
                    )
                    .when_some(user.upload_quota.as_ref(), |details, quota| {
                        details.child(self.detail_row(
                            t("staff:user.info.uploadedToday"),
                            body_sm(quota.staff_usage()),
                            cx,
                        ))
                    })
                    .when_some(restricted_until, |details, until| {
                        details.child(self.detail_row(
                            t("staff:user.info.restrictedUntil"),
                            body_sm(format_staff_date(&until, DATE_TIME_FORMAT)),
                            cx,
                        ))
                    }),
            )
    }
}
