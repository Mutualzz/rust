use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::avatar::AvatarEditorMethod;
use mutualzz_protocol::User;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::avatar::avatar_draw::{AvatarDrawProps, avatar_draw};
use crate::components::avatar::avatar_upload::{AvatarUploadProps, avatar_upload};
use crate::components::avatar::avatars::{AvatarsProps, PreviousAvatarRemoved, avatars};
use crate::components::button;
use crate::components::paper::{self, embossed, paper};
use crate::components::user::user_avatar::{AvatarBadge, user_avatar, user_avatar_with_badge};
use crate::components::window_title_bar::PageTitleBar;
use crate::routes::authenticated::ChatView;

const PALETTE_WIDTH: f32 = 148.0;
const PREVIEW_WIDTH: f32 = 168.0;
const PANEL_RADIUS: f32 = 12.0;
const ITEM_RADIUS: f32 = 10.0;
const UNSELECTED_OPACITY: f32 = 0.85;
const DESCRIPTION_OPACITY: f32 = 0.7;
const LABEL_OPACITY: f32 = 0.75;
const PREVIEW_PROFILE_SIZE: f32 = 128.0;
const PREVIEWS: [(&str, f32); 4] = [
    ("settings:profile.previewMemberList", 32.0),
    ("settings:profile.previewSidebar", 48.0),
    ("settings:profile.previewMessages", 40.0),
    ("settings:profile.previewProfile", 72.0),
];

pub type MethodChange = Rc<dyn Fn(AvatarEditorMethod, &mut Window, &mut App)>;
pub type OpenAvatarStudio = MethodChange;

fn method_details(method: AvatarEditorMethod) -> (String, String, IconName) {
    match method {
        AvatarEditorMethod::Upload => (
            t("settings:expressions.upload"),
            t("settings:profile.methodUploadShort"),
            IconName::UploadSimple,
        ),
        AvatarEditorMethod::Draw => (
            t("settings:profile.methodDraw"),
            t("settings:profile.methodDrawShort"),
            IconName::PaintBrush,
        ),
        AvatarEditorMethod::Avatars => (
            t("settings:profile.methodAvatars"),
            t("settings:profile.methodAvatarsShort"),
            IconName::Images,
        ),
    }
}

pub fn avatar_editor_title_bar(
    chat: Entity<ChatView>,
    removing: bool,
    has_avatar: bool,
) -> PageTitleBar {
    let back_chat = chat.clone();
    let done_chat = chat.clone();
    let remove_chat = chat;
    let default_props = button::default_props();
    PageTitleBar {
        center_extra: None,
        title: t("settings:account.editAvatar").into(),
        back_label: t("settings:profile.close").into(),
        back_danger: false,
        on_back: Rc::new(move |window, cx| {
            back_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
        }),
        end: vec![
            Button::new(
                "avatar-studio-done",
                t("settings:profile.done"),
                ButtonProps {
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    ..default_props
                },
            )
            .on_click(move |_event, window, cx| {
                done_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
            })
            .into_any_element(),
            Button::new(
                "avatar-studio-remove",
                t("settings:profile.remove"),
                ButtonProps {
                    color: Color::Danger.into(),
                    size: SizeValue::Size(Size::Sm),
                    disabled: removing || !has_avatar,
                    ..default_props
                },
            )
            .on_click(move |_event, _window, cx| {
                remove_chat.update(cx, |chat, cx| chat.remove_avatar(cx));
            })
            .into_any_element(),
        ],
    }
}

fn method_palette(method: AvatarEditorMethod, on_change: MethodChange, cx: &App) -> AnyElement {
    let items: Vec<AnyElement> = AvatarEditorMethod::ALL
        .into_iter()
        .map(|item| {
            let (label, description, icon) = method_details(item);
            let selected = method == item;
            let change = on_change.clone();
            paper(
                PaperProps {
                    variant: if selected {
                        PaperVariant::Soft
                    } else {
                        PaperVariant::Plain
                    },
                    ..paper::default_props()
                },
                cx,
            )
            .id(SharedString::from(format!(
                "avatar-method-{}",
                item.as_query()
            )))
            .transition_properties(
                &[gpui::TransitionProperty::Background],
                mutualzz_ui::QUICK_TRANSITION,
                gpui::css_ease,
            )
            .flex_col()
            .gap(theme_spacing(0.75))
            .p(theme_spacing(1.25))
            .rounded(px(ITEM_RADIUS))
            .opacity(if selected { 1.0 } else { UNSELECTED_OPACITY })
            .cursor_pointer()
            .on_click(move |_event, window, cx| change(item, window, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(Icon::new(icon).weight(Weight::Fill))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(if selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .child(label),
                    ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .opacity(DESCRIPTION_OPACITY)
                    .child(description),
            )
            .into_any_element()
        })
        .collect();
    paper(
        PaperProps {
            variant: PaperVariant::Plain,
            elevation: embossed(4, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_shrink_0()
    .w(px(PALETTE_WIDTH))
    .min_w(px(PALETTE_WIDTH))
    .h_full()
    .gap(theme_spacing(1.25))
    .p(theme_spacing(1.25))
    .rounded(px(PANEL_RADIUS))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .font_weight(FontWeight::SEMIBOLD)
            .px(theme_spacing(0.5))
            .child(t("settings:profile.methods")),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .children(items),
    )
    .into_any_element()
}

fn preview_panel(account: &User, status: &str, rest: &RestClient, cx: &App) -> AnyElement {
    let surface = cx.theme().colors.surface.solid();
    let rows: Vec<AnyElement> = PREVIEWS
        .iter()
        .map(|(label, size)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .opacity(LABEL_OPACITY)
                        .child(t(label)),
                )
                .child(user_avatar(Some(account), rest, *size, false, cx))
                .into_any_element()
        })
        .collect();
    paper(
        PaperProps {
            variant: PaperVariant::Plain,
            elevation: embossed(4, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_shrink_0()
    .w(px(PREVIEW_WIDTH))
    .min_w(px(PREVIEW_WIDTH))
    .h_full()
    .gap(theme_spacing(1.25))
    .p(theme_spacing(1.25))
    .rounded(px(PANEL_RADIUS))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .font_weight(FontWeight::SEMIBOLD)
            .px(theme_spacing(0.5))
            .child(t("settings:fonts.preview")),
    )
    .child(
        div()
            .typography(TypographyLevel::BodyXs)
            .px(theme_spacing(0.5))
            .opacity(DESCRIPTION_OPACITY)
            .child(t("settings:profile.previewDescription")),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(theme_spacing(1.5))
            .children(rows),
    )
    .child(
        paper(
            PaperProps {
                variant: PaperVariant::Soft,
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .items_center()
        .gap(theme_spacing(1.0))
        .p(theme_spacing(1.25))
        .rounded(px(ITEM_RADIUS))
        .child(user_avatar_with_badge(
            Some(account),
            rest,
            PREVIEW_PROFILE_SIZE,
            false,
            AvatarBadge {
                status,
                cut_color: surface,
                show_offline: false,
            },
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_center()
                .opacity(LABEL_OPACITY)
                .child(SharedString::from(account.display_name().to_owned())),
        ),
    )
    .into_any_element()
}

pub struct AvatarEditorProps {
    pub method: AvatarEditorMethod,
    pub account: User,
    pub status: String,
    pub rest: RestClient,
    pub on_method_change: MethodChange,
    pub on_previous_removed: PreviousAvatarRemoved,
}

pub fn avatar_editor_page(
    props: AvatarEditorProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let editor = match props.method {
        AvatarEditorMethod::Draw => avatar_draw(
            AvatarDrawProps {
                rest: props.rest.clone(),
                on_close: None,
                on_saved: Rc::new(|_cx| {}),
            },
            window,
            cx,
        ),
        AvatarEditorMethod::Upload => avatar_upload(
            AvatarUploadProps {
                rest: props.rest.clone(),
                account: props.account.clone(),
                on_close: None,
                on_saved: Rc::new(|_cx| {}),
            },
            window,
            cx,
        ),
        AvatarEditorMethod::Avatars => avatars(
            AvatarsProps {
                rest: props.rest.clone(),
                account: props.account.clone(),
                on_close: None,
                on_saved: Rc::new(|_cx| {}),
                on_previous_removed: props.on_previous_removed.clone(),
            },
            window,
            cx,
        ),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .min_w_0()
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_row()
                .size_full()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .gap(theme_spacing(1.0))
                .px(theme_spacing(1.0))
                .py(theme_spacing(0.5))
                .child(method_palette(props.method, props.on_method_change, cx))
                .child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Plain,
                            elevation: embossed(2, 0),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .min_h_0()
                    .rounded(px(PANEL_RADIUS))
                    .overflow_hidden()
                    .child(editor),
                )
                .child(preview_panel(
                    &props.account,
                    &props.status,
                    &props.rest,
                    cx,
                )),
        )
        .into_any_element()
}
