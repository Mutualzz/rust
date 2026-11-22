use std::collections::{HashMap, HashSet};

use mutualzz_protocol::ProfileBlock;

use super::profile_editor::remove_single_member_groups;

fn group_sizes(blocks: &[ProfileBlock]) -> HashMap<&str, usize> {
    let mut sizes = HashMap::new();
    for group_id in blocks.iter().filter_map(|block| block.group_id.as_deref()) {
        *sizes.entry(group_id).or_default() += 1;
    }
    sizes
}

fn selected_group_ids<'blocks>(
    blocks: &'blocks [ProfileBlock],
    selected_block_ids: &[String],
) -> HashSet<&'blocks str> {
    blocks
        .iter()
        .filter(|block| selected_block_ids.contains(&block.id))
        .filter_map(|block| block.group_id.as_deref())
        .collect()
}

pub fn expand_selection_to_groups(
    selected_block_ids: &[String],
    blocks: &[ProfileBlock],
) -> Vec<String> {
    let group_ids = selected_group_ids(blocks, selected_block_ids);
    if group_ids.is_empty() {
        return selected_block_ids.to_vec();
    }
    let mut expanded = selected_block_ids.to_vec();
    for block in blocks {
        if block
            .group_id
            .as_deref()
            .is_some_and(|group_id| group_ids.contains(group_id))
            && !expanded.contains(&block.id)
        {
            expanded.push(block.id.clone());
        }
    }
    expanded
}

pub fn grouped_block_ids(blocks: &[ProfileBlock]) -> HashSet<String> {
    let sizes = group_sizes(blocks);
    blocks
        .iter()
        .filter(|block| {
            block
                .group_id
                .as_deref()
                .is_some_and(|group_id| sizes.get(group_id).copied().unwrap_or(0) > 1)
        })
        .map(|block| block.id.clone())
        .collect()
}

pub fn can_group_selection(blocks: &[ProfileBlock], selected_block_ids: &[String]) -> bool {
    if selected_block_ids.len() < 2 {
        return false;
    }
    let selected: Vec<&ProfileBlock> = blocks
        .iter()
        .filter(|block| selected_block_ids.contains(&block.id))
        .collect();
    let first_group_id = selected.first().and_then(|block| block.group_id.as_deref());
    let already_one_group = first_group_id.is_some_and(|group_id| {
        selected
            .iter()
            .all(|block| block.group_id.as_deref() == Some(group_id))
            && group_sizes(blocks).get(group_id).copied() == Some(selected.len())
    });
    !already_one_group
}

pub fn can_ungroup_selection(blocks: &[ProfileBlock], selected_block_ids: &[String]) -> bool {
    let grouped = grouped_block_ids(blocks);
    selected_block_ids
        .iter()
        .any(|block_id| grouped.contains(block_id))
}

pub fn group_blocks(blocks: &[ProfileBlock], selected_block_ids: &[String]) -> Vec<ProfileBlock> {
    if !can_group_selection(blocks, selected_block_ids) {
        return blocks.to_vec();
    }
    let group_id = uuid::Uuid::new_v4().to_string();
    remove_single_member_groups(
        blocks
            .iter()
            .cloned()
            .map(|mut block| {
                if selected_block_ids.contains(&block.id) {
                    block.group_id = Some(group_id.clone());
                }
                block
            })
            .collect(),
    )
}

pub fn remap_group_ids(copies: Vec<ProfileBlock>) -> Vec<ProfileBlock> {
    let mut next_group_ids: HashMap<String, String> = HashMap::new();
    let remapped = copies
        .into_iter()
        .map(|mut block| {
            if let Some(group_id) = block.group_id.take() {
                let next = next_group_ids
                    .entry(group_id)
                    .or_insert_with(|| uuid::Uuid::new_v4().to_string());
                block.group_id = Some(next.clone());
            }
            block
        })
        .collect();
    remove_single_member_groups(remapped)
}

pub fn ungroup_blocks(blocks: &[ProfileBlock], selected_block_ids: &[String]) -> Vec<ProfileBlock> {
    let group_ids: HashSet<String> = selected_group_ids(blocks, selected_block_ids)
        .into_iter()
        .map(str::to_owned)
        .collect();
    if group_ids.is_empty() {
        return blocks.to_vec();
    }
    blocks
        .iter()
        .cloned()
        .map(|mut block| {
            if block
                .group_id
                .as_ref()
                .is_some_and(|group_id| group_ids.contains(group_id))
            {
                block.group_id = None;
            }
            block
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str, group_id: Option<&str>) -> ProfileBlock {
        let mut value = serde_json::json!({ "id": id, "type": "divider", "x": 0, "y": 0, "width": 20, "height": 5 });
        if let Some(group_id) = group_id {
            value["groupId"] = serde_json::Value::String(group_id.to_owned());
        }
        serde_json::from_value(value).unwrap()
    }

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn selecting_a_member_expands_to_the_whole_group() {
        let blocks = vec![
            block("a", Some("g")),
            block("b", Some("g")),
            block("c", None),
        ];
        let expanded = expand_selection_to_groups(&ids(&["a"]), &blocks);
        assert_eq!(expanded, ids(&["a", "b"]));
        assert_eq!(
            expand_selection_to_groups(&ids(&["c"]), &blocks),
            ids(&["c"])
        );
    }

    #[test]
    fn grouping_and_ungrouping_follow_the_electron_rules() {
        let blocks = vec![block("a", None), block("b", None), block("c", None)];
        assert!(!can_group_selection(&blocks, &ids(&["a"])));
        let grouped = group_blocks(&blocks, &ids(&["a", "b"]));
        assert!(grouped[0].group_id.is_some());
        assert_eq!(grouped[0].group_id, grouped[1].group_id);
        assert!(!can_group_selection(&grouped, &ids(&["a", "b"])));
        assert!(can_ungroup_selection(&grouped, &ids(&["a"])));
        let ungrouped = ungroup_blocks(&grouped, &ids(&["a"]));
        assert!(ungrouped.iter().all(|block| block.group_id.is_none()));
    }
}
