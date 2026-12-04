//! What is chosen in a list of data: one item, or many, with the anchor a range grows from.

use std::collections::BTreeSet;

/// The items chosen in a table or a tree, by the ids the app gives them (not by their place,
/// which changes when the data is sorted or a branch opens).
///
/// In a single selection at most one item is chosen. In a multiple one a press with Shift
/// chooses the range from the anchor, and a press with the shortcut key adds one item or takes
/// it away.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection<K: Ord + Clone> {
    multi: bool,
    set: BTreeSet<K>,
    anchor: Option<K>,
}

impl<K: Ord + Clone> Selection<K> {
    /// Nothing chosen; `multi` lets more than one be.
    pub fn new(multi: bool) -> Selection<K> {
        Selection {
            multi,
            set: BTreeSet::new(),
            anchor: None,
        }
    }

    /// Returns `true` when multiple items may be selected at once.
    pub fn is_multi(&self) -> bool {
        self.multi
    }

    /// Switches between one and many. Going to one keeps the anchor, or the first item, only.
    pub fn set_multi(&mut self, multi: bool) {
        self.multi = multi;
        if !multi && self.set.len() > 1 {
            let keep = self
                .anchor
                .clone()
                .filter(|a| self.set.contains(a))
                .or_else(|| self.set.iter().next().cloned());
            self.set.clear();
            self.set.extend(keep);
        }
    }

    /// Returns `true` if `id` is currently selected.
    pub fn contains(&self, id: &K) -> bool {
        self.set.contains(id)
    }

    /// Number of currently selected items.
    pub fn len(&self) -> usize {
        self.set.len()
    }

    /// Returns `true` when no items are selected.
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// The chosen items in the order of their ids.
    pub fn iter(&self) -> impl Iterator<Item = &K> {
        self.set.iter()
    }

    /// The item a range of choices grows from.
    pub fn anchor(&self) -> Option<&K> {
        self.anchor.as_ref()
    }

    /// Chooses nothing. The anchor stays.
    pub fn clear(&mut self) {
        self.set.clear();
    }

    /// Chooses this item alone, and makes it the anchor.
    pub fn select_only(&mut self, id: K) {
        self.set.clear();
        self.set.insert(id.clone());
        self.anchor = Some(id);
    }

    /// Adds the item when it is not chosen and takes it away when it is, and makes it the
    /// anchor. In a single selection it replaces the choice, or ends it.
    pub fn toggle(&mut self, id: K) {
        if self.set.remove(&id) {
            self.anchor = Some(id);
            return;
        }
        if !self.multi {
            self.set.clear();
        }
        self.set.insert(id.clone());
        self.anchor = Some(id);
    }

    /// Chooses exactly these items, the range from the anchor to where the person went; the
    /// anchor stays. In a single selection only the last is chosen.
    pub fn set_range(&mut self, ids: impl IntoIterator<Item = K>) {
        self.set.clear();
        if self.multi {
            self.set.extend(ids);
        } else if let Some(last) = ids.into_iter().last() {
            self.set.insert(last);
        }
    }

    /// Chooses all of these (nothing in a single selection), keeping the anchor.
    pub fn select_all(&mut self, ids: impl IntoIterator<Item = K>) {
        if self.multi {
            self.set.extend(ids);
        }
    }

    /// Sets the anchor without choosing anything.
    pub fn set_anchor(&mut self, id: Option<K>) {
        self.anchor = id;
    }

    /// Takes an item out of the choice (it was deleted or moved away).
    pub fn forget(&mut self, id: &K) {
        self.set.remove(id);
        if self.anchor.as_ref() == Some(id) {
            self.anchor = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_selection_holds_one_item() {
        let mut s = Selection::new(false);
        s.select_only(3u64);
        s.toggle(5);
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [5]);
        s.toggle(5);
        assert!(s.is_empty());
        s.set_range([1, 2, 3]);
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [3]);
        s.select_all([1, 2]);
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn a_multiple_selection_toggles_and_grows_by_range() {
        let mut s = Selection::new(true);
        s.select_only(2u64);
        s.toggle(7);
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [2, 7]);
        assert_eq!(s.anchor(), Some(&7));
        s.set_range(4..=6);
        assert_eq!(s.iter().copied().collect::<Vec<_>>(), [4, 5, 6]);
        s.set_multi(false);
        assert_eq!(s.len(), 1);
    }
}
