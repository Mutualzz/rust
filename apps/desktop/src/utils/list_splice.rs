use std::ops::Range;

use gpui::{ListOffset, ListState, Pixels};

pub fn list_splice<T: PartialEq>(old: &[T], new: &[T]) -> Option<(Range<usize>, usize)> {
    if old == new {
        return None;
    }
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(old_item, new_item)| old_item == new_item)
        .count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(old_item, new_item)| old_item == new_item)
        .count();
    Some((prefix..old.len() - suffix, new.len() - suffix - prefix))
}

pub fn sync_list<T: PartialEq>(list_state: &ListState, old: &mut Vec<T>, new: Vec<T>) {
    if let Some((range, count)) = list_splice(old, &new) {
        let scroll_top = list_state.logical_scroll_top();
        let at_top = scroll_top.item_ix == 0 && scroll_top.offset_in_item <= Pixels::ZERO;
        list_state.splice(range, count);
        if at_top {
            list_state.scroll_to(ListOffset::default());
        }
    }
    *old = new;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splices_only_the_changed_range() {
        let old = [0, 1, 2, 9];
        assert_eq!(list_splice(&old, &[0, 1, 2, 3, 9]), Some((3..3, 1)));
        assert_eq!(list_splice(&old, &[0, 5, 1, 2, 9]), Some((1..1, 1)));
        assert_eq!(list_splice(&old, &[0, 2, 9]), Some((1..2, 0)));
        assert_eq!(list_splice(&old, &old), None);
        assert_eq!(list_splice(&[], &old), Some((0..0, 4)));
        assert_eq!(list_splice(&[7, 7], &[7]), Some((1..2, 0)));
    }
}
