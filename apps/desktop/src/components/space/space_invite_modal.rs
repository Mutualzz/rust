use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, PathPromptOptions, Subscription, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::{AvatarFile, ClientState, RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::InviteDetails;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Responsive, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::image_cropper::{
    CropShape, ImageCropperProps, ImageCropperState, image_cropper, magnifier, rotate_button,
    zoom_slider,
};
use crate::components::paper::{self, paper};
use crate::components::space::space_banner::url_resource;
use crate::components::space::space_invite_backdrop::space_invite_backdrop;
use crate::components::space::space_profile_preview::{
    SpaceProfilePreviewProps, space_profile_preview,
};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 2;
const CARD_MAX_WIDTH: f32 = 500.0;
const CARD_MIN_HEIGHT: f32 = 300.0;
const EXTRA_SMALL_WIDTH_FRACTION: f32 = 0.9;
const UPLOAD_SIZE: f32 = 72.0;
const UPLOAD_ICON_SIZE: f32 = 16.0;
const UPLOAD_LABEL_SIZE: f32 = 10.0;
const EXAMPLE_CODE: &str = "fJ2XlEuD";
const EXAMPLE_LINK: &str = "https://mutualzz.com/invite/fJ2XlEuD";
const SPACE_INVITE_TYPE: u8 = 0;
const PREVIEW_WIDTH: f32 = 480.0;
const PREVIEW_MIN_HEIGHT: f32 = 520.0;
const NSFW_NOTE_RADIUS: f32 = 8.0;
const MIN_WIDTH: Responsive<f32> = Responsive {
    xs: 0.0,
    sm: Some(340.0),
    md: Some(420.0),
    lg: Some(400.0),
    xl: None,
};
const CARD_PADDING: Responsive<f32> = Responsive {
    xs: 16.0,
    sm: Some(32.0),
    md: None,
    lg: None,
    xl: None,
};
const CROPPER_SIZE: Responsive<f32> = Responsive {
    xs: 180.0,
    sm: Some(220.0),
    md: Some(256.0),
    lg: None,
    xl: None,
};
const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.5,
    sm: Some(0.75),
    md: Some(0.875),
    lg: None,
    xl: None,
};
const ACTIONS_PADDING_TOP: Responsive<f32> = Responsive {
    xs: 6.0,
    sm: Some(8.0),
    md: Some(10.0),
    lg: None,
    xl: None,
};
const BUTTON_GAP: Responsive<f32> = Responsive {
    xs: 2.0,
    sm: Some(5.0),
    md: None,
    lg: None,
    xl: None,
};
const CONTROLS_GAP: Responsive<f32> = Responsive {
    xs: 1.0,
    sm: Some(2.5),
    md: Some(3.75),
    lg: None,
    xl: None,
};
const CONTROLS_MARGIN_TOP: Responsive<f32> = Responsive {
    xs: 1.0,
    sm: Some(2.0),
    md: Some(2.5),
    lg: None,
    xl: None,
};

pub enum SpaceInviteModalEvent {
    Close,
    Joined {
        space_id: String,
        channel_id: Option<String>,
    },
    FriendInvite(String),
    GoToSpace(String),
    OpenDiscordImport,
}

pub struct SpaceInviteModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    preview_invite: Option<InviteDetails>,
    creating: bool,
    create_only: bool,
    invite_link: Entity<InputState>,
    name: Entity<InputState>,
    cropper: Entity<ImageCropperState>,
    error: Option<String>,
    pending: bool,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<SpaceInviteModalEvent> for SpaceInviteModal {}

impl SpaceInviteModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        display_name: Option<String>,
        create_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let invite_link = cx.new(InputState::new);
        let name = cx.new(InputState::new);
        if let Some(display_name) = display_name {
            name.update(cx, |input, cx| {
                input.set_content(
                    t_args(
                        "auth:onboarding.createSpace.defaultSpaceName",
                        &[("displayName", &display_name)],
                    ),
                    window,
                    cx,
                )
            });
        }
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let clear_error =
            |modal: &mut Self, _input, _event: &InputStateEvent, cx: &mut Context<Self>| {
                modal.error = None;
                cx.notify();
            };
        let subscriptions = [
            cx.subscribe(&invite_link, clear_error),
            cx.subscribe(&name, clear_error),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
        ];
        Self {
            rest,
            client_state,
            preview_invite: None,
            creating: create_only,
            create_only,
            invite_link,
            name,
            cropper,
            error: None,
            pending: false,
            _subscriptions: subscriptions,
        }
    }

    fn set_creating(&mut self, creating: bool, cx: &mut Context<Self>) {
        self.creating = creating;
        self.error = None;
        cx.notify();
    }

    fn join(&mut self, cx: &mut Context<Self>) {
        let input = self.invite_link.read(cx).text().to_owned();
        if input.trim().is_empty() {
            self.error = Some(t("auth:onboarding.joinSpace.inviteLinkEmpty").to_owned());
            cx.notify();
            return;
        }
        let Some(code) = mutualzz_client::links::parse_invite_code(&input) else {
            self.error = Some(t("auth:onboarding.joinSpace.inviteLinkInvalid").to_owned());
            cx.notify();
            return;
        };
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let Some(invite) = rest.invite(&code).await? else {
                anyhow::bail!("Unknown Invite");
            };
            Ok(invite)
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(invite) if invite.invite_type != SPACE_INVITE_TYPE => {
                        cx.emit(SpaceInviteModalEvent::FriendInvite(invite.code))
                    }
                    Ok(invite) => modal.preview_invite = Some(invite),
                    Err(error) => crate::components::toast::show_error(error.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn join_previewed(&mut self, cx: &mut Context<Self>) {
        let Some(invite) = self.preview_invite.clone() else {
            return;
        };
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            let space_id = invite
                .space
                .as_ref()
                .map(|space| space.id.clone())
                .or(invite.space_id.clone())
                .unwrap_or_default();
            rest.join_space(&space_id, invite.channel_id.as_deref(), &invite.code)
                .await?;
            Ok(SpaceInviteModalEvent::Joined {
                space_id,
                channel_id: invite.channel_id,
            })
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(event) => cx.emit(event),
                    Err(error) => crate::components::toast::show_error(error.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_preview(
        &self,
        invite: &InviteDetails,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(space) = invite.space.clone() else {
            return div().into_any_element();
        };
        let (is_in_space, nsfw_enabled) = {
            let state = self.client_state.read(cx);
            let current_user_id = state.current_user.as_ref().map(|user| user.id.clone());
            let is_in_space = space.members.as_ref().is_some_and(|members| {
                members
                    .iter()
                    .any(|member| Some(&member.user_id) == current_user_id.as_ref())
            });
            (is_in_space, state.nsfw_enabled)
        };
        let is_nsfw_blocked = space.nsfw == Some(true) && !nsfw_enabled && !is_in_space;
        let preview = space_profile_preview(
            SpaceProfilePreviewProps {
                id: "space-join-preview".into(),
                name: space.name.clone(),
                icon_url: self.rest.invite_space_icon_url(&space),
                banner: self
                    .rest
                    .space_banner_url_for(&space.id, space.banner.as_deref())
                    .map(|url| url_resource(&url)),
                banner_color: space
                    .banner_color
                    .as_deref()
                    .and_then(mutualzz_ui_core::parse_color),
                traits: space.traits.clone(),
                game_ids: space.game_ids.clone(),
                links: space.visible_links().to_vec(),
                width: None,
            },
            &self.rest,
            window,
            cx,
        );
        let nsfw_note = is_nsfw_blocked.then(|| {
            paper(paper::default_props(), cx)
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.0))
                .rounded(px(NSFW_NOTE_RADIUS))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_center()
                        .child(t("auth:invite.nsfwBlocked")),
                )
        });
        let pending = self.pending;
        let space_id = space.id.clone();
        let content = div()
            .flex()
            .flex_col()
            .items_stretch()
            .w_full()
            .gap(theme_spacing(2.5))
            .p(theme_spacing(4.0))
            .child(preview)
            .children(nsfw_note)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.5))
                    .child(
                        Button::new(
                            "space-join-preview-back",
                            t("common:back"),
                            ButtonProps {
                                variant: Variant::Soft,
                                color: Color::Neutral.into(),
                                disabled: pending,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(cx.listener(
                            |modal, _event, _window, cx| {
                                modal.preview_invite = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div().flex_1().child(
                            Button::new(
                                "space-join-preview-join",
                                if is_in_space {
                                    t("auth:invite.goToSpace")
                                } else {
                                    t("auth:onboarding.joinSpace.joinSpace")
                                },
                                ButtonProps {
                                    variant: Variant::Solid,
                                    color: Color::Success.into(),
                                    disabled: pending || is_nsfw_blocked,
                                    full_width: true,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                move |modal, _event, _window, cx| {
                                    if is_in_space {
                                        cx.emit(SpaceInviteModalEvent::GoToSpace(space_id.clone()));
                                    } else {
                                        modal.join_previewed(cx);
                                    }
                                },
                            )),
                        ),
                    ),
            )
            .into_any_element();
        let viewport_width = f32::from(window.viewport_size().width);
        let width = if breakpoint_for_width(viewport_width) == Breakpoint::Xs {
            viewport_width * EXTRA_SMALL_WIDTH_FRACTION
        } else {
            PREVIEW_WIDTH
        };
        paper(
            PaperProps {
                elevation: CARD_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .id("space-join-preview-card")
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .w(px(width))
        .min_h(px(PREVIEW_MIN_HEIGHT))
        .overflow_hidden()
        .child(space_invite_backdrop(
            self.rest
                .space_invite_background_url_for(&space.id, space.invite_background.as_deref()),
            content,
        ))
        .into_any_element()
    }

    fn create(&mut self, size: f32, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_owned();
        if name.trim().is_empty() {
            self.error = Some(t("auth:onboarding.createSpace.nameRequired").to_owned());
            cx.notify();
            return;
        }
        let cropper = self.cropper.read(cx);
        let icon = cropper.file.as_ref().map(|file| AvatarFile {
            bytes: file.bytes.as_ref().clone(),
            filename: file.filename.clone(),
            content_type: file.content_type.to_owned(),
        });
        let crop = cropper
            .is_adjusted()
            .then(|| cropper.cropped_area(size))
            .flatten();
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.create_space(&name, icon, crop).await },
        );
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.pending = false;
                match result {
                    Ok(_space) => cx.emit(SpaceInviteModalEvent::Close),
                    Err(error) => {
                        modal.error = Some(
                            rest_error(&error)
                                .and_then(|rest_error| rest_error.errors.first())
                                .map(|field_error| field_error.message.clone())
                                .unwrap_or_else(|| {
                                    let message = error.to_string();
                                    if message.is_empty() {
                                        t("space:profile.genericError").to_owned()
                                    } else {
                                        message
                                    }
                                }),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_icon(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let cropper = self.cropper.clone();
        cx.spawn(async move |_modal, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            cx.update(|cx| cropper.update(cx, |cropper, cx| cropper.load(path, cx)));
        })
        .detach();
        self.error = None;
        cx.notify();
    }

    fn field(
        &self,
        label: &str,
        input: &Entity<InputState>,
        id: &'static str,
        breakpoint: Breakpoint,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(theme_spacing(FIELD_GAP.resolve(breakpoint)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .typography(if breakpoint == Breakpoint::Xs {
                        TypographyLevel::BodySm
                    } else {
                        TypographyLevel::BodyMd
                    })
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{label}\u{a0}"))
                    .child(div().text_color(danger).child("*")),
            )
            .child(Input::new(
                id,
                input,
                InputProps {
                    full_width: true,
                    ..InputProps::default()
                },
            ))
            .children(self.error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .into_any_element()
    }

    fn footer_link(
        &self,
        id: &'static str,
        prompt: &str,
        label: &str,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let success = cx.theme().colors.success;
        let pending = self.pending;
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme_spacing(2.0))
            .mt(theme_spacing(2.5))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .child(prompt.to_owned()),
            )
            .child(
                div()
                    .id(id)
                    .typography(TypographyLevel::BodyMd)
                    .text_color(success)
                    .underline()
                    .when(pending, |link| link.opacity(0.5))
                    .when(!pending, |link| {
                        link.cursor_pointer().on_click(
                            cx.listener(move |modal, _event, _window, cx| on_click(modal, cx)),
                        )
                    })
                    .child(label.to_owned()),
            )
            .into_any_element()
    }

    fn switch_link(&self, creating: bool, cx: &mut Context<Self>) -> AnyElement {
        let (id, prompt, label) = if creating {
            (
                "switch-to-create",
                "auth:onboarding.joinSpace.preferCreate",
                "auth:onboarding.joinSpace.backToCreating",
            )
        } else {
            (
                "switch-to-join",
                "auth:onboarding.createSpace.alreadyHaveInvite",
                "auth:onboarding.createSpace.backToJoin",
            )
        };
        self.footer_link(
            id,
            &t(prompt),
            &t(label),
            move |modal, cx| modal.set_creating(creating, cx),
            cx,
        )
    }

    fn discord_import_link(&self, cx: &mut Context<Self>) -> AnyElement {
        self.footer_link(
            "open-discord-import",
            &t("auth:onboarding.discordImport.movingFromDiscord"),
            &t("auth:onboarding.discordImport.importServer"),
            |_modal, cx| cx.emit(SpaceInviteModalEvent::OpenDiscordImport),
            cx,
        )
    }

    fn render_join(&mut self, breakpoint: Breakpoint, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let muted = cx.theme().typography.colors.muted;
        let empty = self.invite_link.read(cx).text().trim().is_empty();
        let disabled = self.pending || empty || self.error.is_some();
        vec![
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .mb(theme_spacing(10.0))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(t("auth:onboarding.joinSpace.title")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(t("auth:onboarding.joinSpace.description")),
                )
                .into_any_element(),
            self.field(
                &t("auth:onboarding.joinSpace.inviteLink"),
                &self.invite_link.clone(),
                "join-invite-link",
                breakpoint,
                cx,
            ),
            div()
                .flex()
                .flex_col()
                .w_full()
                .mt(theme_spacing(5.0))
                .typography(TypographyLevel::BodyMd)
                .child(t("auth:onboarding.joinSpace.examplesIntro"))
                .child(div().text_color(muted).child(EXAMPLE_CODE))
                .child("or")
                .child(div().text_color(muted).child(EXAMPLE_LINK))
                .into_any_element(),
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_end()
                .pt(theme_spacing(ACTIONS_PADDING_TOP.resolve(breakpoint)))
                .child(
                    Button::new(
                        "join-space",
                        t("auth:onboarding.joinSpace.joinSpace"),
                        ButtonProps {
                            variant: Variant::Solid,
                            color: Color::Success.into(),
                            expand: true,
                            disabled,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.join(cx))),
                )
                .into_any_element(),
            self.switch_link(true, cx),
            self.discord_import_link(cx),
        ]
    }

    fn render_create(&mut self, breakpoint: Breakpoint, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let size = CROPPER_SIZE.resolve(breakpoint);
        let cropper_props = ImageCropperProps {
            id: "space-create-cropper".into(),
            size,
            shape: CropShape::Round,
            disabled: self.pending,
            zoom_label: false,
            container_radius: None,
            slider_size: mutualzz_ui_core::Size::Md,
            rotate_icon_size: None,
        };
        let has_file = self.cropper.read(cx).file.is_some();
        let icon_area = match image_cropper(&self.cropper, &cropper_props, cx) {
            Some(cropper) => div()
                .flex()
                .flex_col()
                .items_center()
                .child(cropper)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(CONTROLS_GAP.resolve(breakpoint)))
                        .w(px(size))
                        .mt(theme_spacing(CONTROLS_MARGIN_TOP.resolve(breakpoint)))
                        .child(magnifier())
                        .child(
                            div()
                                .flex_1()
                                .child(zoom_slider(&self.cropper, &cropper_props, cx)),
                        )
                        .child(rotate_button(&self.cropper, &cropper_props, cx)),
                )
                .into_any_element(),
            None => div()
                .id("space-create-upload")
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(theme_spacing(1.25))
                .size(px(UPLOAD_SIZE))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(theme.colors.neutral)
                .cursor_pointer()
                .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_icon(cx)))
                .child(
                    Icon::new(IconName::Camera)
                        .weight(Weight::Fill)
                        .size(px(UPLOAD_ICON_SIZE)),
                )
                .child(
                    div()
                        .text_size(px(UPLOAD_LABEL_SIZE))
                        .font_weight(FontWeight::BOLD)
                        .child(t("auth:onboarding.createSpace.upload")),
                )
                .into_any_element(),
        };
        let empty = self.name.read(cx).text().trim().is_empty();
        let disabled = self.pending || empty || self.error.is_some();
        let pending = self.pending;
        let mut children = vec![
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(10.0))
                .child(t("auth:onboarding.createSpace.title"))
                .into_any_element(),
            div()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .pb(theme_spacing(if breakpoint == Breakpoint::Xs {
                    0.5
                } else {
                    0.75
                }))
                .child(icon_area)
                .into_any_element(),
            self.field(
                &t("auth:onboarding.createSpace.name"),
                &self.name.clone(),
                "space-create-name",
                breakpoint,
                cx,
            ),
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_end()
                .justify_between()
                .gap(theme_spacing(BUTTON_GAP.resolve(breakpoint)))
                .pt(theme_spacing(ACTIONS_PADDING_TOP.resolve(breakpoint)))
                .when(has_file, |row| {
                    row.child(
                        Button::new(
                            "space-create-clear",
                            t("auth:onboarding.createSpace.clear"),
                            ButtonProps {
                                expand: true,
                                disabled: pending,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            |modal, _event, _window, cx| {
                                modal.error = None;
                                modal.cropper.update(cx, |cropper, cx| cropper.reset(cx));
                                cx.notify();
                            },
                        )),
                    )
                })
                .child(
                    Button::new(
                        "space-create-submit",
                        t("auth:onboarding.createSpace.createSpace"),
                        ButtonProps {
                            variant: Variant::Solid,
                            color: Color::Success.into(),
                            expand: true,
                            disabled,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(move |modal, _event, _window, cx| modal.create(size, cx)),
                    ),
                )
                .into_any_element(),
        ];
        if !self.create_only {
            children.push(self.switch_link(false, cx));
            children.push(self.discord_import_link(cx));
        }
        children
    }
}

impl Render for SpaceInviteModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(invite) = self.preview_invite.clone()
            && invite.space.is_some()
        {
            return self.render_preview(&invite, window, cx);
        }
        let viewport_width = f32::from(window.viewport_size().width);
        let breakpoint = breakpoint_for_width(viewport_width);
        let min_width = if breakpoint == Breakpoint::Xs {
            viewport_width * EXTRA_SMALL_WIDTH_FRACTION
        } else {
            MIN_WIDTH.resolve(breakpoint)
        };
        let creating = self.creating;
        let size = CROPPER_SIZE.resolve(breakpoint);
        let children = if creating {
            self.render_create(breakpoint, cx)
        } else {
            self.render_join(breakpoint, cx)
        };
        paper(
            PaperProps {
                elevation: CARD_ELEVATION,
                ..paper::default_props()
            },
            cx,
        )
        .id("space-invite-modal")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .when(creating, |card| card.justify_between().items_center())
        .rounded(px(CARD_RADIUS))
        .min_w(px(min_width))
        .max_w(px(CARD_MAX_WIDTH))
        .min_h(px(CARD_MIN_HEIGHT))
        .p(px(CARD_PADDING.resolve(breakpoint)))
        .on_key_down(
            cx.listener(move |modal, event: &gpui::KeyDownEvent, _window, cx| {
                if event.keystroke.key != "enter" {
                    return;
                }
                if modal.creating {
                    modal.create(size, cx);
                } else {
                    modal.join(cx);
                }
            }),
        )
        .children(children)
        .into_any_element()
    }
}
