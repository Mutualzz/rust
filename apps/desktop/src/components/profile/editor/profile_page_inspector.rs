use gpui::{AnyElement, App, Entity, FontWeight, SharedString, div, img, prelude::*, px};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ProfileBlockContent;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, InputColor, InputColorProps,
    InputProps, PaperProps, PaperVariant, StyledTypography,
};
use mutualzz_ui_core::{
    Breakpoint, Color, Responsive, Size, SizeValue, TypographyLevel, theme_spacing,
};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::paper::{self, paper};
use crate::components::profile::editor::profile_asset_upload::BlockAsset;
use crate::components::profile::editor::profile_badges_panel::profile_badges_panel;
use crate::components::profile::editor::profile_block_music_picker::{
    MusicPickerTarget, profile_music_picker,
};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_inspector_field::inspector_field_label;
use crate::components::profile::editor::profile_markdown_field::{
    MarkdownFieldProps, profile_markdown_field,
};
use crate::components::profile::editor::utils::profile_editor::ProfileDraft;
use crate::components::profile::shared::focused_cover::FocusedCover;

const CARD_RADIUS: f32 = 10.0;
const PRONOUNS_MAX_LENGTH: usize = 32;
const BIO_MAX_LENGTH: usize = 512;
const BANNER_PREVIEW_HEIGHT: f32 = 112.0;
const BANNER_PREVIEW_SIZE: u32 = 1024;
const BACKGROUND_PREVIEW_HEIGHT: f32 = 72.0;
const PREVIEW_RADIUS: f32 = 8.0;
const DEFAULT_BANNER_FOCUS: f64 = 50.0;
const DEFAULT_BACKGROUND_COLOR: &str = "#1a1a2e";
const HINT_OPACITY: f32 = 0.55;
const FIT_TITLE_OPACITY: f32 = 0.65;
const LABEL_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodySm,
    sm: Some(TypographyLevel::BodyMd),
    md: None,
    lg: None,
    xl: None,
};
const DESCRIPTION_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::BodyXs,
    sm: Some(TypographyLevel::BodySm),
    md: None,
    lg: None,
    xl: None,
};
const INPUT_SIZE: Responsive<Size> = Responsive {
    xs: Size::Md,
    sm: Some(Size::Lg),
    md: None,
    lg: None,
    xl: None,
};
const FIELD_GAP: Responsive<f32> = Responsive {
    xs: 0.125,
    sm: Some(0.25),
    md: Some(0.5),
    lg: None,
    xl: None,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagePanelTab {
    #[default]
    Profile,
    Background,
    Style,
    Music,
}

const PAGE_TABS: [(PagePanelTab, &str); 4] = [
    (
        PagePanelTab::Profile,
        "settings:profile.inspector.pageTabs.profile",
    ),
    (
        PagePanelTab::Background,
        "settings:profile.inspector.pageTabs.background",
    ),
    (
        PagePanelTab::Style,
        "settings:profile.inspector.pageTabs.style",
    ),
    (
        PagePanelTab::Music,
        "settings:profile.inspector.pageTabs.music",
    ),
];

const BACKGROUND_FITS: [(&str, &str, &str); 4] = [
    (
        "fill",
        "settings:profile.inspector.backgroundImageFit.fill",
        "settings:profile.inspector.backgroundImageFit.fillHint",
    ),
    (
        "fitWidth",
        "settings:profile.inspector.backgroundImageFit.fitWidth",
        "settings:profile.inspector.backgroundImageFit.fitWidthHint",
    ),
    (
        "repeatDown",
        "settings:profile.inspector.backgroundImageFit.repeatDown",
        "settings:profile.inspector.backgroundImageFit.repeatDownHint",
    ),
    (
        "tile",
        "settings:profile.inspector.backgroundImageFit.tile",
        "settings:profile.inspector.backgroundImageFit.tileHint",
    ),
];

fn is_hash(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|character| character.is_ascii_hexdigit() || character == '_')
}

fn setting_card(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(theme_spacing(2.5))
    .p(theme_spacing(1.5))
    .rounded(px(CARD_RADIUS))
}

fn field_hint(text: &str) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .opacity(HINT_OPACITY)
        .line_height(gpui::relative(1.4))
        .child(text.to_owned())
        .into_any_element()
}

fn typing_text_preview(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    cx: &App,
) -> AnyElement {
    let name = state
        .read(cx)
        .client_state
        .as_ref()
        .and_then(|client| client.read(cx).current_user.as_ref())
        .map(|user| user.display_name().to_owned())
        .unwrap_or_default();
    let text = match draft
        .typing_text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        Some(custom) => t_args(
            "chat:typing.oneCustom",
            &[("name", &name), ("text", &custom)],
        ),
        None => t_args("chat:typing.one", &[("name", &name)]),
    };
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.secondary)
        .child(text)
        .into_any_element()
}

fn small_button(id: &'static str, label: &str) -> Button {
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: Color::Neutral.into(),
            ..ButtonProps::default()
        },
    )
}

fn draft_input(
    state: &Entity<ProfileEditorState>,
    id: &'static str,
    value: String,
    placeholder: &str,
    apply: fn(&mut ProfileDraft, String),
) -> AnyElement {
    let input_state = state.clone();
    ControlledInput::new(id, ControlledInputKind::Single(InputProps::default()))
        .value(value)
        .placeholder(placeholder)
        .on_change(move |text, _window, cx| {
            let text = text.to_string();
            input_state.update(cx, |state, cx| {
                state.update_draft(cx, |draft| apply(draft, text))
            });
        })
        .into_any_element()
}

fn upload_button(
    state: &Entity<ProfileEditorState>,
    id: &'static str,
    label: &str,
    asset: BlockAsset,
    cx: &App,
) -> Button {
    let uploading = state.read(cx).uploading_block_asset == Some(asset);
    let upload_state = state.clone();
    Button::new(
        id,
        label,
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            color: Color::Neutral.into(),
            loading: uploading,
            ..ButtonProps::default()
        },
    )
    .on_click(move |_event, _window, cx| {
        upload_state.update(cx, |state, cx| state.pick_block_asset(asset, cx));
    })
}

fn clear_draft_button(
    state: &Entity<ProfileEditorState>,
    id: &'static str,
    label: &str,
    apply: fn(&mut ProfileDraft),
) -> Button {
    let clear_state = state.clone();
    small_button(id, label).on_click(move |_event, _window, cx| {
        clear_state.update(cx, |state, cx| state.update_draft(cx, apply));
    })
}

fn profile_tab(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    owner_id: &str,
    cx: &App,
) -> Vec<AnyElement> {
    let rest = state.read(cx).rest().clone();
    let bio_state = state.clone();
    let banner_focus = draft
        .blocks
        .iter()
        .find_map(|block| match &block.content {
            ProfileBlockContent::Header { banner_focus_y, .. } => Some(*banner_focus_y),
            _ => None,
        })
        .flatten()
        .unwrap_or(DEFAULT_BANNER_FOCUS);
    let banner_preview = draft
        .banner
        .as_deref()
        .filter(|banner| !banner.is_empty())
        .map(|banner| {
            rest.profile_banner_url(
                owner_id,
                banner,
                BANNER_PREVIEW_SIZE,
                !mutualzz_ui::reduced_motion(),
            )
        });
    let banner_value = draft
        .banner
        .clone()
        .filter(|banner| !is_hash(banner))
        .unwrap_or_default();
    let space_section =
        crate::components::profile::editor::profile_space_fields_panel::profile_space_fields_panel(
            state, draft, cx,
        );
    let in_space = state.read(cx).selected_space_id.is_some();
    let (bio_max_length, allow_banner_url) = if in_space {
        (
            crate::components::profile::editor::utils::space_profile_draft::SPACE_BIO_MAX_LENGTH,
            false,
        )
    } else {
        (BIO_MAX_LENGTH, true)
    };
    let pronouns_input = if in_space {
        draft_input(
            state,
            "page-pronouns",
            draft.pronouns.clone(),
            &t("settings:profile.editor.pronounsPlaceholder"),
            |draft, text| {
                let units: Vec<u16> = text
                    .encode_utf16()
                    .take(crate::components::profile::editor::utils::space_profile_draft::SPACE_PRONOUNS_MAX_LENGTH)
                    .collect();
                draft.pronouns = String::from_utf16_lossy(&units);
            },
        )
    } else {
        draft_input(
            state,
            "page-pronouns",
            draft.pronouns.clone(),
            &t("settings:profile.editor.pronounsPlaceholder"),
            |draft, text| {
                let units: Vec<u16> = text.encode_utf16().take(PRONOUNS_MAX_LENGTH).collect();
                draft.pronouns = String::from_utf16_lossy(&units);
            },
        )
    };
    let mut cards: Vec<AnyElement> = space_section.into_iter().collect();
    cards.extend([
        setting_card(cx)
            .child(inspector_field_label(t("settings:profile.editor.pronouns")))
            .child(pronouns_input)
            .child(inspector_field_label(t("settings:profile.editor.bio")))
            .child(profile_markdown_field(
                MarkdownFieldProps {
                    id: "page-bio".into(),
                    value: draft.bio.clone(),
                    placeholder: t("settings:profile.editor.bioPlaceholder").into(),
                    max_length: Some(bio_max_length),
                    focus_request: None,
                    min_height: 22.0,
                },
                &rest,
                move |bio, _window, cx| {
                    bio_state.update(cx, |state, cx| {
                        state.update_draft(cx, |draft| draft.bio = bio)
                    });
                },
            ))
            .into_any_element(),
        setting_card(cx)
            .child(inspector_field_label(t(
                "settings:profile.inspector.bannerImage",
            )))
            .children(banner_preview.map(|url| {
                div()
                    .w_full()
                    .h(px(BANNER_PREVIEW_HEIGHT))
                    .rounded(px(PREVIEW_RADIUS))
                    .overflow_hidden()
                    .child(FocusedCover {
                        id: "page-banner-preview".into(),
                        url,
                        focus_y: (banner_focus / 100.0) as f32,
                    })
            }))
            .when(allow_banner_url, |card| {
                card.child(draft_input(
                    state,
                    "page-banner-url",
                    banner_value,
                    &if draft.banner.is_some() {
                        t("settings:profile.inspector.imageUploaded")
                    } else {
                        t("settings:profile.inspector.pasteImageUrl")
                    },
                    |draft, text| draft.banner = (!text.is_empty()).then_some(text),
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .child(upload_button(
                        state,
                        "page-banner-upload",
                        &t("settings:expressions.upload"),
                        BlockAsset::Banner,
                        cx,
                    ))
                    .when(draft.banner.is_some(), |row| {
                        row.child(clear_draft_button(
                            state,
                            "page-banner-remove",
                            &t("settings:profile.remove"),
                            |draft| draft.banner = None,
                        ))
                    }),
            )
            .child(field_hint(&t("settings:profile.inspector.bannerHint")))
            .into_any_element(),
    ]);
    if let Some(panel) = profile_badges_panel(state, cx) {
        cards.push(
            setting_card(cx)
                .child(inspector_field_label(t(
                    "settings:profile.inspector.appearance.badges.title",
                )))
                .child(field_hint(&t(
                    "settings:profile.inspector.appearance.badges.hint",
                )))
                .child(panel)
                .into_any_element(),
        );
    }
    cards
}

fn background_tab(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    owner_id: &str,
    breakpoint: Breakpoint,
    cx: &App,
) -> Vec<AnyElement> {
    let rest = state.read(cx).rest().clone();
    let color_state = state.clone();
    let background_preview = draft
        .background_image
        .as_deref()
        .filter(|image| !image.is_empty())
        .map(|image| rest.profile_background_url(owner_id, image, !mutualzz_ui::reduced_motion()));
    let background_value = draft
        .background_image
        .clone()
        .filter(|image| !is_hash(image))
        .unwrap_or_default();
    let current_fit = draft
        .background_image_fit
        .clone()
        .unwrap_or_else(|| "fill".to_owned());
    let fit_hint = BACKGROUND_FITS
        .iter()
        .find(|(value, _, _)| *value == current_fit)
        .map_or(BACKGROUND_FITS[0].2, |(_, _, hint)| *hint);
    let card = setting_card(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(theme_spacing(FIELD_GAP.resolve(breakpoint)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .typography(LABEL_LEVEL.resolve(breakpoint))
                                .font_weight(FontWeight::MEDIUM)
                                .child(t("settings:profile.inspector.backgroundColor")),
                        )
                        .child(
                            div()
                                .typography(DESCRIPTION_LEVEL.resolve(breakpoint))
                                .child(t("settings:profile.inspector.backgroundColorDescription")),
                        ),
                )
                .child(
                    InputColor::new(
                        "page-background-color",
                        draft
                            .background_color
                            .clone()
                            .unwrap_or_else(|| DEFAULT_BACKGROUND_COLOR.to_owned()),
                        InputColorProps {
                            size: SizeValue::Size(INPUT_SIZE.resolve(breakpoint)),
                            full_width: true,
                            show_random: true,
                            ..InputColorProps::default()
                        },
                    )
                    .on_change(move |color, _window, cx| {
                        if color.is_empty() {
                            return;
                        }
                        let color = color.to_string();
                        color_state.update(cx, |state, cx| {
                            state.update_draft(cx, |draft| draft.background_color = Some(color))
                        });
                    }),
                ),
        )
        .when(draft.background_color.is_some(), |card| {
            card.child(clear_draft_button(
                state,
                "page-background-color-reset",
                &t("settings:profile.inspector.resetBackgroundColor"),
                |draft| draft.background_color = None,
            ))
        })
        .child(inspector_field_label(t(
            "settings:profile.inspector.backgroundImage",
        )))
        .children(background_preview.map(|url| {
            img(url)
                .w_full()
                .h(px(BACKGROUND_PREVIEW_HEIGHT))
                .object_fit(gpui::ObjectFit::Cover)
                .rounded(px(PREVIEW_RADIUS))
        }))
        .child(draft_input(
            state,
            "page-background-url",
            background_value,
            &if draft.background_image.is_some() {
                t("settings:profile.inspector.imageUploaded")
            } else {
                t("settings:profile.inspector.backgroundImageUrl")
            },
            |draft, text| draft.background_image = (!text.is_empty()).then_some(text),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.0))
                .child(upload_button(
                    state,
                    "page-background-upload",
                    &t("settings:profile.inspector.uploadImage"),
                    BlockAsset::Background,
                    cx,
                ))
                .when(draft.background_image.is_some(), |row| {
                    row.child(clear_draft_button(
                        state,
                        "page-background-remove",
                        &t("settings:profile.remove"),
                        |draft| draft.background_image = None,
                    ))
                }),
        )
        .when(draft.background_image.is_some(), |card| {
            let group = BACKGROUND_FITS
                .iter()
                .map(|(value, label, _)| {
                    let value = *value;
                    let fit_state = state.clone();
                    Button::new(
                        SharedString::from(format!("page-background-fit-{value}")),
                        t(label),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            selected: current_fit == value,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        fit_state.update(cx, |state, cx| {
                            state.update_draft(cx, |draft| {
                                draft.background_image_fit =
                                    (value != "fill").then(|| value.to_owned())
                            })
                        });
                    })
                })
                .fold(
                    ButtonGroup::new(ButtonGroupProps {
                        color: Color::Neutral.into(),
                        ..ButtonGroupProps::default()
                    }),
                    |group, button| group.item(button),
                );
            card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .pt(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .font_weight(FontWeight::BOLD)
                            .opacity(FIT_TITLE_OPACITY)
                            .child(t("settings:profile.inspector.backgroundImageFit.title")),
                    )
                    .child(group)
                    .child(field_hint(&t(fit_hint))),
            )
        });
    vec![card.into_any_element()]
}

fn music_tab(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    cx: &App,
) -> Vec<AnyElement> {
    let uploaded_mp3 = draft.profile_music_track_id.is_none()
        && draft.profile_music_url.as_deref().is_some_and(is_hash);
    let card = setting_card(cx);
    let card = if uploaded_mp3 {
        let remove_state = state.clone();
        card.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .flex_1()
                        .opacity(0.8)
                        .child(t("settings:profile.inspector.mp3Uploaded")),
                )
                .child(
                    small_button("page-music-mp3-remove", &t("settings:profile.remove")).on_click(
                        move |_event, _window, cx| {
                            remove_state.update(cx, |state, cx| {
                                state.update_draft(cx, |draft| {
                                    draft.profile_music_url = None;
                                    draft.profile_music_title = None;
                                    draft.profile_music_author_name = None;
                                })
                            });
                        },
                    ),
                ),
        )
        .child(inspector_field_label(t(
            "settings:profile.inspector.trackInfo",
        )))
        .child(draft_input(
            state,
            "page-music-title",
            draft.profile_music_title.clone().unwrap_or_default(),
            &t("settings:profile.inspector.songTitle"),
            |draft, text| draft.profile_music_title = (!text.is_empty()).then_some(text),
        ))
        .child(draft_input(
            state,
            "page-music-artists",
            draft.profile_music_author_name.clone().unwrap_or_default(),
            &t("settings:profile.inspector.artists"),
            |draft, text| draft.profile_music_author_name = (!text.is_empty()).then_some(text),
        ))
    } else {
        let selection = draft
            .profile_music_track_selection
            .clone()
            .filter(|_| draft.profile_music_track_id.is_some());
        let card = card.child(profile_music_picker(
            state,
            MusicPickerTarget::Page,
            selection,
            cx,
        ));
        if draft.profile_music_track_id.is_some() {
            card
        } else {
            let link_value = draft
                .profile_music_url
                .clone()
                .filter(|url| !is_hash(url))
                .unwrap_or_default();
            card.child(draft_input(
                state,
                "page-music-link",
                link_value,
                &t("settings:profile.inspector.youtubeOrAppleMusicLink"),
                |draft, text| {
                    draft.profile_music_url = (!text.is_empty()).then_some(text);
                    draft.profile_music_track_id = None;
                    draft.profile_music_track_selection = None;
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.0))
                    .child(upload_button(
                        state,
                        "page-music-upload",
                        &t("settings:profile.inspector.uploadMp3"),
                        BlockAsset::ProfileMusic,
                        cx,
                    ))
                    .when(draft.profile_music_url.is_some(), |row| {
                        row.child(clear_draft_button(
                            state,
                            "page-music-clear",
                            &t("settings:profile.inspector.clear"),
                            |draft| {
                                draft.profile_music_url = None;
                                draft.profile_music_track_id = None;
                                draft.profile_music_track_selection = None;
                            },
                        ))
                    }),
            )
            .child(field_hint(&t(
                "settings:profile.inspector.profileMusicHint",
            )))
        }
    };
    vec![card.into_any_element()]
}

fn style_tab(
    state: &Entity<ProfileEditorState>,
    draft: &ProfileDraft,
    owner_id: &str,
    cx: &App,
) -> Vec<AnyElement> {
    let font_state = state.clone();
    let rest = state.read(cx).rest().clone();
    let mut cards = vec![
        setting_card(cx)
            .child(crate::components::profile::editor::compact_font_picker::CompactFontPicker {
                id: "page-font".into(),
                label: t("settings:profile.editor.pageFont").into(),
                description: Some(
                    t("settings:profile.inspector.pageFontDescription").into(),
                ),
                owner_id: (!owner_id.is_empty()).then(|| owner_id.to_owned()),
                value: draft.page_font_family.clone(),
                allow_clear: true,
                rest,
                on_change: std::rc::Rc::new(move |font, _window, cx| {
                    font_state.update(cx, |state, cx| {
                        state.update_draft(cx, |draft| draft.page_font_family = font)
                    });
                }),
            })
            .into_any_element(),
        setting_card(cx)
            .child(inspector_field_label(t("settings:profile.inspector.appearance.theme")))
            .child(field_hint(
                &t("settings:profile.inspector.appearance.themeHint"),
            ))
            .child(
                crate::components::profile::editor::profile_theme_picker::profile_theme_picker(
                    state,
                    draft.theme.as_ref(),
                    cx,
                ),
            )
            .into_any_element(),
        setting_card(cx)
            .child(inspector_field_label(t("settings:profile.inspector.appearance.nameStyle")))
            .child(
                crate::components::profile::editor::profile_name_style_panel::profile_name_style_panel(
                    state,
                    draft.display_name_style.clone(),
                    cx,
                ),
            )
            .into_any_element(),
        setting_card(cx)
            .child(inspector_field_label(t("settings:profile.inspector.appearance.typingEmojis")))
            .child(field_hint(&t(
                "settings:profile.inspector.appearance.typingEmojisHint",
            )))
            .child(
                crate::components::profile::editor::profile_typing_emojis_panel::profile_typing_emojis_panel(
                    state,
                    draft.typing_emojis.clone(),
                    draft.typing_emoji_animation.clone(),
                    cx,
                ),
            )
            .child(inspector_field_label(t("settings:profile.inspector.appearance.typingText")))
            .child(field_hint(&t(
                "settings:profile.inspector.appearance.typingTextHint",
            )))
            .child(draft_input(
                state,
                "page-typing-text",
                draft.typing_text.clone().unwrap_or_default(),
                &t("settings:profile.inspector.appearance.typingTextPlaceholder"),
                |draft, text| {
                    let units: Vec<u16> = text
                        .encode_utf16()
                        .take(mutualzz_protocol::MAX_TYPING_TEXT_LENGTH)
                        .collect();
                    let text = String::from_utf16_lossy(&units);
                    draft.typing_text = (!text.is_empty()).then_some(text);
                },
            ))
            .child(typing_text_preview(state, draft, cx))
            .into_any_element(),
    ];
    let snapshot = state.read(cx);
    if let Some((on_open, client_state)) = snapshot
        .on_open_cosmetic_creator
        .clone()
        .zip(snapshot.client_state.clone())
    {
        cards.push(
            setting_card(cx)
                .child(inspector_field_label(t(
                    "settings:profile.inspector.appearance.cosmetics",
                )))
                .child(field_hint(&t(
                    "settings:profile.inspector.appearance.cosmeticsHint",
                )))
                .child(
                    crate::components::cosmetic_creator::cosmetics_field::CosmeticsField {
                        id: "profile-editor-cosmetics".into(),
                        space_id: snapshot.selected_space_id.clone(),
                        client_state,
                        rest: snapshot.rest().clone(),
                        on_open,
                    },
                )
                .into_any_element(),
        );
    }
    cards
}

pub fn profile_page_inspector(
    state: &Entity<ProfileEditorState>,
    breakpoint: Breakpoint,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let Some(draft) = snapshot.draft().cloned() else {
        return div().into_any_element();
    };
    let tab = snapshot.page_tab;
    let owner_id = snapshot
        .client_state
        .as_ref()
        .and_then(|client_state| client_state.read(cx).current_user.as_ref())
        .map(|user| user.id.clone())
        .unwrap_or_default();
    let tabs = PAGE_TABS
        .iter()
        .map(|(value, label)| {
            let value = *value;
            let tab_state = state.clone();
            Button::new(
                SharedString::from(format!("page-tab-{label}")),
                t(label),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    selected: tab == value,
                    full_width: true,
                    expand: true,
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                tab_state.update(cx, |state, cx| {
                    state.page_tab = value;
                    cx.notify();
                });
            })
        })
        .fold(
            ButtonGroup::new(ButtonGroupProps {
                color: Color::Neutral.into(),
                full_width: true,
                ..ButtonGroupProps::default()
            }),
            |group, button| group.item(button),
        );
    let content = match tab {
        PagePanelTab::Profile => profile_tab(state, &draft, &owner_id, cx),
        PagePanelTab::Background => background_tab(state, &draft, &owner_id, breakpoint, cx),
        PagePanelTab::Style => style_tab(state, &draft, &owner_id, cx),
        PagePanelTab::Music => music_tab(state, &draft, cx),
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.5))
        .child(tabs)
        .children(content)
        .into_any_element()
}
