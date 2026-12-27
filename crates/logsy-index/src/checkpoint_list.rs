use std::sync::Arc;

/// Offsets in one shared block. Part of the memory layout, not a tuning value:
/// it only decides how much a copy of the list copies.
const BLOCK_LEN: usize = 1_024;

/// Ascending offsets that can be copied without copying them: full blocks are
/// shared, and only the last one is the copy's own. A view takes a copy of a
/// growing index under a lock this way, and reads files with it afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckpointList {
    full: Vec<Arc<[u64]>>,
    last: Vec<u64>,
}

impl CheckpointList {
    /// A list with one offset.
    pub(crate) fn new(first: u64) -> Self {
        Self {
            full: Vec::new(),
            last: vec![first],
        }
    }

    pub(crate) fn push(&mut self, offset: u64) {
        if self.last.len() == BLOCK_LEN {
            self.full.push(std::mem::take(&mut self.last).into());
        }
        self.last.push(offset);
    }

    pub(crate) fn len(&self) -> usize {
        self.full.len() * BLOCK_LEN + self.last.len()
    }

    pub(crate) fn get(&self, index: usize) -> Option<u64> {
        let block = match self.full.get(index / BLOCK_LEN) {
            Some(block) => block,
            None => self.last.as_slice(),
        };
        let start = (index / BLOCK_LEN).min(self.full.len()) * BLOCK_LEN;
        block.get(index - start).copied()
    }

    /// How many offsets are at or before `offset`.
    pub(crate) fn count_up_to(&self, offset: u64) -> usize {
        let starts_before = |block: &Arc<[u64]>| block.first().is_some_and(|&at| at <= offset);
        let blocks = self.full.partition_point(starts_before);
        let in_last = self.last.partition_point(|&at| at <= offset);
        if in_last > 0 || blocks == 0 {
            return self.full.len() * BLOCK_LEN * usize::from(in_last > 0) + in_last;
        }
        let before = (blocks - 1) * BLOCK_LEN;
        before + self.full[blocks - 1].partition_point(|&at| at <= offset)
    }

    /// Heap memory of the list, shared blocks included.
    pub(crate) fn heap_bytes(&self) -> usize {
        self.full.len() * BLOCK_LEN * size_of::<u64>()
            + self.full.capacity() * size_of::<Arc<[u64]>>()
            + self.last.capacity() * size_of::<u64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offsets 0, 10, 20 and so on.
    fn tens(count: usize) -> CheckpointList {
        let mut list = CheckpointList::new(0);
        (1..count).for_each(|n| list.push(n as u64 * 10));
        list
    }

    #[test]
    fn it_answers_like_a_plain_list_around_every_block_edge() {
        for count in [
            1,
            2,
            BLOCK_LEN - 1,
            BLOCK_LEN,
            BLOCK_LEN + 1,
            3 * BLOCK_LEN,
            3 * BLOCK_LEN + 5,
        ] {
            let list = tens(count);
            assert_eq!(list.len(), count);
            let edges = [
                0,
                1,
                BLOCK_LEN - 1,
                BLOCK_LEN,
                BLOCK_LEN + 1,
                2 * BLOCK_LEN,
                count - 1,
                count,
                count + BLOCK_LEN,
            ];
            for index in edges {
                let expected = (index < count).then_some(index as u64 * 10);
                assert_eq!(list.get(index), expected, "{index} of {count}");
                for offset in [index as u64 * 10, index as u64 * 10 + 9] {
                    let expected = count.min(offset as usize / 10 + 1);
                    assert_eq!(list.count_up_to(offset), expected, "{offset} of {count}");
                }
            }
        }
    }

    #[test]
    fn a_copy_shares_the_full_blocks_and_does_not_see_later_offsets() {
        let mut list = tens(2 * BLOCK_LEN + 1);
        let copy = list.clone();
        list.push(u64::MAX);
        assert!(Arc::ptr_eq(&list.full[0], &copy.full[0]));
        assert_eq!(copy.len(), 2 * BLOCK_LEN + 1);
        assert_eq!(list.len(), 2 * BLOCK_LEN + 2);
    }
}
