use gpui::{App, WeakEntity, Window};
use gpui_phosphor::{IconName, Weight};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui_core::Color;

use crate::components::context_item::ContextItem;
use crate::components::context_menu::{ContextMenuEntry, ContextSubmenu};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::utils::block_arrange::{BlockAlignment, BlockDistribution};

const MENU_ELEVATION: i8 = 1;
const MENU_ELEVATION_EMBOSSED: i8 = 5;
const MIN_DISTRIBUTE_COUNT: usize = 3;

pub const ALIGNMENT_OPTIONS: [(BlockAlignment, IconName, &str); 6] = [
    (
        BlockAlignment::Left,
        IconName::AlignLeft,
        "settings:profile.inspector.arrange.left",
    ),
    (
        BlockAlignment::Center,
        IconName::AlignCenterHorizontal,
        "settings:profile.inspector.arrange.center",
    ),
    (
        BlockAlignment::Right,
        IconName::AlignRight,
        "settings:profile.inspector.arrange.right",
    ),
    (
        BlockAlignment::Top,
        IconName::AlignTop,
        "settings:profile.inspector.arrange.top",
    ),
    (
        BlockAlignment::Middle,
        IconName::AlignCenterVertical,
        "settings:profile.inspector.arrange.middle",
    ),
    (
        BlockAlignment::Bottom,
        IconName::AlignBottom,
        "settings:profile.inspector.arrange.bottom",
    ),
];

pub const DISTRIBUTION_OPTIONS: [(BlockDistribution, IconName, &str); 2] = [
    (
        BlockDistribution::Horizontal,
        IconName::ArrowsHorizontal,
        "settings:profile.inspector.arrange.horizontal",
    ),
    (
        BlockDistribution::Vertical,
        IconName::ArrowsVertical,
        "settings:profile.inspector.arrange.vertical",
    ),
];

pub fn profile_block_menu_elevation() -> i8 {
    crate::components::paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION)
}

pub struct BlockMenuProps {
    pub selected_count: usize,
    pub can_group: bool,
    pub can_ungroup: bool,
}

fn state_item(
    label: impl Into<gpui::SharedString>,
    icon: IconName,
    state: &WeakEntity<ProfileEditorState>,
    action: impl Fn(&mut ProfileEditorState, &mut gpui::Context<ProfileEditorState>) + 'static,
) -> ContextItem {
    let state = state.clone();
    ContextItem::new(label, move |_window: &mut Window, cx: &mut App| {
        let _ = state.update(cx, |state, cx| action(state, cx));
    })
    .end_icon(icon, Weight::Bold)
}

pub fn profile_block_context_menu(
    props: BlockMenuProps,
    state: WeakEntity<ProfileEditorState>,
) -> Vec<ContextMenuEntry> {
    let BlockMenuProps {
        selected_count,
        can_group,
        can_ungroup,
    } = props;
    let is_group = selected_count > 1;
    let mut entries = Vec::new();

    if is_group {
        entries.push(ContextMenuEntry::Submenu(ContextSubmenu {
            label: t("settings:profile.blocks.align").into(),
            arrow: (IconName::ArrowRight, Weight::Fill),
            items: ALIGNMENT_OPTIONS
                .iter()
                .map(|(alignment, icon, label)| {
                    let alignment = *alignment;
                    state_item(t(label), *icon, &state, move |state, cx| {
                        state.align_selection(alignment, cx);
                    })
                })
                .collect(),
            elements: Vec::new(),
            disabled: false,
            max_height: None,
            empty_text: None,
            start_icon: None,
            on_click: None,
            divider_before: None,
            submenus: Vec::new(),
        }));
        entries.push(ContextMenuEntry::Submenu(ContextSubmenu {
            label: t("settings:profile.blocks.distribute").into(),
            arrow: (IconName::ArrowRight, Weight::Fill),
            items: DISTRIBUTION_OPTIONS
                .iter()
                .map(|(distribution, icon, label)| {
                    let distribution = *distribution;
                    state_item(t(label), *icon, &state, move |state, cx| {
                        state.distribute_selection(distribution, cx);
                    })
                    .disabled(selected_count < MIN_DISTRIBUTE_COUNT)
                })
                .collect(),
            elements: Vec::new(),
            disabled: false,
            max_height: None,
            empty_text: None,
            start_icon: None,
            on_click: None,
            divider_before: None,
            submenus: Vec::new(),
        }));
    } else {
        entries.push(ContextMenuEntry::Item(state_item(
            t("settings:profile.blocks.alignHorizontally"),
            IconName::AlignCenterHorizontal,
            &state,
            |state, cx| state.align_menu_block(true, cx),
        )));
        entries.push(ContextMenuEntry::Item(state_item(
            t("settings:profile.blocks.alignVertically"),
            IconName::AlignCenterVertical,
            &state,
            |state, cx| state.align_menu_block(false, cx),
        )));
        entries.push(ContextMenuEntry::Item(state_item(
            t("settings:profile.blocks.snapToGrid"),
            IconName::GridFour,
            &state,
            |state, cx| state.snap_menu_block(cx),
        )));
    }

    if can_group || can_ungroup {
        entries.push(ContextMenuEntry::MutedDivider);
    }
    if can_group {
        entries.push(ContextMenuEntry::Item(state_item(
            t("settings:profile.blocks.group"),
            IconName::BoundingBox,
            &state,
            |state, cx| state.group_selection(cx),
        )));
    }
    if can_ungroup {
        entries.push(ContextMenuEntry::Item(state_item(
            t("settings:profile.blocks.ungroup"),
            IconName::SelectionSlash,
            &state,
            |state, cx| state.ungroup_selection(cx),
        )));
    }

    entries.push(ContextMenuEntry::MutedDivider);
    entries.push(ContextMenuEntry::Item(state_item(
        if is_group {
            t_args(
                "settings:profile.blocks.duplicateBlocks",
                &[("count", &selected_count)],
            )
        } else {
            t("settings:profile.blocks.duplicate").to_owned()
        },
        IconName::Copy,
        &state,
        |state, cx| state.duplicate_menu_block(cx),
    )));
    entries.push(ContextMenuEntry::MutedDivider);
    entries.push(ContextMenuEntry::Item(
        state_item(
            if is_group {
                t_args(
                    "settings:profile.blocks.deleteBlocks",
                    &[("count", &selected_count)],
                )
            } else {
                t("settings:profile.blocks.deleteBlock").to_owned()
            },
            IconName::Trash,
            &state,
            |state, cx| state.delete_menu_block(cx),
        )
        .color(Color::Danger),
    ));
    entries
}
