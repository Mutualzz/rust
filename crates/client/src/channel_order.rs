use mutualzz_protocol::{Channel, ChannelType};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOrderUpdate {
    pub id: String,
    pub parent_id: Option<String>,
    pub position: i32,
}

fn is_category(channel: &Channel) -> bool {
    channel.channel_type == ChannelType::Category
}

pub fn reorder_flat_channels<'a>(
    flat: &[&'a Channel],
    old_index: usize,
    new_index: usize,
) -> Vec<&'a Channel> {
    let Some(moving) = flat.get(old_index).copied() else {
        return flat.to_vec();
    };
    if new_index >= flat.len() {
        return flat.to_vec();
    }
    if !is_category(moving) {
        let mut order = flat.to_vec();
        let item = order.remove(old_index);
        order.insert(new_index, item);
        return order;
    }
    let in_group = |channel: &Channel| {
        channel.id == moving.id || channel.parent_id.as_deref() == Some(moving.id.as_str())
    };
    let group: Vec<&Channel> = flat
        .iter()
        .copied()
        .filter(|channel| in_group(channel))
        .collect();
    let mut order: Vec<&Channel> = flat
        .iter()
        .copied()
        .filter(|channel| !in_group(channel))
        .collect();
    let insert_at = if new_index > old_index {
        (new_index + 1).saturating_sub(group.len())
    } else {
        new_index
    }
    .min(order.len());
    order.splice(insert_at..insert_at, group);
    order
}

pub fn channel_order_updates(order: &[&Channel]) -> Vec<ChannelOrderUpdate> {
    let mut current_category: Option<&str> = None;
    order
        .iter()
        .enumerate()
        .map(|(index, channel)| {
            let parent_id = if is_category(channel) {
                current_category = Some(channel.id.as_str());
                None
            } else {
                current_category.map(str::to_owned)
            };
            ChannelOrderUpdate {
                id: channel.id.clone(),
                parent_id,
                position: index as i32,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, category: bool, parent: Option<&str>) -> Channel {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "type": if category { 2 } else { 0 },
            "spaceId": "space",
            "name": id,
            "topic": null,
            "position": 0,
            "parentId": parent,
            "lastMessageId": null,
            "recipients": null,
            "icon": null,
            "flags": null
        }))
        .expect("channel")
    }

    fn ids(order: &[&Channel]) -> Vec<String> {
        order.iter().map(|channel| channel.id.clone()).collect()
    }

    #[test]
    fn a_channel_moves_into_another_category() {
        let general = channel("general", false, None);
        let text = channel("text", true, None);
        let chat = channel("chat", false, Some("text"));
        let flat = [&general, &text, &chat];
        let order = reorder_flat_channels(&flat, 0, 2);
        assert_eq!(ids(&order), ["text", "chat", "general"]);
        let updates = channel_order_updates(&order);
        assert_eq!(
            updates[2],
            ChannelOrderUpdate {
                id: "general".to_owned(),
                parent_id: Some("text".to_owned()),
                position: 2,
            }
        );
        assert_eq!(updates[0].parent_id, None);
    }

    #[test]
    fn a_category_moves_with_its_children() {
        let first = channel("first", true, None);
        let first_child = channel("first-child", false, Some("first"));
        let second = channel("second", true, None);
        let second_child = channel("second-child", false, Some("second"));
        let flat = [&first, &first_child, &second, &second_child];
        let down = reorder_flat_channels(&flat, 0, 3);
        assert_eq!(
            ids(&down),
            ["second", "second-child", "first", "first-child"]
        );
        let up = reorder_flat_channels(&flat, 2, 0);
        assert_eq!(ids(&up), ["second", "second-child", "first", "first-child"]);
    }

    #[test]
    fn channels_above_every_category_have_no_parent() {
        let loose = channel("loose", false, Some("old"));
        let category = channel("category", true, None);
        let updates = channel_order_updates(&[&loose, &category]);
        assert_eq!(updates[0].parent_id, None);
        assert_eq!(updates[1].position, 1);
    }
}
