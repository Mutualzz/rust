use gpui::{AnyElement, App, FontWeight, SharedString, div, hsla, prelude::*};
use gpui_phosphor::IconName;
use mutualzz_i18n::t;
use mutualzz_ui_core::parse_css_color;

use super::{BlockContext, BlockFrame, block_surface, block_title, element_key, muted_note};

const PAPER_ELEVATION: u8 = 1;
const DEFAULT_MAX_ROLES: u32 = 6;
const NOTE_OPACITY: f32 = 0.6;
const CHIP_BACKGROUND_ALPHA: f32 = 0.08;
const CHIP_BORDER_ALPHA: f32 = 0.14;

struct RoleChip {
    name: String,
    color: Option<gpui::Hsla>,
}

pub fn roles_block(
    max_roles: Option<u32>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    cx: &mut App,
) -> AnyElement {
    let scale = frame.scale;
    let client = context.client_state.read(cx);
    let member = client.known_member_role_ids(context.owner_id);
    let has_member = member.is_some();
    let mut roles: Vec<(i64, RoleChip)> = member
        .map(|(space, role_ids)| {
            space
                .roles
                .iter()
                .flatten()
                .filter(|role| role.id != space.id && role_ids.contains(&role.id))
                .map(|role| {
                    (
                        role.position,
                        RoleChip {
                            name: role.name.clone(),
                            color: role.color.as_deref().and_then(parse_css_color),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    roles.sort_by_key(|role| std::cmp::Reverse(role.0));
    roles.truncate(max_roles.unwrap_or(DEFAULT_MAX_ROLES) as usize);
    let white = hsla(0.0, 0.0, 1.0, 1.0);
    let content = if roles.is_empty() {
        muted_note(
            if has_member {
                t("settings:profile.blocks.noRolesToShow")
            } else {
                t("settings:profile.blocks.rolesNeedSharedSpace")
            },
            NOTE_OPACITY,
            scale,
        )
        .into_any_element()
    } else {
        div()
            .relative()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(scale.spacing(0.75))
            .children(roles.into_iter().map(|(_position, role)| {
                div()
                    .px(scale.spacing(1.0))
                    .py(scale.spacing(0.5))
                    .rounded_full()
                    .bg(gpui::Hsla {
                        a: CHIP_BACKGROUND_ALPHA,
                        ..white
                    })
                    .border_1()
                    .border_color(role.color.unwrap_or(gpui::Hsla {
                        a: CHIP_BORDER_ALPHA,
                        ..white
                    }))
                    .when_some(role.color, |chip, color| chip.text_color(color))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(scale.font_xs())
                    .child(SharedString::from(role.name))
            }))
            .into_any_element()
    };
    block_surface(frame, background_color, PAPER_ELEVATION, cx)
        .child(
            div()
                .id(element_key(context, "roles-scroll"))
                .relative()
                .flex()
                .flex_col()
                .size_full()
                .gap(scale.spacing(1.25))
                .p(frame.padding_or(1.75))
                .overflow_y_scroll()
                .child(block_title(
                    IconName::ShieldCheck,
                    &t("settings:profile.blocks.roles"),
                    scale,
                ))
                .child(content),
        )
        .into_any_element()
}
