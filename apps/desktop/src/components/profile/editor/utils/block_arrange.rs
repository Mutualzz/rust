use std::collections::HashMap;

use mutualzz_protocol::ProfileBlock;
use mutualzz_ui_core::profile_canvas::{
    BlockRect, CanvasRect, PixelRect, ProfileBlockKind, next_z_index, percent_to_pixels,
    pixels_to_percent, round_percent,
};

use super::block_groups::remap_group_ids;
use super::snap_guides::bounding_rect;

pub const MAX_PROFILE_BLOCKS: usize = 100;
const COPY_OFFSET_PERCENT: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAlignment {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockDistribution {
    Horizontal,
    Vertical,
}

fn block_rect(block: &ProfileBlock) -> BlockRect {
    BlockRect {
        x: block.x,
        y: block.y,
        width: block.width,
        height: block.height,
    }
}

fn aligned_rect(rect: PixelRect, bounds: PixelRect, alignment: BlockAlignment) -> PixelRect {
    match alignment {
        BlockAlignment::Left => PixelRect {
            left: bounds.left,
            ..rect
        },
        BlockAlignment::Center => PixelRect {
            left: bounds.left + (bounds.width - rect.width) / 2.0,
            ..rect
        },
        BlockAlignment::Right => PixelRect {
            left: bounds.left + bounds.width - rect.width,
            ..rect
        },
        BlockAlignment::Top => PixelRect {
            top: bounds.top,
            ..rect
        },
        BlockAlignment::Middle => PixelRect {
            top: bounds.top + (bounds.height - rect.height) / 2.0,
            ..rect
        },
        BlockAlignment::Bottom => PixelRect {
            top: bounds.top + bounds.height - rect.height,
            ..rect
        },
    }
}

fn apply_rects(
    blocks: &[ProfileBlock],
    rects_by_id: &HashMap<String, PixelRect>,
    canvas: CanvasRect,
) -> Vec<ProfileBlock> {
    blocks
        .iter()
        .cloned()
        .map(|mut block| {
            let Some(rect) = rects_by_id.get(&block.id) else {
                return block;
            };
            if block.locked == Some(true) {
                return block;
            }
            let kind = ProfileBlockKind::from_type_name(block.content.type_name());
            let percent = pixels_to_percent(*rect, canvas, kind);
            block.x = percent.x;
            block.y = percent.y;
            block.width = percent.width;
            block.height = percent.height;
            block
        })
        .collect()
}

struct ArrangeUnit {
    members: Vec<ProfileBlock>,
    rect: PixelRect,
}

fn arrange_units(
    blocks: &[ProfileBlock],
    selected_block_ids: &[String],
    canvas: CanvasRect,
) -> Vec<ArrangeUnit> {
    let selected: Vec<&ProfileBlock> = blocks
        .iter()
        .filter(|block| selected_block_ids.contains(&block.id))
        .collect();
    let mut keys: Vec<String> = Vec::new();
    let mut members_by_key: HashMap<String, Vec<ProfileBlock>> = HashMap::new();
    for block in &selected {
        let key = block.group_id.clone().unwrap_or_else(|| block.id.clone());
        if !members_by_key.contains_key(&key) {
            keys.push(key.clone());
        }
        members_by_key
            .entry(key)
            .or_default()
            .push((*block).clone());
    }
    let units: Vec<Vec<ProfileBlock>> = if keys.len() < 2 {
        selected
            .iter()
            .map(|block| vec![(*block).clone()])
            .collect()
    } else {
        keys.iter()
            .filter_map(|key| members_by_key.remove(key))
            .collect()
    };
    units
        .into_iter()
        .map(|members| {
            let rect = bounding_rect(
                &members
                    .iter()
                    .map(|member| percent_to_pixels(block_rect(member), canvas))
                    .collect::<Vec<_>>(),
            );
            ArrangeUnit { members, rect }
        })
        .collect()
}

fn move_unit(
    unit: &ArrangeUnit,
    target: PixelRect,
    canvas: CanvasRect,
    rects_by_id: &mut HashMap<String, PixelRect>,
) {
    let delta_left = target.left - unit.rect.left;
    let delta_top = target.top - unit.rect.top;
    for member in &unit.members {
        let rect = percent_to_pixels(block_rect(member), canvas);
        rects_by_id.insert(
            member.id.clone(),
            PixelRect {
                left: rect.left + delta_left,
                top: rect.top + delta_top,
                ..rect
            },
        );
    }
}

pub fn align_blocks(
    blocks: &[ProfileBlock],
    selected_block_ids: &[String],
    alignment: BlockAlignment,
    canvas: CanvasRect,
) -> Vec<ProfileBlock> {
    let units = arrange_units(blocks, selected_block_ids, canvas);
    if units.len() < 2 {
        return blocks.to_vec();
    }
    let bounds = bounding_rect(&units.iter().map(|unit| unit.rect).collect::<Vec<_>>());
    let mut rects_by_id = HashMap::new();
    for unit in &units {
        move_unit(
            unit,
            aligned_rect(unit.rect, bounds, alignment),
            canvas,
            &mut rects_by_id,
        );
    }
    apply_rects(blocks, &rects_by_id, canvas)
}

pub fn distribute_blocks(
    blocks: &[ProfileBlock],
    selected_block_ids: &[String],
    distribution: BlockDistribution,
    canvas: CanvasRect,
) -> Vec<ProfileBlock> {
    let horizontal = distribution == BlockDistribution::Horizontal;
    let mut units = arrange_units(blocks, selected_block_ids, canvas);
    units.sort_by(|first, second| {
        let (first_start, second_start) = if horizontal {
            (first.rect.left, second.rect.left)
        } else {
            (first.rect.top, second.rect.top)
        };
        first_start.total_cmp(&second_start)
    });
    if units.len() < 3 {
        return blocks.to_vec();
    }
    let extent = |rect: &PixelRect| if horizontal { rect.width } else { rect.height };
    let bounds = bounding_rect(&units.iter().map(|unit| unit.rect).collect::<Vec<_>>());
    let total: f64 = units.iter().map(|unit| extent(&unit.rect)).sum();
    let gap = (extent(&bounds) - total) / (units.len() - 1) as f64;
    let mut rects_by_id = HashMap::new();
    let mut cursor = if horizontal { bounds.left } else { bounds.top };
    for unit in &units {
        let target = if horizontal {
            PixelRect {
                left: cursor,
                ..unit.rect
            }
        } else {
            PixelRect {
                top: cursor,
                ..unit.rect
            }
        };
        move_unit(unit, target, canvas, &mut rects_by_id);
        cursor += extent(&unit.rect) + gap;
    }
    apply_rects(blocks, &rects_by_id, canvas)
}

pub fn nudge_blocks(
    blocks: &[ProfileBlock],
    selected_block_ids: &[String],
    delta_x: f64,
    delta_y: f64,
) -> Option<Vec<ProfileBlock>> {
    let movable: Vec<&ProfileBlock> = blocks
        .iter()
        .filter(|block| selected_block_ids.contains(&block.id) && block.locked != Some(true))
        .collect();
    if movable.is_empty() {
        return None;
    }
    let min_x = movable
        .iter()
        .map(|block| block.x)
        .fold(f64::INFINITY, f64::min);
    let min_y = movable
        .iter()
        .map(|block| block.y)
        .fold(f64::INFINITY, f64::min);
    let max_right = movable
        .iter()
        .map(|block| block.x + block.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_bottom = movable
        .iter()
        .map(|block| block.y + block.height)
        .fold(f64::NEG_INFINITY, f64::max);
    let allowed_x = delta_x.max(-min_x).min(100.0 - max_right);
    let allowed_y = delta_y.max(-min_y).min(100.0 - max_bottom);
    if allowed_x == 0.0 && allowed_y == 0.0 {
        return None;
    }
    let movable_ids: Vec<String> = movable.iter().map(|block| block.id.clone()).collect();
    Some(
        blocks
            .iter()
            .cloned()
            .map(|mut block| {
                if movable_ids.contains(&block.id) {
                    block.x = round_percent(block.x + allowed_x);
                    block.y = round_percent(block.y + allowed_y);
                }
                block
            })
            .collect(),
    )
}

pub fn create_block_copies(blocks: &[ProfileBlock], sources: &[ProfileBlock]) -> Vec<ProfileBlock> {
    let capacity = MAX_PROFILE_BLOCKS.saturating_sub(blocks.len());
    let base_z_index = next_z_index(blocks.iter().map(|block| block.z_index));
    let mut sorted = sources.to_vec();
    sorted.sort_by(|first, second| first.z_index.total_cmp(&second.z_index));
    let copies = sorted
        .into_iter()
        .take(capacity)
        .enumerate()
        .map(|(index, mut block)| {
            block.id = uuid::Uuid::new_v4().to_string();
            block.x = round_percent((block.x + COPY_OFFSET_PERCENT).min(100.0 - block.width));
            block.y = round_percent((block.y + COPY_OFFSET_PERCENT).min(100.0 - block.height));
            block.z_index = base_z_index + index as f64;
            block.locked = Some(false);
            block
        })
        .collect();
    remap_group_ids(copies)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str, x: f64, y: f64) -> ProfileBlock {
        serde_json::from_value(serde_json::json!({
            "id": id, "type": "divider", "x": x, "y": y, "width": 20, "height": 5, "zIndex": 1
        }))
        .unwrap()
    }

    const CANVAS: CanvasRect = CanvasRect {
        width: 1600.0,
        height: 900.0,
    };

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn aligning_left_moves_every_block_to_the_leftmost_edge() {
        let blocks = vec![block("a", 10.0, 0.0), block("b", 30.0, 10.0)];
        let aligned = align_blocks(&blocks, &ids(&["a", "b"]), BlockAlignment::Left, CANVAS);
        assert_eq!(aligned[1].x, 10.0);
    }

    #[test]
    fn distributing_spaces_three_blocks_evenly() {
        let blocks = vec![
            block("a", 0.0, 0.0),
            block("b", 25.0, 0.0),
            block("c", 80.0, 0.0),
        ];
        let spread = distribute_blocks(
            &blocks,
            &ids(&["a", "b", "c"]),
            BlockDistribution::Horizontal,
            CANVAS,
        );
        assert_eq!(spread[1].x, 40.0);
    }

    #[test]
    fn nudging_stays_inside_the_canvas() {
        let blocks = vec![block("a", 1.0, 0.0)];
        let nudged = nudge_blocks(&blocks, &ids(&["a"]), -5.0, 0.0).unwrap();
        assert_eq!(nudged[0].x, 0.0);
        assert!(nudge_blocks(&nudged, &ids(&["a"]), -1.0, 0.0).is_none());
    }

    #[test]
    fn copies_are_offset_on_top_and_unlocked() {
        let blocks = vec![block("a", 10.0, 10.0)];
        let copies = create_block_copies(&blocks, &blocks);
        assert_eq!(copies.len(), 1);
        assert_ne!(copies[0].id, "a");
        assert_eq!((copies[0].x, copies[0].y), (12.0, 12.0));
        assert_eq!(copies[0].z_index, 2.0);
        assert_eq!(copies[0].locked, Some(false));
    }
}
