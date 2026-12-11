use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_protocol::{
    COSMETIC_FRAME_DEFAULT_CARD_RADIUS, COSMETIC_FRAME_UNIT, CosmeticKind, CosmeticSpec, User,
};
use mutualzz_ui::{ActiveTheme, ButtonColor, IconButton, IconButtonProps, icon_slot};
use mutualzz_ui_core::{Color, Size, SizeValue, theme_spacing};

use crate::components::cosmetics::cosmetic_decoration::AvatarCosmeticOverrides;
use crate::components::cosmetics::cosmetic_frame::{CosmeticProfileFrame, frame_card_radius};
use crate::components::cosmetics::cosmetic_motion::cosmetic_hover_scope;
use crate::components::cosmetics::cosmetic_nameplate::CosmeticNameplate;
use crate::components::cosmetics::cosmetic_profile_effect::CosmeticProfileEffect;
use crate::components::font_picker::custom_font_row::{CustomFontRowAction, FontRowHandler};
use crate::components::user::user_avatar::{
    AvatarCosmetics, user_avatar_with_cosmetics_without_menu,
};
use crate::components::{icon_button, tooltip};

const ROW_MIN_HEIGHT: f32 = 56.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_FONT_SIZE: f32 = 14.0;
const DETAIL_FONT_SIZE: f32 = 12.0;
const DETAIL_OPACITY: f32 = 0.7;
const DISABLED_OPACITY: f32 = 0.6;
const BORDER_ALPHA: f32 = 0.16;
const OUTLINE_WIDTH: f32 = 2.0;
const OUTLINE_OFFSET: f32 = 1.0;
const CHECK_SIZE: f32 = 14.0;
const AVATAR_SIZE: f32 = 32.0;
const THUMBNAIL_WIDTH: f32 = 48.0;
const THUMBNAIL_HEIGHT: f32 = 40.0;
const THUMBNAIL_RADIUS: f32 = 6.0;
const THUMBNAIL_BACKGROUND_ALPHA: f32 = 0.06;
const FRAME_THUMBNAIL_UNIT: f32 = 14.0;
const MINI_CARD_WIDTH: f32 = 22.0;
const MINI_CARD_HEIGHT: f32 = 28.0;
const MINI_CARD_ALPHA: f32 = 0.14;

pub struct CosmeticRow {
    pub id: SharedString,
    pub kind: CosmeticKind,
    pub name: SharedString,
    pub detail: Option<SharedString>,
    pub spec: CosmeticSpec,
    pub selected: bool,
    pub disabled: bool,
    pub actions: Vec<CustomFontRowAction>,
    pub on_select: Option<FontRowHandler>,
}

fn thumbnail_box(cx: &App) -> gpui::Div {
    let primary = cx.theme().typography.colors.primary;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(THUMBNAIL_WIDTH))
        .h(px(THUMBNAIL_HEIGHT))
        .rounded(px(THUMBNAIL_RADIUS))
        .overflow_hidden()
        .border_1()
        .border_color(primary.opacity(BORDER_ALPHA))
        .bg(primary.opacity(THUMBNAIL_BACKGROUND_ALPHA))
}

pub fn profile_effect_thumbnail(spec: CosmeticSpec, rest: &RestClient, cx: &App) -> AnyElement {
    thumbnail_box(cx)
        .child(CosmeticProfileEffect {
            user_cosmetics: None,
            member_cosmetics: None,
            spec_override: Some(Some(spec)),
            radius: THUMBNAIL_RADIUS,
            on_profile_page: false,
            rest: rest.clone(),
        })
        .into_any_element()
}

pub fn profile_frame_thumbnail(spec: CosmeticSpec, rest: &RestClient, cx: &App) -> AnyElement {
    let primary = cx.theme().typography.colors.primary;
    let scale = FRAME_THUMBNAIL_UNIT / COSMETIC_FRAME_UNIT;
    let radius = frame_card_radius(
        Some(&spec),
        FRAME_THUMBNAIL_UNIT,
        COSMETIC_FRAME_DEFAULT_CARD_RADIUS * scale,
    );
    thumbnail_box(cx)
        .child(CosmeticProfileFrame {
            spec: Some(spec),
            unit: FRAME_THUMBNAIL_UNIT,
            rest: rest.clone(),
            child: div()
                .relative()
                .w(px(MINI_CARD_WIDTH))
                .h(px(MINI_CARD_HEIGHT))
                .rounded(px(radius))
                .bg(primary.opacity(MINI_CARD_ALPHA))
                .into_any_element(),
        })
        .into_any_element()
}

fn row_action(
    row_id: &SharedString,
    group: &SharedString,
    revealed: bool,
    action: CustomFontRowAction,
    cx: &App,
) -> AnyElement {
    let color = if action.danger {
        ButtonColor::from(Color::Danger)
    } else {
        icon_button::default_props(cx).color
    };
    let on_click = action.on_click.clone();
    let hidden = !action.always_visible && !revealed;
    div()
        .when(hidden, |wrapper| {
            wrapper
                .opacity(0.0)
                .group_hover(group.clone(), |style| style.opacity(1.0))
        })
        .child(
            mutualzz_ui::Tooltip::new(
                SharedString::from(format!("{row_id}-{}-tooltip", action.key)),
                mutualzz_ui::TooltipProps {
                    placement: mutualzz_ui::TooltipPlacement::Top,
                    ..tooltip::props(action.label.clone())
                },
            )
            .child(
                IconButton::new(
                    SharedString::from(format!("{row_id}-{}", action.key)),
                    Icon::new(action.icon).weight(action.icon_weight),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        color,
                        disabled: action.disabled,
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(action.label)
                .on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_click(window, cx);
                }),
            ),
        )
        .into_any_element()
}

pub fn cosmetic_row(
    row: CosmeticRow,
    account_user: Option<&User>,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let CosmeticRow {
        id,
        kind,
        name,
        detail,
        spec,
        selected,
        disabled,
        actions,
        on_select,
    } = row;
    let hover_key = SharedString::from(format!("{id}-hover"));
    let hovered = *window
        .use_keyed_state(hover_key.clone(), cx, |_window, _cx| false)
        .read(cx);
    let focus_handle = window
        .use_keyed_state(
            SharedString::from(format!("{id}-focus")),
            cx,
            |_window, cx| cx.focus_handle(),
        )
        .read(cx)
        .clone();
    let focus_inside = focus_handle.contains_focused(window, cx);
    let revealed = selected || focus_inside;
    let primary_text = cx.theme().typography.colors.primary;
    let primary = cx.theme().colors.primary;
    let group = SharedString::from(format!("cosmetic-row-{id}"));
    let selectable = on_select.is_some() && !disabled;
    let is_nameplate = kind == CosmeticKind::Nameplate;
    let thumbnail = match kind {
        CosmeticKind::ProfileEffect => profile_effect_thumbnail(spec.clone(), rest, cx),
        CosmeticKind::ProfileFrame => profile_frame_thumbnail(spec.clone(), rest, cx),
        _ => user_avatar_with_cosmetics_without_menu(
            account_user,
            rest,
            AVATAR_SIZE,
            false,
            AvatarCosmetics {
                member: None,
                member_avatar: None,
                overrides: AvatarCosmeticOverrides {
                    decoration: (!is_nameplate).then(|| Some(spec.clone())),
                },
            },
            cx,
        )
        .into_any_element(),
    };
    let has_actions = !actions.is_empty();
    let action_elements: Vec<AnyElement> = actions
        .into_iter()
        .map(|action| row_action(&id, &group, revealed, action, cx))
        .collect();
    let nameplate = is_nameplate.then(|| CosmeticNameplate {
        user_cosmetics: None,
        member_cosmetics: None,
        spec_override: Some(Some(spec.clone())),
        hovered,
        active: false,
        radius: ROW_RADIUS,
        rest: rest.clone(),
    });
    let content = div()
        .id(SharedString::from(format!("{id}-select")))
        .relative()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .self_stretch()
        .items_center()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(1.5))
        .rounded(px(ROW_RADIUS))
        .text_size(px(ROW_FONT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(primary_text)
        .when(selectable, |content| content.cursor_pointer())
        .when_some(on_select.filter(|_| selectable), |content, on_select| {
            content.on_click(move |_event, window, cx| on_select(window, cx))
        })
        .child(thumbnail)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.25))
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(name),
                )
                .children(detail.map(|detail| {
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(DETAIL_FONT_SIZE))
                        .font_weight(FontWeight::NORMAL)
                        .opacity(DETAIL_OPACITY)
                        .child(detail)
                })),
        )
        .when(selected && !has_actions, |content| {
            content.child(icon_slot(
                CHECK_SIZE,
                Icon::new(IconName::Check).weight(Weight::Bold),
            ))
        });
    let outline = selected.then(|| {
        let reach = OUTLINE_WIDTH + OUTLINE_OFFSET;
        div()
            .absolute()
            .top(px(-reach))
            .left(px(-reach))
            .right(px(-reach))
            .bottom(px(-reach))
            .rounded(px(ROW_RADIUS + reach))
            .border(px(OUTLINE_WIDTH))
            .border_color(primary)
    });
    let row = div()
        .id(id.clone())
        .track_focus(&focus_handle)
        .group(group)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_h(px(ROW_MIN_HEIGHT))
        .border_1()
        .border_color(primary_text.opacity(BORDER_ALPHA))
        .rounded(px(ROW_RADIUS))
        .when(disabled, |row| row.opacity(DISABLED_OPACITY))
        .when(selectable, |row| {
            row.hover(move |style| style.border_color(primary))
        })
        .children(nameplate)
        .child(content)
        .when(has_actions, |row| {
            row.child(
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_none()
                    .pr(theme_spacing(0.75))
                    .children(action_elements),
            )
        })
        .children(outline);
    cosmetic_hover_scope(hover_key, row, window, cx).into_any_element()
}
