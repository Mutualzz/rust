use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use crate::components::cosmetics::cosmetic_motion::cosmetic_hover_scope;
use crate::components::cosmetics::cosmetic_profile_effect::CosmeticProfileEffect;
use crate::components::profile::viewer::profile_block_renderer::BlockEditing;
use gpui::{
    AnyElement, App, Entity, Hsla, ObjectFit, Pixels, SharedString, Size, Window, div, img,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::EquippedCosmetics;
use mutualzz_protocol::UserProfile;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, Skeleton, SkeletonLength,
    SkeletonProps, SkeletonVariant, StyledTypography,
};
use mutualzz_ui_core::profile_block_style::{
    ProfileBackgroundImageLayer, profile_background_image_layer,
};
use mutualzz_ui_core::profile_canvas::{
    BlockRect, CanvasRect, PROFILE_CANVAS_MAX_UNITS, PROFILE_CANVAS_REF_WIDTH,
    is_profile_block_not_shown_on_desktop, profile_content_bottom, profile_page_height,
};
use mutualzz_ui_core::{Color, TypographyLevel, parse_css_color, theme_spacing};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::profile::blocks::{BlockContext, BlockScale};
use crate::components::profile::editor::utils::profile_editor::{
    ProfileDraft, apply_preview_draft, clear_preview_draft, preview_draft, preview_space_id,
};
use crate::components::profile::editor::utils::space_profile_draft::{
    draft_avatar_override, draft_display_name_override,
};
use crate::components::profile::shared::space_profile_view::{
    SpaceProfileView, space_profile_view,
};
use crate::components::profile::viewer::profile_block_renderer::profile_block_renderer;
use crate::components::profile::viewer::profile_viewer_state::{ProfileViewerState, ViewerUser};
use crate::stores::profile_store::ProfileView;

const STATE_RADIUS: f32 = 12.0;
const STATE_MAX_WIDTH: f32 = 480.0;
const STATE_ICON_SIZE: f32 = 40.0;
const DESCRIPTION_OPACITY: f32 = 0.75;
const CANVAS_RADIUS: f32 = 12.0;
const SKELETON_MAX_WIDTH: f32 = 760.0;
const SKELETON_BANNER_HEIGHT: f32 = 200.0;
const SKELETON_BANNER_RADIUS: f32 = 16.0;
const SKELETON_AVATAR_SIZE: f32 = 112.0;
const SKELETON_AVATAR_OUTLINE: f32 = 6.0;
const SKELETON_AVATAR_OVERLAP: f32 = 48.0;
const SKELETON_GRID_GAP: f32 = 16.0;
const SKELETON_GRID_MARGIN: f32 = 32.0;
const PREVIEW_BANNER_RADIUS: f32 = 10.0;
const PREVIEW_BANNER_INSET: f32 = 6.0;
const PREVIEW_TITLE_OPACITY: f32 = 0.85;
const PREVIEW_HINT_OPACITY: f32 = 0.65;

pub type ViewerAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ProfileViewerProps {
    pub viewer: Entity<ProfileViewerState>,
    pub preview: bool,
    pub on_back_to_editor: ViewerAction,
    pub client_state: Entity<ClientState>,
    pub rest: RestClient,
    pub on_back: ViewerAction,
    pub on_customize: ViewerAction,
}

pub enum ViewerPreview {
    Off,
    Active(Box<ProfileDraft>),
    Expired,
}

pub fn viewer_preview(
    viewer: &ProfileViewerState,
    client_state: &ClientState,
    preview: bool,
    cx: &App,
) -> ViewerPreview {
    if !preview || !viewer_is_self(viewer, client_state) {
        return ViewerPreview::Off;
    }
    let ViewerUser::Found(user) = &viewer.user else {
        return ViewerPreview::Off;
    };
    let store = crate::stores::profile_store::read(cx);
    if store.own_profile_loading() || !store.own_profile().is_some_and(Option::is_some) {
        return ViewerPreview::Off;
    }
    let space_id = preview_space_id(&user.id, cx);
    match preview_draft(&user.id, space_id.as_deref(), cx) {
        Some(draft) => ViewerPreview::Active(Box::new(draft)),
        None => ViewerPreview::Expired,
    }
}

fn viewer_main_profile(
    viewer: &ProfileViewerState,
    client_state: &ClientState,
    cx: &App,
) -> Option<UserProfile> {
    let ViewerUser::Found(user) = &viewer.user else {
        return None;
    };
    let store = crate::stores::profile_store::read(cx);
    if viewer_is_self(viewer, client_state) {
        return store.own_profile().cloned().flatten();
    }
    match store.view(&user.id) {
        ProfileView::Loaded(profile) => Some(profile.clone()),
        ProfileView::Loading | ProfileView::Restricted => None,
    }
}

pub fn viewer_space_view(
    viewer: &ProfileViewerState,
    client_state: &ClientState,
    previewing: bool,
    cx: &App,
) -> Option<SpaceProfileView> {
    if previewing {
        return None;
    }
    let ViewerUser::Found(user) = &viewer.user else {
        return None;
    };
    let main_profile = viewer_main_profile(viewer, client_state, cx);
    Some(space_profile_view(
        &user.id,
        viewer.space_id.as_deref(),
        viewer.show_main,
        main_profile.as_ref(),
        client_state,
        cx,
    ))
}

pub fn viewer_switch_line(
    viewer: &Entity<ProfileViewerState>,
    client_state: &ClientState,
    previewing: bool,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let viewer_state = viewer.read(cx);
    let space_view = viewer_space_view(viewer_state, client_state, previewing, cx)?;
    let space = space_view.space.as_ref()?;
    let toggle_viewer = viewer.clone();
    Some(
        crate::components::profile::shared::profile_view_switch_line::profile_view_switch_line(
            crate::components::profile::shared::profile_view_switch_line::ProfileViewSwitchProps {
                id: "profile-viewer-view-switch".into(),
                space,
                showing_space: space_view.showing_space,
                focus_handle: &viewer_state.view_switch_focus,
                on_toggle: Rc::new(move |_window, cx| {
                    toggle_viewer.update(cx, |viewer, cx| {
                        viewer.show_main = !viewer.show_main;
                        cx.notify();
                    });
                }),
            },
            rest,
            cx,
        ),
    )
}

pub enum ViewerProfile {
    Loading,
    Missing,
    Empty {
        is_self: bool,
    },
    Loaded {
        profile: Box<UserProfile>,
        user: Box<mutualzz_protocol::User>,
    },
}

pub fn viewer_title(viewer: &ProfileViewerState, client_state: &ClientState) -> SharedString {
    match &viewer.user {
        ViewerUser::Found(user) => {
            let is_self = client_state
                .current_user
                .as_ref()
                .is_some_and(|current| current.id == user.id);
            if is_self {
                t("settings:profile.viewer.yourProfile").into()
            } else {
                t_args(
                    "settings:profile.viewer.userProfile",
                    &[("name", &user.display_name())],
                )
                .into()
            }
        }
        _ => t("settings:profile.viewer.title").into(),
    }
}

pub fn viewer_is_self(viewer: &ProfileViewerState, client_state: &ClientState) -> bool {
    matches!(&viewer.user, ViewerUser::Found(user) if client_state.current_user.as_ref().is_some_and(|current| current.id == user.id))
}

fn resolve_profile(
    viewer: &ProfileViewerState,
    client_state: &ClientState,
    draft: Option<&ProfileDraft>,
    merged: Option<&UserProfile>,
    cx: &App,
) -> ViewerProfile {
    let user = match &viewer.user {
        ViewerUser::Loading => return ViewerProfile::Loading,
        ViewerUser::Missing => return ViewerProfile::Missing,
        ViewerUser::Found(user) => user,
    };
    let is_self = viewer_is_self(viewer, client_state);
    let profile = if is_self {
        let store = crate::stores::profile_store::read(cx);
        match store.own_profile() {
            Some(profile) => profile.clone(),
            None if store.own_profile_failed() => None,
            None => return ViewerProfile::Loading,
        }
    } else {
        let store = crate::stores::profile_store::read(cx);
        match store.view(&user.id) {
            ProfileView::Loaded(profile) => Some(profile.clone()),
            ProfileView::Restricted => return ViewerProfile::Missing,
            ProfileView::Loading if store.fetch_done(&user.id) => return ViewerProfile::Missing,
            ProfileView::Loading => return ViewerProfile::Loading,
        }
    };
    let profile = profile.map(|profile| match (draft, merged) {
        (Some(draft), _) => apply_preview_draft(&profile, draft),
        (None, Some(merged)) => merged.clone(),
        (None, None) => profile,
    });
    match profile {
        None if is_self => ViewerProfile::Empty { is_self: true },
        None => ViewerProfile::Missing,
        Some(profile) if !profile.configured => ViewerProfile::Empty { is_self },
        Some(profile) => ViewerProfile::Loaded {
            profile: Box::new(profile),
            user: user.clone(),
        },
    }
}

fn state_card(
    icon: Option<Icon>,
    title: &str,
    description: &str,
    action: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    div()
        .flex()
        .size_full()
        .items_center()
        .justify_center()
        .p(theme_spacing(4.0))
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Outlined,
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .items_center()
            .gap(theme_spacing(1.5))
            .p(theme_spacing(4.0))
            .max_w(px(STATE_MAX_WIDTH))
            .rounded(px(STATE_RADIUS))
            .children(icon)
            .child(
                div()
                    .typography(TypographyLevel::TitleMd)
                    .text_center()
                    .child(title.to_owned()),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_center()
                    .opacity(DESCRIPTION_OPACITY)
                    .child(description.to_owned()),
            )
            .children(action),
        )
        .into_any_element()
}

pub fn customize_profile_button(
    id: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    Button::new(
        id,
        t("settings:profile.customizeProfile"),
        ButtonProps {
            color: Color::Primary.into(),
            ..button::default_props()
        },
    )
    .on_click(move |_event, window, cx| on_click(window, cx))
}

fn page_skeleton(cx: &App) -> AnyElement {
    let background = cx.theme().colors.background.solid();
    let rounded = |id: &'static str, height: f32| {
        Skeleton::new(
            id,
            SkeletonProps {
                variant: SkeletonVariant::Rounded,
                height: Some(height),
                ..SkeletonProps::default()
            },
        )
    };
    let text = |id: &'static str, width: f32, font_size: f32| {
        Skeleton::new(
            id,
            SkeletonProps {
                width: Some(SkeletonLength::Fraction(width)),
                font_size: Some(font_size),
                ..SkeletonProps::default()
            },
        )
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .overflow_hidden()
        .p(theme_spacing(3.0))
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .max_w(px(SKELETON_MAX_WIDTH))
                .child(Skeleton::new(
                    "profile-skeleton-banner",
                    SkeletonProps {
                        variant: SkeletonVariant::Rounded,
                        height: Some(SKELETON_BANNER_HEIGHT),
                        radius: Some(SKELETON_BANNER_RADIUS),
                        ..SkeletonProps::default()
                    },
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_end()
                        .gap(theme_spacing(2.0))
                        .px(theme_spacing(3.0))
                        .mt(px(-SKELETON_AVATAR_OVERLAP))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .rounded_full()
                                .border(px(SKELETON_AVATAR_OUTLINE))
                                .border_color(background)
                                .child(Skeleton::new(
                                    "profile-skeleton-avatar",
                                    SkeletonProps {
                                        variant: SkeletonVariant::Circular,
                                        width: Some(SkeletonLength::Pixels(SKELETON_AVATAR_SIZE)),
                                        height: Some(SKELETON_AVATAR_SIZE),
                                        ..SkeletonProps::default()
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .pb(theme_spacing(1.0))
                                .child(text("profile-skeleton-name", 0.4, 24.0))
                                .child(text("profile-skeleton-username", 0.22, 14.0)),
                        ),
                )
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap(px(SKELETON_GRID_GAP))
                        .mt(px(SKELETON_GRID_MARGIN))
                        .child(rounded("profile-skeleton-card-1", 160.0))
                        .child(rounded("profile-skeleton-card-2", 160.0))
                        .child(rounded("profile-skeleton-card-3", 110.0))
                        .child(rounded("profile-skeleton-card-4", 110.0)),
                ),
        )
        .into_any_element()
}

pub type ViewportMeasured = Rc<dyn Fn(Size<Pixels>, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasGeometry {
    pub scale: f32,
    pub canvas_rect: CanvasRect,
}

pub type BlockEditingBuilder =
    Rc<dyn Fn(&mutualzz_protocol::ProfileBlock, &mut Window, &mut App) -> BlockEditing>;
pub type EditorLayersBuilder =
    Rc<dyn Fn(CanvasGeometry, &mut Window, &mut App) -> (Vec<AnyElement>, Vec<AnyElement>)>;

pub struct EditorCanvas {
    pub block_editing: BlockEditingBuilder,
    pub layers: EditorLayersBuilder,
}

const PROFILE_EDITOR_EXTRA_ROOM: f64 = 16.0;

pub struct CanvasInput<'a> {
    pub editor: Option<EditorCanvas>,
    pub viewport: Option<Size<Pixels>>,
    pub opened_at: std::time::Instant,
    pub zoom: Option<f32>,
    pub on_viewport_measured: ViewportMeasured,
    pub client_state: &'a Entity<ClientState>,
    pub profile: &'a UserProfile,
    pub owner: &'a mutualzz_protocol::User,
    pub status: &'a str,
    pub rest: &'a RestClient,
    pub display_name_override: Option<&'a str>,
    pub avatar_hash_override: Option<&'a str>,
    pub pronouns_override: Option<Option<&'a str>>,
    pub profile_effect: Option<Option<EquippedCosmetics>>,
}

struct BackgroundLayerInput {
    url: String,
    layer: ProfileBackgroundImageLayer,
    width: f32,
    height: f32,
    zoom: f32,
    fill: Hsla,
}

const FIT_WIDTH_FADE_START: f32 = 0.8;

fn background_image_layer(
    input: BackgroundLayerInput,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let BackgroundLayerInput {
        url,
        layer,
        width,
        height,
        zoom,
        fill,
    } = input;
    let base = div().absolute().top_0().left_0();
    match layer {
        ProfileBackgroundImageLayer::CoverSquare => base
            .w(px(width))
            .h(px(width))
            .flex()
            .child(img(url).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        ProfileBackgroundImageLayer::FadedImage => base
            .w(px(width))
            .child(div().relative().w_full().child(img(url).w_full()).child(
                div().absolute().inset_0().bg(linear_gradient(
                    180.0,
                    linear_color_stop(Hsla { a: 0.0, ..fill }, FIT_WIDTH_FADE_START),
                    linear_color_stop(fill, 1.0),
                )),
            ))
            .into_any_element(),
        ProfileBackgroundImageLayer::RepeatDown => {
            let Some((image_width, image_height)) =
                crate::components::profile::blocks::image_pixel_size(&url, window, cx)
            else {
                return div().into_any_element();
            };
            let tile_height = width * image_height / image_width;
            let copies = (height / tile_height).ceil().max(1.0) as usize;
            base.w(px(width))
                .flex()
                .flex_col()
                .children((0..copies).map(|_| {
                    img(url.clone())
                        .flex_none()
                        .w(px(width))
                        .h(px(tile_height))
                        .object_fit(ObjectFit::Fill)
                }))
                .into_any_element()
        }
        ProfileBackgroundImageLayer::Tile => {
            let Some((image_width, image_height)) =
                crate::components::profile::blocks::image_pixel_size(&url, window, cx)
            else {
                return div().into_any_element();
            };
            let tile_width = image_width * zoom;
            let tile_height = image_height * zoom;
            let columns = (width / tile_width).ceil().max(1.0) as usize;
            let rows = (height / tile_height).ceil().max(1.0) as usize;
            base.flex()
                .flex_col()
                .children((0..rows).map(|_| {
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .children((0..columns).map(|_| {
                            img(url.clone())
                                .flex_none()
                                .w(px(tile_width))
                                .h(px(tile_height))
                                .object_fit(ObjectFit::Fill)
                        }))
                }))
                .into_any_element()
        }
    }
}

pub fn profile_canvas(input: CanvasInput, window: &mut Window, cx: &mut App) -> AnyElement {
    let CanvasInput {
        editor,
        viewport,
        opened_at,
        zoom: fixed_zoom,
        on_viewport_measured,
        client_state,
        profile,
        owner,
        status,
        rest,
        display_name_override,
        avatar_hash_override,
        pronouns_override,
        profile_effect,
    } = input;
    let user_id = owner.id.as_str();
    let block_rect = |block: &&mutualzz_protocol::ProfileBlock| BlockRect {
        x: block.x,
        y: block.y,
        width: block.width,
        height: block.height,
    };
    let page_visible: Vec<_> = profile
        .blocks
        .iter()
        .filter(|block| {
            !is_profile_block_not_shown_on_desktop(
                block.hidden,
                block.visibility.as_deref(),
                block.hidden_on_desktop,
            )
        })
        .collect();
    let page_height = profile_page_height(page_visible.iter().map(block_rect));
    let (visible, content_height) = match &editor {
        Some(_) => (
            profile.blocks.iter().collect::<Vec<_>>(),
            (page_height.max(profile_content_bottom(
                profile.blocks.iter().map(|block| block_rect(&block)),
            )) + PROFILE_EDITOR_EXTRA_ROOM)
                .min(PROFILE_CANVAS_MAX_UNITS),
        ),
        None => (page_visible, page_height),
    };
    let editing = editor.is_some();
    let scoped_theme = profile
        .theme
        .as_ref()
        .and_then(crate::contexts::profile_theme::build_profile_theme);
    let has_scoped_theme = scoped_theme.is_some();
    let ref_width = PROFILE_CANVAS_REF_WIDTH as f32;
    let canvas_layer = viewport.map(|viewport| {
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        let zoom = fixed_zoom.unwrap_or_else(|| (width / ref_width).min(1.0));
        let screen_height = (height / zoom).floor();
        let canvas_height = screen_height.max(content_height as f32 / 100.0 * ref_width);
        let scaled_width = ref_width * zoom;
        let left_offset = ((width - scaled_width) / 2.0).max(0.0);
        let scale = BlockScale(zoom);
        let canvas_rect = CanvasRect {
            width: PROFILE_CANVAS_REF_WIDTH,
            height: f64::from(screen_height),
        };
        let mut sorted = visible.clone();
        sorted.sort_by(|first, second| first.z_index.total_cmp(&second.z_index));
        let font = crate::stores::font_store::resolved_family(
            profile.page_font_family.as_deref(),
            Some(user_id),
            cx,
        );
        let background_image = profile
            .background_image
            .as_deref()
            .map(|hash| rest.profile_background_url(user_id, hash, !mutualzz_ui::reduced_motion()));
        let image_layer = profile_background_image_layer(profile.background_image_fit.as_deref());
        let content = mutualzz_ui::with_scoped_theme(scoped_theme, cx, |cx| {
            let fallback = if has_scoped_theme {
                cx.theme().colors.background.solid()
            } else {
                cx.theme().colors.surface.solid()
            };
            let fill = profile
                .background_color
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .and_then(parse_css_color)
                .unwrap_or(fallback);
            let text_color = cx.theme().typography.colors.primary;
            let geometry = CanvasGeometry {
                scale: zoom,
                canvas_rect,
            };
            let (behind_layers, above_layers) = match &editor {
                Some(editor) => (editor.layers)(geometry, window, cx),
                None => (Vec::new(), Vec::new()),
            };
            let blocks: Vec<AnyElement> = sorted
                .iter()
                .filter_map(|block| {
                    let key = format!("profile-block-{}", block.id);
                    let block_editing = editor
                        .as_ref()
                        .map(|editor| (editor.block_editing)(block, window, cx));
                    profile_block_renderer(
                        block,
                        canvas_rect,
                        scale,
                        &BlockContext {
                            key: &key,
                            rest,
                            owner_id: user_id,
                            owner,
                            profile,
                            status,
                            opened_at,
                            client_state,
                            editing,
                            display_name_override,
                            avatar_hash_override,
                            pronouns_override,
                        },
                        block_editing,
                        window,
                        cx,
                    )
                })
                .collect();
            let effect = profile_effect
                .clone()
                .map(|member_cosmetics| CosmeticProfileEffect {
                    user_cosmetics: owner.equipped_cosmetics.clone(),
                    member_cosmetics,
                    spec_override: None,
                    radius: f32::from(scale.px(CANVAS_RADIUS)),
                    on_profile_page: true,
                    rest: rest.clone(),
                });
            let canvas = div()
                .absolute()
                .top_0()
                .left(px(left_offset))
                .w(px(scaled_width))
                .h(px(canvas_height * zoom))
                .rounded(scale.px(CANVAS_RADIUS))
                .overflow_hidden()
                .bg(fill)
                .text_color(text_color)
                .when_some(font, |canvas, font| canvas.font_family(font))
                .children(background_image.map(|url| {
                    background_image_layer(
                        BackgroundLayerInput {
                            url,
                            layer: image_layer,
                            width: scaled_width,
                            height: canvas_height * zoom,
                            zoom,
                            fill,
                        },
                        window,
                        cx,
                    )
                }))
                .children(behind_layers)
                .children(blocks)
                .children(above_layers)
                .children(effect);
            if profile_effect.is_some() {
                cosmetic_hover_scope(
                    format!("cosmetic-profile-page-{user_id}"),
                    canvas,
                    window,
                    cx,
                )
                .into_any_element()
            } else {
                canvas.into_any_element()
            }
        });
        div()
            .relative()
            .w(px(left_offset + scaled_width))
            .h(px((canvas_height * zoom).floor()))
            .child(content)
            .into_any_element()
    });
    div()
        .relative()
        .flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .size_full()
        .on_children_prepainted(move |bounds, _window, cx| {
            if let Some(bounds) = bounds.first() {
                let size = bounds.size;
                on_viewport_measured(size, cx);
            }
        })
        .child(div().absolute().inset_0())
        .child(
            div()
                .id("profile-viewer-viewport")
                .absolute()
                .inset_0()
                .overflow_y_scroll()
                .map(|viewport| match canvas_layer {
                    Some(canvas_layer) => viewport.child(canvas_layer),
                    None if !editing => viewport.child(page_skeleton(cx)),
                    None => viewport,
                }),
        )
        .into_any_element()
}

fn preview_banner(cx: &App) -> AnyElement {
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .absolute()
    .top(px(PREVIEW_BANNER_INSET))
    .left(px(PREVIEW_BANNER_INSET))
    .right(px(PREVIEW_BANNER_INSET))
    .flex_row()
    .items_center()
    .justify_between()
    .rounded(px(PREVIEW_BANNER_RADIUS))
    .px(theme_spacing(1.5))
    .py(theme_spacing(1.0))
    .child(
        div()
            .typography(TypographyLevel::BodySm)
            .opacity(PREVIEW_TITLE_OPACITY)
            .child(t("settings:profile.viewer.previewingUnsaved")),
    )
    .child(
        div()
            .typography(TypographyLevel::BodyXs)
            .opacity(PREVIEW_HINT_OPACITY)
            .child(t("settings:profile.viewer.nothingPublishedUntilSave")),
    )
    .into_any_element()
}

fn preview_expired(on_back_to_editor: ViewerAction) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .size_full()
        .items_center()
        .justify_center()
        .p(theme_spacing(4.0))
        .child(
            div()
                .typography(TypographyLevel::TitleMd)
                .child(t("settings:profile.viewer.previewExpired")),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .opacity(DESCRIPTION_OPACITY)
                .child(t("settings:profile.viewer.previewExpiredHint")),
        )
        .child(
            Button::new(
                "profile-preview-back-to-editing",
                t("settings:profile.editor.backToEditing"),
                ButtonProps {
                    color: Color::Primary.into(),
                    ..button::default_props()
                },
            )
            .on_click(move |_event, window, cx| on_back_to_editor(window, cx)),
        )
        .into_any_element()
}

pub fn profile_viewer_page(
    props: ProfileViewerProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ProfileViewerProps {
        viewer,
        preview,
        on_back_to_editor,
        client_state,
        rest,
        on_back,
        on_customize,
    } = props;
    if !preview && viewer_is_self(viewer.read(cx), client_state.read(cx)) {
        clear_preview_draft(cx);
    }
    let preview_state = viewer_preview(viewer.read(cx), client_state.read(cx), preview, cx);
    let draft = match &preview_state {
        ViewerPreview::Active(draft) => Some(draft.as_ref()),
        ViewerPreview::Off | ViewerPreview::Expired => None,
    };
    if let ViewerUser::Found(user) = &viewer.read(cx).user
        && let Some(space_id) = viewer.read(cx).space_id.clone()
        && draft.is_none()
    {
        let user_id = user.id.clone();
        crate::stores::profile_store::resolve_space_view(
            &space_id,
            &user_id,
            &client_state,
            &rest,
            cx,
        );
    }
    let space_view = viewer_space_view(viewer.read(cx), client_state.read(cx), draft.is_some(), cx);
    let member_cosmetics = space_view
        .as_ref()
        .and_then(|space_view| space_view.member.as_ref())
        .and_then(|member| member.equipped_cosmetics.clone());
    let merged = space_view
        .as_ref()
        .and_then(|space_view| space_view.merged_profile.as_ref());
    let resolved = resolve_profile(viewer.read(cx), client_state.read(cx), draft, merged, cx);
    let display_name_override = match (draft, merged) {
        (Some(draft), _) => draft_display_name_override(draft),
        (None, Some(_)) => space_view
            .as_ref()
            .and_then(SpaceProfileView::nickname)
            .map(str::to_owned),
        (None, None) => None,
    };
    let avatar_hash_override = match (draft, &viewer.read(cx).user) {
        (Some(draft), ViewerUser::Found(_)) => draft_avatar_override(draft).flatten(),
        (Some(_), _) => None,
        (None, _) => space_view
            .as_ref()
            .filter(|space_view| space_view.merged_profile.is_some())
            .and_then(SpaceProfileView::avatar_hash)
            .map(str::to_owned),
    };
    let pronouns_override = merged.map(|merged| merged.pronouns.clone());
    let body = match resolved {
        _ if matches!(preview_state, ViewerPreview::Expired) => preview_expired(on_back_to_editor),
        ViewerProfile::Loading => page_skeleton(cx),
        ViewerProfile::Missing => {
            let back = on_back.clone();
            state_card(
                Some(
                    Icon::new(IconName::UserCircleDashed)
                        .weight(Weight::Duotone)
                        .size(px(STATE_ICON_SIZE)),
                ),
                &t("settings:profile.viewer.userNotFoundTitle"),
                &t("settings:profile.viewer.userNotFoundDescription"),
                Some(
                    Button::new(
                        "profile-not-found-back",
                        t("settings:profile.viewer.userNotFoundAction"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, window, cx| back(window, cx))
                    .into_any_element(),
                ),
                cx,
            )
        }
        ViewerProfile::Empty { is_self: true } => state_card(
            None,
            &t("settings:profile.viewer.emptySelfTitle"),
            &t("settings:profile.viewer.emptySelfDescription"),
            Some({
                let customize = on_customize.clone();
                customize_profile_button("profile-empty-customize", move |window, cx| {
                    customize(window, cx)
                })
                .into_any_element()
            }),
            cx,
        ),
        ViewerProfile::Empty { is_self: false } => state_card(
            None,
            &t("settings:profile.viewer.emptyOtherTitle"),
            &t("settings:profile.viewer.emptyOtherDescription"),
            None,
            cx,
        ),
        ViewerProfile::Loaded { profile, user } => {
            match draft {
                Some(draft) => {
                    use mutualzz_client::profile::music::{
                        DraftMusicFields, ProfileMusic, draft_profile_music,
                    };
                    let saved = crate::stores::profile_store::read(cx)
                        .own_profile()
                        .cloned()
                        .flatten()
                        .and_then(|saved| {
                            saved.profile_music.as_ref().and_then(ProfileMusic::parse)
                        });
                    let music = draft_profile_music(
                        DraftMusicFields {
                            url: draft.profile_music_url.as_deref(),
                            track_id: draft.profile_music_track_id.as_deref(),
                            track_selection: draft.profile_music_track_selection.as_ref(),
                        },
                        saved.as_ref(),
                    );
                    viewer.update(cx, |viewer, cx| {
                        viewer.sync_parsed_music(music, &user.id, false, cx)
                    });
                }
                None => viewer.update(cx, |viewer, cx| {
                    viewer.sync_music_player(profile.profile_music.as_ref(), &user.id, cx)
                }),
            }
            let status = client_state
                .read(cx)
                .presences
                .get(&user.id)
                .map(|presence| presence.status.clone())
                .unwrap_or_else(|| "offline".to_owned());
            let measure_viewer = viewer.clone();
            profile_canvas(
                CanvasInput {
                    editor: None,
                    viewport: viewer.read(cx).viewport,
                    opened_at: viewer.read(cx).opened_at,
                    zoom: None,
                    on_viewport_measured: Rc::new(move |size, cx| {
                        measure_viewer.update(cx, |viewer, cx| viewer.set_viewport(size, cx));
                    }),
                    client_state: &client_state,
                    profile: &profile,
                    owner: &user,
                    status: &status,
                    rest: &rest,
                    display_name_override: display_name_override.as_deref(),
                    avatar_hash_override: avatar_hash_override.as_deref(),
                    pronouns_override: pronouns_override.as_ref().map(Option::as_deref),
                    profile_effect: Some(member_cosmetics.clone()),
                },
                window,
                cx,
            )
        }
    };
    let body = if draft.is_some() {
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(body)
            .child(preview_banner(cx))
            .into_any_element()
    } else {
        body
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .min_w_0()
        .min_h_0()
        .child(body)
        .into_any_element()
}
