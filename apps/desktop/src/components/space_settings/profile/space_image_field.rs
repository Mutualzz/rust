use std::path::PathBuf;

use gpui::{
    AnyElement, Context, Hsla, ImageSource, ObjectFit, PathPromptOptions, Resource, SharedString,
    div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_protocol::Space;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputColor, InputColorProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, parse_color, theme_spacing, with_alpha,
};

use super::SpaceProfileSettings;
use super::hex_of;
use super::space_profile_field::{SpaceProfileFieldProps, space_profile_field};
use crate::components::image_cropper::accepted_type;
use crate::components::space::space_banner::url_resource;

const FRAME_RADIUS: f32 = 8.0;
const FRAME_BORDER_ALPHA: u8 = 8;
const BANNER_FRAME_HEIGHT: f32 = 140.0;
const BACKGROUND_FRAME_WIDTH: f32 = 320.0;
const BACKGROUND_FRAME_HEIGHT: f32 = 180.0;
const COLOR_INPUT_WIDTH: f32 = 180.0;

#[derive(Default, Clone)]
pub struct ImageDraft {
    pub path: Option<PathBuf>,
    pub remove: bool,
}

impl ImageDraft {
    pub fn is_dirty(&self) -> bool {
        self.path.is_some() || self.remove
    }

    pub fn change(&self) -> Option<Option<PathBuf>> {
        if self.remove {
            Some(None)
        } else {
            self.path.clone().map(Some)
        }
    }

    pub fn preview(&self, current: Option<Resource>) -> Option<Resource> {
        if self.remove {
            return None;
        }
        self.path.clone().map(Resource::from).or(current)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImageFieldKind {
    Banner,
    InviteBackground,
}

impl SpaceProfileSettings {
    fn image_draft_mut(&mut self, kind: ImageFieldKind) -> &mut ImageDraft {
        match kind {
            ImageFieldKind::Banner => &mut self.banner,
            ImageFieldKind::InviteBackground => &mut self.invite_background,
        }
    }

    fn pick_image(&mut self, kind: ImageFieldKind, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |settings, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            if accepted_type(&path).is_none() {
                return;
            }
            let _ = settings.update(cx, |settings, cx| {
                *settings.image_draft_mut(kind) = ImageDraft {
                    path: Some(path),
                    remove: false,
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn set_image_draft(&mut self, kind: ImageFieldKind, draft: ImageDraft, cx: &mut Context<Self>) {
        *self.image_draft_mut(kind) = draft;
        cx.notify();
    }

    fn image_field(
        &self,
        kind: ImageFieldKind,
        current_url: Option<String>,
        fallback_color: Option<Hsla>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let draft = match kind {
            ImageFieldKind::Banner => self.banner.clone(),
            ImageFieldKind::InviteBackground => self.invite_background.clone(),
        };
        let id_prefix = match kind {
            ImageFieldKind::Banner => "space-profile-banner",
            ImageFieldKind::InviteBackground => "space-profile-invite-background",
        };
        let key = |suffix: &str| SharedString::from(format!("{id_prefix}-{suffix}"));
        let has_current = current_url.is_some();
        let preview = draft.preview(current_url.as_deref().map(url_resource));
        let disabled = self.saving;
        let theme = cx.theme();
        let frame_color = fallback_color.unwrap_or(theme.colors.surface.solid());
        let border_color = with_alpha(theme.colors.neutral, FRAME_BORDER_ALPHA);
        let frame = div()
            .flex_none()
            .rounded(px(FRAME_RADIUS))
            .overflow_hidden()
            .bg(frame_color)
            .border_1()
            .border_color(border_color)
            .map(|frame| match kind {
                ImageFieldKind::Banner => frame.w_full().h(px(BANNER_FRAME_HEIGHT)),
                ImageFieldKind::InviteBackground => frame
                    .w(px(BACKGROUND_FRAME_WIDTH))
                    .h(px(BACKGROUND_FRAME_HEIGHT)),
            })
            .children(preview.clone().map(|resource| {
                img(ImageSource::Resource(resource))
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            }));
        let small = |variant: Variant, color: Color| ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant,
            color: color.into(),
            disabled,
            ..crate::components::button::default_props()
        };
        let upload = Button::new(
            key("upload"),
            if preview.is_some() {
                t("space:profile.changeImage")
            } else {
                t("space:profile.uploadImage")
            },
            small(Variant::Soft, Color::Neutral),
        )
        .start_decorator(Icon::new(IconName::UploadSimple).weight(Weight::Bold))
        .on_click(cx.listener(move |settings, _event, _window, cx| settings.pick_image(kind, cx)));
        let cancel = draft.path.is_some().then(|| {
            Button::new(
                key("cancel"),
                t("space:profile.cancelImage"),
                small(Variant::Plain, Color::Neutral),
            )
            .on_click(cx.listener(move |settings, _event, _window, cx| {
                settings.set_image_draft(kind, ImageDraft::default(), cx)
            }))
        });
        let remove = (draft.path.is_none() && has_current && !draft.remove).then(|| {
            Button::new(
                key("remove"),
                t("space:profile.removeImage"),
                small(Variant::Soft, Color::Danger),
            )
            .start_decorator(Icon::new(IconName::Trash).weight(Weight::Fill))
            .on_click(cx.listener(move |settings, _event, _window, cx| {
                settings.set_image_draft(
                    kind,
                    ImageDraft {
                        path: None,
                        remove: true,
                    },
                    cx,
                )
            }))
        });
        let restore = draft.remove.then(|| {
            Button::new(
                key("restore"),
                t("space:profile.restoreImage"),
                small(Variant::Plain, Color::Neutral),
            )
            .start_decorator(Icon::new(IconName::ArrowCounterClockwise).weight(Weight::Bold))
            .on_click(cx.listener(move |settings, _event, _window, cx| {
                settings.set_image_draft(kind, ImageDraft::default(), cx)
            }))
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(frame)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.0))
                    .child(upload)
                    .children(cancel)
                    .children(remove)
                    .children(restore),
            )
            .into_any_element()
    }

    pub(super) fn banner_section(&self, space: &Space, cx: &mut Context<Self>) -> AnyElement {
        let current_url = self
            .rest
            .space_banner_url_for(&space.id, space.banner.as_deref());
        let fallback = self.banner_color.as_deref().and_then(parse_color);
        let field = self.image_field(ImageFieldKind::Banner, current_url, fallback, cx);
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let color_value = self
            .banner_color
            .clone()
            .unwrap_or_else(|| hex_of(theme.colors.primary));
        let disabled = self.saving;
        let color_input = div().w(px(COLOR_INPUT_WIDTH)).child(
            InputColor::new(
                "space-profile-banner-color",
                color_value,
                InputColorProps {
                    size: SizeValue::Size(Size::Sm),
                    disabled,
                    full_width: true,
                    ..InputColorProps::default()
                },
            )
            .on_change({
                let settings = cx.weak_entity();
                move |value, _window, cx| {
                    let _ =
                        settings.update(cx, |settings, cx| settings.set_banner_color(&value, cx));
                }
            }),
        );
        let reset = self.banner_color.is_some().then(|| {
            Button::new(
                "space-profile-banner-color-reset",
                t("space:profile.resetColor"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    color: Color::Neutral.into(),
                    disabled,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(cx.listener(|settings, _event, _window, cx| {
                settings.banner_color = None;
                cx.notify();
            }))
        });
        space_profile_field(
            SpaceProfileFieldProps {
                label: div().child(t("space:profile.banner")).into_any_element(),
                description: Some(t("space:profile.bannerHint")),
                count: None,
                header_action: None,
            },
            vec![
                field,
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .child(color_input)
                    .children(reset)
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t("space:profile.bannerColorHint")),
                    )
                    .into_any_element(),
            ],
            cx,
        )
    }

    pub(super) fn invite_background_section(
        &self,
        space: &Space,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current_url = self
            .rest
            .space_invite_background_url_for(&space.id, space.invite_background.as_deref());
        let field = self.image_field(ImageFieldKind::InviteBackground, current_url, None, cx);
        space_profile_field(
            SpaceProfileFieldProps {
                label: div()
                    .child(t("space:profile.inviteBackground"))
                    .into_any_element(),
                description: Some(t("space:profile.inviteBackgroundHint")),
                count: None,
                header_action: None,
            },
            vec![field],
            cx,
        )
    }
}
