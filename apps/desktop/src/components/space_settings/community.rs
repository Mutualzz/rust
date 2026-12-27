use mutualzz_i18n::t;
use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Context, CursorStyle, Entity, Focusable, FontWeight, MouseButton,
    Window, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::space_profile::space_language_options;
use mutualzz_client::{RestClient, UpdateSpaceCommunityRequest, rest_error};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, PaperProps, PaperVariant, Select, SelectOption,
    SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing,
};

use super::SpaceSettingsModal;
use super::profile::space_profile_field::{
    SpaceProfileFieldProps, section_divider, space_profile_field, with_dividers,
};
use crate::components::channel::channel_name::{channel_name_option_content, channel_name_plain};
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::paper::{self, paper};
use crate::components::settings::state::{navigate, register_draft};
use crate::components::settings::types::SettingsDraft;

const DESCRIPTION_ROWS: usize = 1;
const DESCRIPTION_MIN_HEIGHT: f32 = 80.0;
const DESCRIPTION_PADDING: f32 = 8.0;
const DESCRIPTION_RADIUS: f32 = 8.0;
const DESCRIPTION_EDITABLE_PADDING_EM: f32 = 0.25;
const DESCRIPTION_FOCUS_OUTLINE: f32 = 2.0;
const DESCRIPTION_DISABLED_OPACITY: f32 = 0.5;
const LANGUAGE_SELECT_WIDTH: f32 = 280.0;
const NO_LANGUAGE: &str = "none";
const NO_RULES_CHANNEL: &str = "none";
const COMMUNITY_MAX_WIDTH: f32 = 720.0;
const GROW_CARD_RADIUS: f32 = 12.0;

pub(super) fn description_input(
    rest: &RestClient,
    cx: &mut Context<SpaceSettingsModal>,
) -> Entity<InputState> {
    let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(atoms)
            .with_multiline(DESCRIPTION_ROWS, None)
            .with_placeholder(t("space:profile.descriptionPlaceholder"))
    })
}

impl SpaceSettingsModal {
    fn community_description_field(&self, disabled: bool, window: &Window, cx: &App) -> AnyElement {
        let neutral = cx.theme().colors.neutral;
        let focus_handle = self.description.read(cx).focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        div()
            .id("space-settings-description")
            .relative()
            .flex()
            .flex_row()
            .items_start()
            .w_full()
            .min_h(px(DESCRIPTION_MIN_HEIGHT))
            .p(px(DESCRIPTION_PADDING))
            .rounded(px(DESCRIPTION_RADIUS))
            .border_1()
            .border_color(neutral)
            .when(focused && !disabled, |field| {
                field.shadow(vec![BoxShadow {
                    color: neutral,
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(DESCRIPTION_FOCUS_OUTLINE),
                    inset: false,
                }])
            })
            .map(|field| {
                if disabled {
                    field
                        .opacity(DESCRIPTION_DISABLED_OPACITY)
                        .cursor(CursorStyle::OperationNotAllowed)
                } else {
                    field
                        .cursor(CursorStyle::IBeam)
                        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                            window.focus(&focus_handle, cx)
                        })
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(font_size * DESCRIPTION_EDITABLE_PADDING_EM)
                    .child(self.description.clone()),
            )
            .into_any_element()
    }

    fn community_language_select(&self, disabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut options = vec![SelectOption {
            value: NO_LANGUAGE.into(),
            label: t("space:profile.noLanguage").into(),
            variant: None,
            content: None,
        }];
        options.extend(
            space_language_options(self.locale_draft.as_deref())
                .into_iter()
                .map(|(code, name)| SelectOption {
                    value: code.into(),
                    label: name.into(),
                    variant: None,
                    content: None,
                }),
        );
        let value = self
            .locale_draft
            .clone()
            .unwrap_or_else(|| NO_LANGUAGE.to_owned());
        let modal = cx.weak_entity();
        div()
            .w(px(LANGUAGE_SELECT_WIDTH))
            .child(
                Select::new(
                    "space-settings-language",
                    SelectProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Outlined,
                        disabled,
                    },
                    options,
                    Some(value.into()),
                )
                .on_change(move |value, _window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.locale_draft =
                            (value.as_ref() != NO_LANGUAGE).then(|| value.to_string());
                        cx.notify();
                    });
                }),
            )
            .into_any_element()
    }

    fn community_has_changes(&self, cx: &App) -> bool {
        let Some(space) = self.space(cx) else {
            return false;
        };
        self.rules_channel_draft != space.rules_channel_id
            || self.locale_draft != space.locale
            || self.description.read(cx).text() != space.description.as_deref().unwrap_or_default()
    }

    pub(super) fn reset_community(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_community_fields(window, cx);
        self.rules_screening
            .update(cx, |rules, cx| rules.reset(window, cx));
    }

    fn reset_community_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (rules_channel_id, locale, description) = self
            .space(cx)
            .map(|space| {
                (
                    space.rules_channel_id.clone(),
                    space.locale.clone(),
                    space.description.clone().unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        self.rules_channel_draft = rules_channel_id;
        self.locale_draft = locale;
        self.description
            .update(cx, |input, cx| input.set_content(description, window, cx));
        cx.notify();
    }

    fn save_community(&mut self, cx: &mut Context<Self>) {
        if self.saving_community {
            return;
        }
        let Some(space) = self.space(cx) else {
            return;
        };
        let description = self.description.read(cx).text().to_owned();
        let request = UpdateSpaceCommunityRequest {
            rules_channel_id: (self.rules_channel_draft != space.rules_channel_id)
                .then(|| self.rules_channel_draft.clone()),
            locale: (self.locale_draft != space.locale).then(|| self.locale_draft.clone()),
            description: (description != space.description.as_deref().unwrap_or_default())
                .then_some(description),
        };
        self.saving_community = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.update_space_community(&space_id, request).await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_community = false;
                match result {
                    Ok(space) => {
                        modal.rules_channel_draft = space.rules_channel_id.clone();
                        modal.locale_draft = space.locale.clone();
                        modal.client_state.update(cx, |state, cx| {
                            state.update_space(space);
                            cx.notify();
                        });
                        crate::components::toast::show_success(
                            t("space:profile.updatedSuccess"),
                            cx,
                        );
                    }
                    Err(error) => {
                        let message = rest_error(&error)
                            .and_then(|rest_error| {
                                rest_error
                                    .errors
                                    .first()
                                    .map(|field_error| field_error.message.clone())
                                    .or_else(|| Some(rest_error.message.clone()))
                            })
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("space:profile.genericError"));
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn rules_channel_select(&self, disabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: NO_RULES_CHANNEL.into(),
            label: t("space:community.noRulesChannel").into(),
            variant: None,
            content: None,
        })
        .chain(
            self.client_state
                .read(cx)
                .flattened_space_channels(&self.space_id, &HashSet::new())
                .into_iter()
                .filter(|channel| channel.channel_type == ChannelType::Text)
                .map(|channel| {
                    let raw_name = channel.name.clone().unwrap_or_default();
                    SelectOption {
                        value: channel.id.clone().into(),
                        label: format!("#{}", channel_name_plain(&raw_name)).into(),
                        variant: None,
                        content: Some(channel_name_option_content(
                            format!("rules-channel-{}", channel.id),
                            raw_name,
                            true,
                        )),
                    }
                }),
        )
        .collect();
        let modal = cx.weak_entity();
        Select::new(
            "space-settings-rules-channel",
            SelectProps {
                color: Color::Neutral.into(),
                disabled,
                ..SelectProps::default()
            },
            options,
            Some(
                self.rules_channel_draft
                    .clone()
                    .unwrap_or_else(|| NO_RULES_CHANNEL.to_owned())
                    .into(),
            ),
        )
        .on_change(move |value, _window, cx| {
            let _ = modal.update(cx, |modal, cx| {
                modal.rules_channel_draft =
                    (value.as_ref() != NO_RULES_CHANNEL).then(|| value.to_string());
                cx.notify();
            });
        })
        .into_any_element()
    }

    fn grow_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let settings = self.settings.clone();
        paper(
            PaperProps {
                variant: PaperVariant::Outlined,
                surface_role: mutualzz_ui::has_wallpaper()
                    .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
                ..paper::default_props()
            },
            cx,
        )
        .rounded(px(GROW_CARD_RADIUS))
        .p(theme_spacing(4.0))
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(t("space:community.growTitle")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("space:community.growDescription")),
                ),
        )
        .child(
            div().flex().flex_row().child(
                Button::new(
                    "space-community-apply-discovery",
                    t("space:community.applyDiscovery"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color: Color::Neutral.into(),
                        variant: Variant::Soft,
                        ..crate::components::button::default_props()
                    },
                )
                .start_decorator(Icon::new(IconName::Compass).weight(Weight::Fill))
                .on_click(move |_event, window, cx| navigate(&settings, "explore", window, cx)),
            ),
        )
        .into_any_element()
    }

    pub(super) fn community_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saving = self.saving_community;
        if self.community_has_changes(cx) {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving,
                    can_save: true,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_community(cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ =
                            reset.update(cx, |modal, cx| modal.reset_community_fields(window, cx));
                    }),
                },
                cx,
            );
        }
        let is_owner = self.client_state.read(cx).owns_space(&self.space_id);
        let grow_card = is_owner.then(|| self.grow_card(cx));
        let rules_channel_select = self.rules_channel_select(saving, cx);
        let language_select = self.community_language_select(saving, cx);
        let description_field = self.community_description_field(saving, window, cx);
        let sections = vec![
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div()
                        .child(t("space:community.rulesChannel"))
                        .into_any_element(),
                    description: Some(t("space:community.rulesChannelDescription")),
                    count: None,
                    header_action: None,
                },
                vec![rules_channel_select],
                cx,
            ),
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div().child(t("space:profile.language")).into_any_element(),
                    description: Some(t("space:profile.languageHint")),
                    count: None,
                    header_action: None,
                },
                vec![language_select],
                cx,
            ),
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div()
                        .child(t("space:profile.description"))
                        .into_any_element(),
                    description: Some(t("space:community.descriptionHint")),
                    count: None,
                    header_action: None,
                },
                vec![description_field],
                cx,
            ),
        ];
        let rules_section = self
            .rules_screening
            .update(cx, |rules, cx| rules.render_section(window, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .max_w(px(COMMUNITY_MAX_WIDTH))
            .children(grow_card)
            .children(with_dividers(sections, cx))
            .child(section_divider(cx))
            .child(rules_section)
            .into_any_element()
    }
}
