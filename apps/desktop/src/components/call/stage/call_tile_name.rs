use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::voice::CallTileKind;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, Tooltip, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::CallTileData;
use crate::components::paper::{self, embossed, paper};
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::voice::headphones_off_icon;
use crate::components::voice::member_row::{live_badge, voice_minecraft_badge};
use crate::utils::interpolate_nodes::{TemplatePart, interpolate_nodes, name_token};

pub const OVERLAY_INSET: f32 = 8.0;
pub const OVERLAY_RADIUS: f32 = 8.0;
const STATUS_ICON_SIZE: f32 = 14.0;

fn status_icon(id: String, label: String, icon: AnyElement) -> AnyElement {
    Tooltip::new(
        SharedString::from(id),
        crate::components::tooltip::props(label),
    )
    .child(icon)
    .into_any_element()
}

pub fn call_tile_name(tile: &CallTileData, window: &mut Window, cx: &mut App) -> AnyElement {
    let key = tile.tile.key();
    let theme = cx.theme().clone();
    let primary = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let status_color = |by_space: bool| if by_space { danger } else { primary };
    let mut children: Vec<AnyElement> = Vec::new();

    if tile.muted {
        children.push(status_icon(
            format!("call-muted-{key}"),
            t(if tile.space_muted {
                "chat:voice.controls.spaceMuted"
            } else {
                "chat:voice.controls.muted"
            }),
            icon_slot(
                STATUS_ICON_SIZE,
                Icon::new(IconName::MicrophoneSlash)
                    .weight(Weight::Fill)
                    .color(status_color(tile.space_muted)),
            )
            .into_any_element(),
        ));
    }
    if tile.deafened {
        children.push(status_icon(
            format!("call-deafened-{key}"),
            t(if tile.space_deafened {
                "chat:voice.controls.spaceDeafened"
            } else {
                "chat:voice.controls.deafened"
            }),
            headphones_off_icon(STATUS_ICON_SIZE, status_color(tile.space_deafened)),
        ));
    }
    if tile.minecraft {
        children.push(voice_minecraft_badge(format!("call-minecraft-{key}")));
    }

    let styled_name = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!("call-name-{key}")),
            text: &tile.display_name,
            user_id: Some(&tile.tile.user_id),
            style: tile.name_style.as_ref(),
            fallback_color: None,
        },
        div,
        window,
        cx,
    );
    let name = div()
        .typography(TypographyLevel::LabelSm)
        .name_clip_room(TypographyLevel::LabelSm)
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap();
    children.push(
        if tile.tile.kind == CallTileKind::Screen {
            let template = t_args("chat:voice.screenLabel", &[("name", &name_token(0))]);
            let mut nodes = [Some(styled_name)];
            name.flex()
                .flex_row()
                .children(
                    interpolate_nodes(&template)
                        .into_iter()
                        .filter_map(|part| match part {
                            TemplatePart::Text(text) => Some(text.to_owned().into_any_element()),
                            TemplatePart::Node(index) => {
                                nodes.get_mut(index).and_then(Option::take)
                            }
                        }),
                )
        } else {
            name.child(styled_name)
        }
        .into_any_element(),
    );
    if tile.live {
        children.push(live_badge(cx));
    }
    let ringing_label = match tile.tile.kind {
        CallTileKind::Ringing => Some(t("chat:call.calling")),
        CallTileKind::Caller => Some(t("chat:call.incoming")),
        CallTileKind::Participant | CallTileKind::Screen => None,
    };
    children.extend(ringing_label.map(|label| {
        div()
            .typography(TypographyLevel::LabelSm)
            .text_color(theme.typography.colors.muted)
            .whitespace_nowrap()
            .child(label)
            .into_any_element()
    }));

    div()
        .absolute()
        .top(px(OVERLAY_INSET))
        .left(px(OVERLAY_INSET))
        .right(px(OVERLAY_INSET))
        .flex()
        .flex_row()
        .child(
            paper(
                PaperProps {
                    variant: PaperVariant::Elevation,
                    elevation: embossed(5, 1),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_row()
            .items_center()
            .max_w_full()
            .min_w_0()
            .gap(theme_spacing(1.0))
            .px(theme_spacing(1.5))
            .py(theme_spacing(0.75))
            .rounded(px(OVERLAY_RADIUS))
            .children(children),
        )
        .into_any_element()
}
