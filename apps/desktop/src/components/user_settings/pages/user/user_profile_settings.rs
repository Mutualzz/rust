use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FontWeight, SharedString, Window, div, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, ModalCloseHandler, PaperProps, PaperVariant,
    StyledTypography, paper as ui_paper,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width,
    parse_css_color, theme_spacing,
};

use crate::components::avatar::avatar_editor::avatar_draw::{AvatarDrawProps, avatar_draw};
use crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio;
use crate::components::avatar::avatar_editor::avatar_upload::{AvatarUploadProps, avatar_upload};
use crate::components::avatar::avatar_editor::avatars::{AvatarsProps, avatars};
use crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved;
use crate::components::modals::modal_form::FormDone;

use crate::components::settings::SettingsAction;
use crate::components::settings::settings_card::{
    card_heading, flush_settings_card, settings_card,
};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};
use mutualzz_client::avatar::AvatarEditorMethod;

const CARD_RADIUS: f32 = 12.0;
const BANNER_HEIGHT: f32 = 72.0;
const AVATAR_SIZE: f32 = 88.0;
const HEADER_OVERLAP: f32 = 5.5;
const NAME_LINE_HEIGHT: f32 = 1.2;
const MUTED_OPACITY: f32 = 0.75;
const METHOD_ICON_SIZE: f32 = 22.0;
const METHOD_ICON_RADIUS: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuickModal {
    Upload,
    Draw,
    Avatars,
}

pub struct ProfileSettingsState {
    removing_avatar: bool,
    quick_modal: Option<QuickModal>,
}

impl ProfileSettingsState {
    fn remove_avatar(&mut self, rest: RestClient, on_removed: FormDone, cx: &mut Context<Self>) {
        self.removing_avatar = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_me(serde_json::json!({ "avatar": null })).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.removing_avatar = false;
                if result.is_ok() {
                    on_removed(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub struct ProfileSettingsProps {
    pub account: User,
    pub status: String,
    pub rest: RestClient,
    pub on_close_settings: SettingsAction,
    pub on_previous_removed: PreviousAvatarRemoved,
    pub on_open_studio: OpenAvatarStudio,
}

pub fn user_profile_settings(
    props: ProfileSettingsProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("profile-settings-state", cx, |_window, _cx| {
        ProfileSettingsState {
            removing_avatar: false,
            quick_modal: None,
        }
    });
    let ProfileSettingsProps {
        account,
        status,
        rest,
        on_close_settings,
        on_previous_removed,
        on_open_studio,
    } = props;
    let snapshot = state.read(cx);
    let removing_avatar = snapshot.removing_avatar;
    let quick_modal = snapshot.quick_modal;
    let theme = cx.theme().clone();
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));

    let accent = account.accent_color.as_deref().and_then(parse_css_color);

    let header = flush_settings_card(cx)
        .child(
            ui_paper(
                PaperProps {
                    variant: PaperVariant::Solid,
                    color: accent.map_or(ColorValue::Theme(Color::Neutral), ColorValue::Custom),
                    ..PaperProps::default()
                },
                cx,
            )
            .h(px(BANNER_HEIGHT))
            .w_full()
            .rounded_t(px(CARD_RADIUS)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(2.0))
                .pb(theme_spacing(2.0))
                .mt(-theme_spacing(HEADER_OVERLAP))
                .child(user_avatar_with_badge(
                    Some(&account),
                    &rest,
                    AVATAR_SIZE,
                    false,
                    AvatarBadge {
                        member_cosmetics: None,
                        member_avatar: None,
                        status: &status,
                        cut_color: theme.colors.surface.solid(),
                        show_offline: false,
                    },
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(theme_spacing(0.25))
                        .pb(theme_spacing(0.5))
                        .child(
                            div()
                                .typography(TypographyLevel::TitleMd)
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(relative(NAME_LINE_HEIGHT))
                                .child(SharedString::from(account.display_name().to_owned())),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .opacity(MUTED_OPACITY)
                                .child(format!("@{}", account.username)),
                        ),
                ),
        );

    let studio_card = settings_card(cx)
        .children(card_heading(
            Some(t("settings:profile.avatarStudio").into()),
            Some(t("settings:profile.avatarStudioDescriptionDesktop").into()),
            cx,
        ))
        .child({
            let open = on_open_studio.clone();
            Button::new(
                "profile-open-avatar-studio",
                t("settings:profile.openAvatarStudio"),
                ButtonProps::default(),
            )
            .on_click(move |_event, window, cx| open(AvatarEditorMethod::Upload, window, cx))
        });

    let methods: [(AvatarEditorMethod, String, String, IconName, QuickModal); 3] = [
        (
            AvatarEditorMethod::Upload,
            t("settings:profile.methodUpload"),
            t("settings:profile.methodUploadDescriptionDesktop"),
            IconName::UploadSimple,
            QuickModal::Upload,
        ),
        (
            AvatarEditorMethod::Draw,
            t("settings:profile.methodDraw"),
            t("settings:profile.methodDrawDescription"),
            IconName::PaintBrush,
            QuickModal::Draw,
        ),
        (
            AvatarEditorMethod::Avatars,
            t("settings:profile.methodAvatars"),
            t("settings:profile.methodAvatarsDescription"),
            IconName::Images,
            QuickModal::Avatars,
        ),
    ];
    let method_cards = methods
        .into_iter()
        .map(|(method, title, description, icon, quick)| {
            let open_state = state.clone();
            let open_studio = on_open_studio.clone();
            settings_card(cx)
                .id(SharedString::from(format!(
                    "profile-method-{}",
                    method.as_query()
                )))
                .cursor_pointer()
                .on_click(move |_event, window, cx| open_studio(method, window, cx))
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(
                    ui_paper(
                        PaperProps {
                            variant: PaperVariant::Plain,
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .items_center()
                    .justify_center()
                    .p(theme_spacing(1.0))
                    .rounded(px(METHOD_ICON_RADIUS))
                    .child(
                        Icon::new(icon)
                            .weight(Weight::Fill)
                            .size(px(METHOD_ICON_SIZE)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(theme_spacing(0.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .opacity(MUTED_OPACITY)
                                .child(description),
                        ),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("profile-quick-edit-{}", method.as_query())),
                        t("settings:profile.quickEdit"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            variant: Variant::Soft,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        open_state.update(cx, |state, cx| {
                            state.quick_modal = Some(quick);
                            cx.notify();
                        });
                    }),
                )
        })
        .collect::<Vec<_>>();

    let remove_state = state.clone();
    let remove_rest = rest.clone();
    let window_handle = window.window_handle();
    let close_after_remove = on_close_settings.clone();
    let remove_button = div().flex().child(
        Button::new(
            "profile-remove-avatar",
            t("settings:profile.removeCurrentAvatar"),
            ButtonProps {
                color: Color::Danger.into(),
                size: SizeValue::Size(Size::Sm),
                disabled: removing_avatar || account.avatar.is_none(),
                ..ButtonProps::default()
            },
        )
        .on_click(move |_event, _window, cx| {
            let rest = remove_rest.clone();
            let close = close_after_remove.clone();
            let on_removed: FormDone = Rc::new(move |cx| {
                let close = close.clone();
                let _ = window_handle.update(cx, move |_view, window, cx| close(window, cx));
            });
            remove_state.update(cx, |state, cx| state.remove_avatar(rest, on_removed, cx));
        }),
    );

    let close_state = state.clone();
    let close_quick: ModalCloseHandler = Rc::new(move |_window, cx| {
        close_state.update(cx, |state, cx| {
            state.quick_modal = None;
            cx.notify();
        });
    });
    let saved_handle = window.window_handle();
    let close_settings_after_save = on_close_settings.clone();
    let upload_handle = window.window_handle();
    let close_settings_after_upload = on_close_settings.clone();
    let draw_handle = window.window_handle();
    let close_settings_after_draw = on_close_settings.clone();
    let quick = quick_modal.map(|modal| match modal {
        QuickModal::Draw => avatar_draw(
            AvatarDrawProps {
                rest: rest.clone(),
                on_close: close_quick.clone(),
                on_saved: Rc::new(move |cx| {
                    let close = close_settings_after_draw.clone();
                    let _ = draw_handle.update(cx, move |_view, window, cx| close(window, cx));
                }),
            },
            window,
            cx,
        ),
        QuickModal::Upload => avatar_upload(
            AvatarUploadProps {
                rest: rest.clone(),
                account: account.clone(),
                on_close: close_quick.clone(),
                on_saved: Rc::new(move |cx| {
                    let close = close_settings_after_upload.clone();
                    let _ = upload_handle.update(cx, move |_view, window, cx| close(window, cx));
                }),
            },
            window,
            cx,
        ),
        QuickModal::Avatars => avatars(
            AvatarsProps {
                rest: rest.clone(),
                account: account.clone(),
                on_close: close_quick.clone(),
                on_saved: Rc::new(move |cx| {
                    let close = close_settings_after_save.clone();
                    let _ = saved_handle.update(cx, move |_view, window, cx| close(window, cx));
                }),
                on_previous_removed: on_previous_removed.clone(),
            },
            window,
            cx,
        ),
    });

    let gap = if breakpoint == Breakpoint::Xs {
        theme_spacing(1.25)
    } else {
        theme_spacing(2.0)
    };
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(gap)
        .child(header)
        .child(studio_card)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.0))
                .children(method_cards),
        )
        .child(remove_button)
        .children(quick)
        .into_any_element()
}
