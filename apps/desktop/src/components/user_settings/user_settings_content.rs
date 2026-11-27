use gpui::{App, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::{MessagePreferences, RestClient};
use mutualzz_ui::{IconButton, IconButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Breakpoint, Responsive, Size, SizeValue, TypographyLevel, breakpoint_for_width, theme_spacing,
};

use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::user_settings::UserSettingsPage;
use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceHandler, AppearanceProps, AppearanceValues, app_appearance_settings,
};
use crate::components::user_settings::pages::app::app_language_settings::{
    LanguageProps, app_language_settings,
};
use crate::components::user_settings::pages::app::app_messages_settings::{
    MessagesHandler, MessagesProps, app_messages_settings,
};
use crate::components::user_settings::pages::app::app_notifications_settings::{
    NotificationsHandler, NotificationsProps, NotificationsValues, app_notifications_settings,
};
use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyHandler, PrivacyProps, PrivacyValues, app_privacy_settings,
};
use crate::components::user_settings::pages::app::app_voice_video_settings::{
    VoiceVideoHandler, VoiceVideoProps, VoiceVideoValues, app_voice_video_settings,
};
use crate::components::user_settings::user_settings_sidebar::SettingsAction;

const HEADER_ELEVATION: i8 = 1;
const HEADER_ELEVATION_EMBOSSED: i8 = 3;
const BODY_ELEVATION: i8 = 1;
const BODY_ELEVATION_EMBOSSED: i8 = 2;
const CONTENT_MAX_WIDTH: f32 = 760.0;
const CLOSE_MARGIN_RIGHT: f32 = 8.0;
const SMALL_PADDING: f32 = 8.0;
const MODAL_WIDTH_FRACTION: f32 = 0.75;
const SIDEBAR_WIDTH: f32 = 200.0;

pub const MODAL_RADIUS: Responsive<f32> = Responsive {
    xs: 12.0,
    sm: Some(20.0),
    md: Some(24.0),
    lg: None,
    xl: None,
};
const TITLE_LEVEL: Responsive<TypographyLevel> = Responsive {
    xs: TypographyLevel::H6,
    sm: Some(TypographyLevel::H5),
    md: None,
    lg: None,
    xl: None,
};

pub struct SettingsPageData {
    pub appearance: AppearanceValues,
    pub on_appearance_action: AppearanceHandler,
    pub messages: MessagePreferences,
    pub on_messages_action: MessagesHandler,
    pub notifications: NotificationsValues,
    pub on_notifications_action: NotificationsHandler,
    pub privacy: PrivacyValues,
    pub on_privacy_action: PrivacyHandler,
    pub voice_video: VoiceVideoValues,
    pub on_voice_video_action: VoiceVideoHandler,
    pub on_toast: crate::components::user_settings::ToastHandler,
    pub rest: RestClient,
    pub current_user: Option<mutualzz_protocol::User>,
    pub current_status: String,
    pub page_state: gpui::Entity<UserSettingsPage>,
    pub on_log_out: crate::components::user_settings::user_settings_sidebar::SettingsAction,
    pub on_previous_avatar_removed:
        crate::components::avatar::use_previous_avatar::PreviousAvatarRemoved,
    pub on_open_avatar_studio:
        crate::components::avatar::avatar_editor::avatar_editor_page::OpenAvatarStudio,
    pub on_customize_profile: SettingsAction,
    pub expressions: Vec<mutualzz_protocol::Expression>,
    pub discord_import:
        crate::components::user_settings::pages::user::discord_import_settings::DiscordImportData,
    pub space_profiles:
        crate::components::user_settings::pages::user::space_profiles_settings::SpaceProfilesData,
    pub on_discord_unlinked:
        crate::components::user_settings::pages::app::app_connections_settings::DiscordUnlinked,
}

pub fn user_settings_content(
    page: UserSettingsPage,
    on_close: SettingsAction,
    page_data: SettingsPageData,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let is_extra_small = breakpoint == Breakpoint::Xs;
    let padding_x = if is_extra_small {
        px(SMALL_PADDING)
    } else {
        theme_spacing(3.0)
    };
    let header_padding_y = if is_extra_small {
        px(SMALL_PADDING)
    } else {
        theme_spacing(4.0)
    };
    let body_padding_y = if is_extra_small {
        px(SMALL_PADDING)
    } else {
        theme_spacing(3.0)
    };
    let modal_width = f32::from(window.viewport_size().width) * MODAL_WIDTH_FRACTION;
    let content_width =
        (modal_width - SIDEBAR_WIDTH - f32::from(padding_x) * 2.0).min(CONTENT_MAX_WIDTH);
    let page_body = match page {
        UserSettingsPage::Appearance => Some(
            app_appearance_settings(
                AppearanceProps {
                    values: page_data.appearance,
                    content_width,
                    on_action: page_data.on_appearance_action,
                },
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Messages => Some(
            app_messages_settings(
                MessagesProps {
                    values: page_data.messages,
                    rest: page_data.rest,
                    on_action: page_data.on_messages_action,
                },
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Notifications => Some(
            app_notifications_settings(
                NotificationsProps {
                    values: page_data.notifications,
                    on_action: page_data.on_notifications_action,
                },
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::RegisteredGames => Some(
            crate::components::user_settings::pages::app::app_registered_games_settings::app_registered_games_settings(
                &page_data.rest,
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Connections => Some(
            crate::components::user_settings::pages::app::app_connections_settings::app_connections_settings(
                crate::components::user_settings::pages::app::app_connections_settings::ConnectionsProps {
                    rest: page_data.rest.clone(),
                    toast: page_data.on_toast.clone(),
                    discord_linked: page_data
                        .current_user
                        .as_ref()
                        .is_some_and(|user| user.discord_id.as_deref().is_some_and(|id| !id.is_empty())),
                    on_discord_unlinked: page_data.on_discord_unlinked.clone(),
                },
                window,
                cx,
            ),
        ),
        UserSettingsPage::Keybinds => Some(
            crate::components::user_settings::pages::app::app_keybinds_settings::app_keybinds_settings(
                window, cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Desktop => Some(
            crate::components::user_settings::pages::app::app_desktop_settings::app_desktop_settings(
                window, cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Profile => page_data.current_user.clone().map(|account| {
            crate::components::user_settings::pages::user::user_profile_settings::user_profile_settings(
                crate::components::user_settings::pages::user::user_profile_settings::ProfileSettingsProps {
                    account,
                    status: page_data.current_status.clone(),
                    rest: page_data.rest.clone(),
                    on_close_settings: on_close.clone(),
                    on_previous_removed: page_data.on_previous_avatar_removed.clone(),
                    on_open_studio: page_data.on_open_avatar_studio.clone(),
                    on_customize_profile: page_data.on_customize_profile.clone(),
                    space_profiles: page_data.space_profiles.clone(),
                },
                window,
                cx,
            )
        }),
        UserSettingsPage::MyAccount => page_data.current_user.map(|account| {
            crate::components::user_settings::pages::user::user_account_settings::user_account_settings(
                crate::components::user_settings::pages::user::user_account_settings::AccountProps {
                    account,
                    status: page_data.current_status,
                    rest: page_data.rest,
                    toast: page_data.on_toast,
                    page_state: page_data.page_state,
                    on_log_out: page_data.on_log_out,
                    on_open_studio: page_data.on_open_avatar_studio,
                },
                window,
                cx,
            )
        }),
        UserSettingsPage::Expressions => Some(
            crate::components::user_settings::pages::user::expressions::user_expressions_settings::user_expressions_settings(
                crate::components::user_settings::pages::user::expressions::user_expressions_settings::ExpressionsProps {
                    rest: page_data.rest.clone(),
                    expressions: page_data.expressions.clone(),
                    author_id: page_data.current_user.as_ref().map(|user| user.id.clone()),
                },
                window,
                cx,
            ),
        ),
        UserSettingsPage::DiscordImport => Some(
            crate::components::user_settings::pages::user::discord_import_settings::discord_import_settings(
                page_data.discord_import.clone(),
                window,
                cx,
            ),
        ),
        UserSettingsPage::Applications => Some(
            crate::components::user_settings::pages::user::user_applications_settings::user_applications_settings(
                &page_data.rest,
                page_data.on_toast.clone(),
                window,
                cx,
            ),
        ),
        UserSettingsPage::Sessions => Some(
            crate::components::user_settings::pages::user::user_sessions_settings::user_sessions_settings(
                &page_data.rest,
                page_data.on_toast,
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Privacy => Some(
            app_privacy_settings(
                PrivacyProps {
                    values: page_data.privacy,
                    rest: page_data.rest,
                    on_action: page_data.on_privacy_action,
                },
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::VoiceAndVideo => Some(
            app_voice_video_settings(
                VoiceVideoProps {
                    values: page_data.voice_video,
                    on_action: page_data.on_voice_video_action,
                },
                window,
                cx,
            )
            .into_any_element(),
        ),
        UserSettingsPage::Language => Some(
            app_language_settings(
                LanguageProps {
                    convert_emoticons: page_data.privacy.preferences.convert_emoticons,
                    on_action: page_data.on_privacy_action,
                },
                cx,
            )
            .into_any_element(),
        ),
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .w_full()
        .child(
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(
                        HEADER_ELEVATION_EMBOSSED,
                        HEADER_ELEVATION,
                    ),
                    ..paper::default_props()
                },
                cx,
            )
            .border_t_0()
            .border_l_0()
            .rounded_tr(px(MODAL_RADIUS.resolve(breakpoint)))
            .px(padding_x)
            .py(header_padding_y)
            .justify_between()
            .items_center()
            .child(
                div()
                    .typography(TITLE_LEVEL.resolve(breakpoint))
                    .font_family(MONOSPACE_FONT)
                    .child(page.title()),
            )
            .child(
                div().mr(px(CLOSE_MARGIN_RIGHT)).child(
                    IconButton::new(
                        "user-settings-close",
                        Icon::new(IconName::X),
                        IconButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(move |_event, window, cx| on_close(window, cx)),
                ),
            ),
        )
        .child(
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(
                        BODY_ELEVATION_EMBOSSED,
                        BODY_ELEVATION,
                    ),
                    ..paper::default_props()
                },
                cx,
            )
            .id("user-settings-body")
            .transition_properties(
                &[gpui::TransitionProperty::Background],
                mutualzz_ui::QUICK_TRANSITION,
                gpui::css_ease,
            )
            .border_t_0()
            .border_l_0()
            .border_b_0()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .w_full()
            .flex_col()
            .gap(theme_spacing(1.25))
            .px(padding_x)
            .py(body_padding_y)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_w(px(CONTENT_MAX_WIDTH))
                    .children(page_body),
            ),
        )
}
