use std::collections::BTreeMap;

/// The texts that a list shows for its rows, read by a task. `K` tells the rows
/// apart. Only those in view and near it are kept.
#[derive(Debug)]
pub(crate) struct ListTexts<K, V> {
    texts: BTreeMap<K, Result<V, String>>,
    /// The rows that a task reads now.
    asked: Option<Vec<K>>,
}

impl<K, V> Default for ListTexts<K, V> {
    fn default() -> Self {
        Self {
            texts: BTreeMap::new(),
            asked: None,
        }
    }
}

impl<K: Copy + Ord, V> ListTexts<K, V> {
    /// The text of a row, or why it cannot be read. `None` until it was read.
    pub(crate) fn get(&self, row: &K) -> Option<&Result<V, String>> {
        self.texts.get(row)
    }

    /// Says that `shown` is in view, and that the texts of `near` are kept.
    /// Returns the rows to read now, if any, in place of what is being read.
    pub(crate) fn want(&mut self, shown: &[K], near: &[K]) -> Option<Vec<K>> {
        self.texts
            .retain(|row, _| near.contains(row) || shown.contains(row));
        let missing: Vec<K> = shown
            .iter()
            .filter(|row| !self.texts.contains_key(row))
            .copied()
            .collect();
        if missing.is_empty() || self.asked.as_ref() == Some(&missing) {
            return None;
        }
        self.asked = Some(missing.clone());
        Some(missing)
    }

    /// Whether a task reads texts.
    pub(crate) fn is_waiting(&self) -> bool {
        self.asked.is_some()
    }

    /// The task ended with these texts, or with none if it was stopped or
    /// could not start.
    pub(crate) fn take(&mut self, texts: Vec<(K, Result<V, String>)>) {
        self.asked = None;
        self.texts.extend(texts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(row: u64) -> (u64, Result<u64, String>) {
        (row, Ok(row))
    }

    #[test]
    fn each_text_is_asked_for_once() {
        let mut texts = ListTexts::default();
        assert_eq!(texts.want(&[0, 1, 2], &[]), Some(vec![0, 1, 2]));
        assert_eq!(texts.want(&[0, 1, 2], &[]), None, "a task reads them");
        assert_eq!(texts.want(&[1, 2, 3], &[]), Some(vec![1, 2, 3]), "instead");
        texts.take([1, 2, 3].map(text).to_vec());
        assert_eq!(texts.want(&[1, 2, 3], &[]), None);
        assert_eq!(texts.want(&[2, 3, 4], &[1]), Some(vec![4]));
        texts.take(Vec::new());
        assert_eq!(texts.want(&[2, 3, 4], &[]), Some(vec![4]), "it was stopped");
    }

    #[test]
    fn only_what_is_shown_or_near_is_kept() {
        let mut texts = ListTexts::default();
        texts.want(&[1, 2, 3], &[]);
        texts.take([1, 2, 3].map(text).to_vec());
        texts.want(&[3], &[2]);
        let kept = [1, 2, 3].map(|row| texts.get(&row).is_some());
        assert_eq!(kept, [false, true, true]);
    }
}
