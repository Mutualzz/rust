pub mod item_icons;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, Context, CursorStyle, FontWeight, Global,
    Hsla, SharedString, WeakEntity, Window, div, percentage, point, prelude::*, px, svg,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::bridges::{
    ARMOR_SLOTS, BridgeInventory, InventorySlot, SlotContainer, SlotRef, item_name, local_time,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, PaperProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::paper::{self, paper};
use item_icons::slot_icon;

pub const SLOT_SIZE: f32 = 52.0;
const SLOT_GAP: f32 = 4.0;
const SLOT_RADIUS: f32 = 6.0;
const SLOT_OUTLINE: f32 = 2.0;
const SLOT_ELEVATION: i8 = 1;
const SLOT_ELEVATION_EMBOSSED: i8 = 3;
const AMOUNT_RIGHT: f32 = 4.0;
const AMOUNT_BOTTOM: f32 = 2.0;
const MAIN_COLUMNS: usize = 9;
const ARMOR_COLUMNS: usize = 5;
const LAST_SEEN_FORMAT: &str = "M/D/YYYY, h:mm:ss A";
const PENDING_OPACITY: f32 = 0.6;
const DRAGGING_OPACITY: f32 = 0.3;
const AMOUNT_SHADOW_OFFSET: f32 = 1.0;
const PENDING_ICON_SIZE: f32 = 12.0;
const PENDING_ICON_INSET: f32 = 3.0;
const SPIN_DURATION: Duration = Duration::from_millis(900);
const FLASH_DURATION: Duration = Duration::from_millis(1200);
const SHAKE_PORTION: f32 = 0.4 / 1.2;
const SHAKE_DISTANCE: f32 = 3.0;
const GLOW_SPREAD: f32 = 3.0;

pub type SlotSelectHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type SlotMoveHandler = Rc<dyn Fn(String, String, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct SlotFlash {
    pub results: HashMap<String, bool>,
    pub generation: u64,
}

pub struct SlotEditing {
    pub server_id: String,
    pub pending: HashSet<String>,
    pub selected: Option<String>,
    pub live: bool,
    pub flash: Option<SlotFlash>,
    pub on_select: SlotSelectHandler,
    pub on_move: SlotMoveHandler,
}

pub struct ServerInventoryEditing {
    pub slots: SlotEditing,
    pub pending_bar: Option<AnyElement>,
    pub slot_panel: Option<AnyElement>,
}

#[derive(Clone)]
struct SlotDrag {
    server_id: String,
    key: String,
    item_type: String,
}

struct SlotDragPreview {
    item_type: String,
}

struct ActiveSlotDrag {
    preview: WeakEntity<SlotDragPreview>,
    server_id: String,
    key: String,
}

impl Global for ActiveSlotDrag {}

fn is_dragging_slot(server_id: &str, key: &str, cx: &App) -> bool {
    cx.try_global::<ActiveSlotDrag>().is_some_and(|drag| {
        drag.server_id == server_id && drag.key == key && drag.preview.upgrade().is_some()
    })
}

impl Render for SlotDragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(SLOT_SIZE))
            .cursor(CursorStyle::ClosedHand)
            .child(slot_icon(&self.item_type, cx))
    }
}

fn shake_offset(progress: f32) -> f32 {
    if progress >= SHAKE_PORTION {
        return 0.0;
    }
    let phase = progress / SHAKE_PORTION;
    let keyframes = [
        0.0,
        -SHAKE_DISTANCE,
        SHAKE_DISTANCE,
        -SHAKE_DISTANCE,
        SHAKE_DISTANCE,
        0.0,
    ];
    let position = phase * (keyframes.len() - 1) as f32;
    let index = (position.floor() as usize).min(keyframes.len() - 2);
    let fraction = position - index as f32;
    keyframes[index] + (keyframes[index + 1] - keyframes[index]) * fraction
}

fn pending_marker(live: bool, key: &str, color: Hsla) -> AnyElement {
    let marker = div()
        .absolute()
        .top(px(PENDING_ICON_INSET))
        .left(px(PENDING_ICON_INSET))
        .flex()
        .text_color(color);
    if !live {
        return marker
            .child(Icon::new(IconName::Clock).size(px(PENDING_ICON_SIZE)))
            .into_any_element();
    }
    let path = Icon::new(IconName::CircleNotch).path().ok();
    marker
        .children(path.map(|path| {
            svg()
                .path(path)
                .size(px(PENDING_ICON_SIZE))
                .text_color(color)
                .with_animation(
                    SharedString::from(format!("slot-spin-{key}")),
                    Animation::new(SPIN_DURATION).repeat(),
                    |icon, delta| {
                        icon.with_transformation(gpui::Transformation::rotate(percentage(delta)))
                    },
                )
        }))
        .into_any_element()
}

fn inventory_slot(
    id: String,
    key: String,
    item: Option<&InventorySlot>,
    editing: Option<&SlotEditing>,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().colors;
    let text_color = cx.theme().typography.colors.primary;
    let cell = paper(
        PaperProps {
            elevation: paper::embossed(SLOT_ELEVATION_EMBOSSED, SLOT_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .relative()
    .flex_col()
    .items_center()
    .justify_center()
    .size_full()
    .p(theme_spacing(0.5))
    .rounded(px(SLOT_RADIUS))
    .when_some(item, |cell, item| {
        let icon = slot_icon(&item.item_type, cx);
        cell.child(icon).when(item.amount > 1, |cell| {
            let amount = item.amount.to_string();
            cell.child(
                div()
                    .absolute()
                    .right(px(AMOUNT_RIGHT - AMOUNT_SHADOW_OFFSET))
                    .bottom(px(AMOUNT_BOTTOM - AMOUNT_SHADOW_OFFSET))
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui::black())
                    .child(amount.clone()),
            )
            .child(
                div()
                    .absolute()
                    .right(px(AMOUNT_RIGHT))
                    .bottom(px(AMOUNT_BOTTOM))
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .child(amount),
            )
        })
    });
    let cell: AnyElement = match item {
        Some(item) => Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..crate::components::tooltip::props(format!(
                    "{} ×{}",
                    item_name(&item.item_type),
                    item.amount
                ))
            },
        )
        .child(cell)
        .into_any_element(),
        None => cell.into_any_element(),
    };

    let Some(editing) = editing else {
        return div()
            .size(px(SLOT_SIZE))
            .flex()
            .rounded(px(SLOT_RADIUS))
            .child(cell)
            .into_any_element();
    };

    let pending = editing.pending.contains(&key);
    let dragging = is_dragging_slot(&editing.server_id, &key, cx);
    let selected = editing.selected.as_deref() == Some(key.as_str());
    let flash = editing
        .flash
        .as_ref()
        .and_then(|flash| flash.results.get(&key).map(|ok| (*ok, flash.generation)));
    let primary = colors.primary;
    let select = editing.on_select.clone();
    let on_move = editing.on_move.clone();
    let select_key = key.clone();
    let drop_key = key.clone();
    let server_id = editing.server_id.clone();
    let drop_server = editing.server_id.clone();
    let slot = div()
        .id(SharedString::from(id.clone()))
        .relative()
        .flex()
        .size(px(SLOT_SIZE + SLOT_OUTLINE * 2.0))
        .m(px(-SLOT_OUTLINE))
        .p(px(0.0))
        .border(px(SLOT_OUTLINE))
        .border_color(if selected {
            primary
        } else {
            gpui::transparent_black()
        })
        .rounded(px(SLOT_RADIUS + SLOT_OUTLINE))
        .when(dragging, |slot| slot.opacity(DRAGGING_OPACITY))
        .when(pending && !dragging, |slot| slot.opacity(PENDING_OPACITY))
        .cursor(if item.is_some() {
            CursorStyle::OpenHand
        } else {
            CursorStyle::PointingHand
        })
        .on_click(move |_event, window, cx| select(select_key.clone(), window, cx))
        .when(!selected, |slot| {
            slot.drag_over::<SlotDrag>(move |style, _drag, _window, _cx| {
                style.border_color(primary).border_dashed()
            })
        })
        .on_drop(move |drag: &SlotDrag, window, cx| {
            if drag.server_id == drop_server && drag.key != drop_key {
                on_move(drag.key.clone(), drop_key.clone(), window, cx);
            }
        })
        .when_some(item, |slot, item| {
            let drag = SlotDrag {
                server_id: server_id.clone(),
                key: key.clone(),
                item_type: item.item_type.clone(),
            };
            slot.on_drag(drag, |drag, _offset, _window, cx| {
                let preview = cx.new(|_cx| SlotDragPreview {
                    item_type: drag.item_type.clone(),
                });
                cx.set_global(ActiveSlotDrag {
                    preview: preview.downgrade(),
                    server_id: drag.server_id.clone(),
                    key: drag.key.clone(),
                });
                preview
            })
        })
        .child(cell)
        .when(pending, |slot| {
            slot.child(pending_marker(editing.live, &key, text_color))
        });

    match flash {
        Some((ok, generation)) => {
            let glow = if ok { colors.success } else { colors.danger };
            slot.with_animation(
                SharedString::from(format!("{id}-flash-{generation}")),
                Animation::new(FLASH_DURATION),
                move |slot, delta| {
                    slot.shadow(vec![BoxShadow {
                        color: with_alpha(glow, ((1.0 - delta) * 100.0) as u8),
                        offset: point(px(0.0), px(0.0)),
                        blur_radius: px(0.0),
                        spread_radius: px(GLOW_SPREAD),
                        inset: false,
                    }])
                    .when(!ok, |slot| slot.translate(px(shake_offset(delta)), px(0.0)))
                },
            )
            .into_any_element()
        }
        None => slot.into_any_element(),
    }
}

pub fn slot_grid(
    id_prefix: &str,
    container: SlotContainer,
    slots: &[InventorySlot],
    indexes: impl IntoIterator<Item = u32>,
    columns: usize,
    editing: Option<&SlotEditing>,
    cx: &mut App,
) -> AnyElement {
    let cells: Vec<AnyElement> = indexes
        .into_iter()
        .map(|index| {
            let item = slots.iter().find(|item| item.slot == index);
            let key = SlotRef {
                container,
                slot: index,
            }
            .key();
            inventory_slot(format!("{id_prefix}:{index}"), key, item, editing, cx)
        })
        .collect();
    let width = columns as f32 * SLOT_SIZE + (columns.saturating_sub(1)) as f32 * SLOT_GAP;
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(SLOT_GAP))
        .w(px(width))
        .children(cells)
        .into_any_element()
}

pub struct ServerInventoryProps<'a> {
    pub snapshot: &'a BridgeInventory,
    pub inventory: &'a [InventorySlot],
    pub ender_chest: &'a [InventorySlot],
    pub live: bool,
    pub server_label: &'a str,
    pub editing: Option<ServerInventoryEditing>,
}

pub fn server_inventory(props: ServerInventoryProps, cx: &mut App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let warning = cx.theme().colors.warning;
    let snapshot = props.snapshot;
    let status = if props.live {
        t("settings:minecraftBridge.inventoryLive")
    } else {
        let time = local_time(&snapshot.captured_at)
            .map(|time| mutualzz_client::date_format::format_date(LAST_SEEN_FORMAT, &time))
            .unwrap_or_default();
        t_args(
            "settings:minecraftBridge.inventoryLastSeen",
            &[("time", &time)],
        )
    };
    let prefix = format!("inventory-{}", snapshot.server_id);
    let heading = |key: &str| {
        div()
            .typography(TypographyLevel::LabelSm)
            .child(t(key))
            .into_any_element()
    };
    let (slot_editing, pending_bar, slot_panel) = match props.editing {
        Some(editing) => (Some(editing.slots), editing.pending_bar, editing.slot_panel),
        None => (None, None, None),
    };
    let is_editing = slot_editing.is_some();
    let armor = slot_grid(
        &format!("{prefix}-armor"),
        SlotContainer::Inventory,
        props.inventory,
        ARMOR_SLOTS,
        ARMOR_COLUMNS,
        slot_editing.as_ref(),
        cx,
    );
    let main = slot_grid(
        &format!("{prefix}-main"),
        SlotContainer::Inventory,
        props.inventory,
        9..=35,
        MAIN_COLUMNS,
        slot_editing.as_ref(),
        cx,
    );
    let hotbar = slot_grid(
        &format!("{prefix}-hotbar"),
        SlotContainer::Inventory,
        props.inventory,
        0..=8,
        MAIN_COLUMNS,
        slot_editing.as_ref(),
        cx,
    );
    let ender = slot_grid(
        &format!("{prefix}-ender"),
        SlotContainer::EnderChest,
        props.ender_chest,
        0..=26,
        MAIN_COLUMNS,
        slot_editing.as_ref(),
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(3.0))
        .child(
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(format!("{} · {status}", props.server_label)),
        )
        .when(is_editing && !props.live, |column| {
            column.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(warning)
                    .child(t("settings:minecraftBridge.inventoryEditOffline")),
            )
        })
        .children(pending_bar)
        .child(heading("settings:minecraftBridge.inventoryArmor"))
        .child(armor)
        .child(heading("settings:minecraftBridge.inventoryMain"))
        .child(main)
        .child(hotbar)
        .child(heading("settings:minecraftBridge.inventoryEnderChest"))
        .child(ender)
        .children(slot_panel)
        .into_any_element()
}
