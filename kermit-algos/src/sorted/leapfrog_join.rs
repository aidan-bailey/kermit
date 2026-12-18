//! Leapfrog join: the k-way intersection of sorted linear iterators, after
//! Algorithms 1–4 of [Veldhuizen 2014](https://arxiv.org/abs/1210.0481).

use kermit_iters::LinearIterator;

/// The leapfrog join of `k` sorted [`LinearIterator`]s: the keys all `k`
/// hold, in ascending order.
///
/// # The ring
///
/// The iterators form a ring that `p` walks cyclically. As in the paper, the
/// ring stays sorted by the iterators' current keys read from `p`: the
/// iterator at `p` holds the least key and the one before it the greatest.
/// That is why one comparison, least against greatest, proves every
/// iterator is at the same key. The paper sorts its iterator array itself;
/// here the iterators stay where they were given and `ring` holds their
/// indices in ring order, so the paper's `Iter[p]` is
/// [`iter_at(p)`](Self::iter_at).
///
/// # Participants
///
/// The join runs over the iterators `ring` names, its *participants*, which
/// need not be all of `iterators`: [`set_participants`](Self::set_participants)
/// names another set and moves no iterator. The triejoin uses it to run the
/// paper's one leapfrog join per variable (§3.5) over iterators those joins
/// share.
///
/// Call [`leapfrog_init`](Self::leapfrog_init) before any other operation,
/// and only while `k >= 1`.
pub(crate) struct LeapfrogJoinIter<IT>
where
    IT: LinearIterator,
{
    /// Every iterator the join may run over, in the order they were given.
    pub(crate) iterators: Vec<IT>,
    /// The participants: indices into `iterators`, in ring order (see
    /// [the ring](Self#the-ring)).
    ring: Vec<usize>,
    /// The paper's ring position `p`: an index into `ring`.
    p: usize,
}

impl<IT> LeapfrogJoinIter<IT>
where
    IT: LinearIterator,
{
    /// Creates a new leapfrog join over the given sorted iterators, all of
    /// them participants.
    pub(crate) fn new(iterators: Vec<IT>) -> Self {
        LeapfrogJoinIter {
            ring: (0..iterators.len()).collect(),
            iterators,
            p: 0,
        }
    }

    /// Makes the iterators at `participants` (indices into `iterators`) the
    /// ones the join runs over, leaving it as [`new`](Self::new) over just
    /// those would: the ring in the order given and `p = 0`. No iterator
    /// moves, and `ring` keeps its buffer, so once it has grown to the widest
    /// set this allocates nothing (issue #83).
    pub(crate) fn set_participants(&mut self, participants: &[usize]) {
        self.ring.clear();
        self.ring.extend_from_slice(participants);
        self.p = 0;
    }

    /// Returns the number of iterators being joined: the participants.
    pub(crate) fn k(&self) -> usize { self.ring.len() }

    /// The iterator at ring position `i`: the paper's `Iter[i]`.
    fn iter_at(&self, i: usize) -> &IT { &self.iterators[self.ring[i]] }

    /// The iterator at ring position `i`, mutably.
    fn iter_at_mut(&mut self, i: usize) -> &mut IT { &mut self.iterators[self.ring[i]] }

    /// Returns the current common key, or `None` once the join is exhausted
    /// (the iterator at `p` is then the one that ran off its end).
    pub(crate) fn key(&self) -> Option<usize> { self.iter_at(self.p).key() }

    /// Returns `true` once any participant has run off its end: no further
    /// common key exists. The paper keeps this as a flag; it is derived here.
    pub(crate) fn at_end(&self) -> bool { self.ring.iter().any(|&i| self.iterators[i].at_end()) }

    /// Algorithm 1, `leapfrog-init`: sorts the ring by current key and finds
    /// the first common key. Returns whether one exists.
    pub(crate) fn leapfrog_init(&mut self) -> bool {
        for &i in &self.ring {
            let iter = &mut self.iterators[i];
            // The paper's iterators are always positioned on a key, as a trie
            // iterator is after `open`. A fresh `LinearIterator` sits before
            // its first key instead, so step it there first.
            if iter.key().is_none() {
                iter.next();
            }
            if iter.at_end() {
                return false;
            }
        }
        self.ring.sort_unstable_by_key(|&i| self.iterators[i].key());
        self.p = 0;
        // The ring is sorted and no iterator is at its end, so the last one
        // holds the greatest key.
        let max_key = self.iter_at(self.k() - 1).key().unwrap();
        self.leapfrog_search(max_key).is_some()
    }

    /// Algorithm 2, `leapfrog-search`: from a sorted ring, seeks the
    /// iterator with the least key to the greatest key until all agree.
    /// Returns the key they agree on, or `None` if one ran off its end.
    ///
    /// `max_key` is the paper's `x′`, the greatest key: that of the iterator
    /// before `p` in the ring. The paper reads it from that iterator on
    /// entry. Every caller here has just moved that iterator and holds its
    /// key, so the key is handed in, and the common key is handed back:
    /// re-reading both through `key()` on every step of the join's innermost
    /// loop cost about a tenth of the join time.
    ///
    /// Each pass that does not return moves `iter_at(p)` strictly forward,
    /// since its least key differs from the greatest, and makes it the new
    /// greatest. So the ring stays sorted from the next `p`, and the loop
    /// ends within as many seeks as the iterators have keys.
    fn leapfrog_search(&mut self, mut max_key: usize) -> Option<usize> {
        loop {
            // No iterator is at its end here, so the key is `Some`.
            let least_key = self.iter_at(self.p).key().unwrap();
            if least_key == max_key {
                return Some(max_key); // every iterator is at the same key
            }
            let iter = self.iter_at_mut(self.p);
            // `seek` returns whether it landed on a key: `false` is the
            // paper's `atEnd`.
            if !iter.seek(max_key) {
                return None;
            }
            max_key = iter.key().unwrap();
            self.advance_p();
        }
    }

    /// The paper's `p := p + 1 mod k`. A compare rather than a division,
    /// since it runs once for every key the join visits.
    fn advance_p(&mut self) {
        self.p += 1;
        if self.p == self.k() {
            self.p = 0;
        }
    }

    /// Algorithm 3, `leapfrog-next`: moves to the next common key and
    /// returns it, or `None` if there is none.
    pub(crate) fn leapfrog_next(&mut self) -> Option<usize> {
        // `None` here is the paper's `atEnd`: the iterator ran off its end.
        let key = self.iter_at_mut(self.p).next()?;
        self.advance_p();
        self.leapfrog_search(key)
    }

    /// Algorithm 4, `leapfrog-seek`: moves to the least common key
    /// `≥ seek_key`. Returns whether one exists.
    pub(crate) fn leapfrog_seek(&mut self, seek_key: usize) -> bool {
        let iter = self.iter_at_mut(self.p);
        if !iter.seek(seek_key) {
            return false;
        }
        let key = iter.key().unwrap();
        self.advance_p();
        self.leapfrog_search(key).is_some()
    }
}

#[cfg(test)]
mod tests {
    use {super::*, kermit_iters::LinearIterable};

    #[test]
    fn test_leapfrog_join_iter() {
        let v1: Vec<usize> = vec![1, 2, 3];
        let v2: Vec<usize> = vec![2, 3, 4];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
        assert_eq!(join_iter.leapfrog_next(), Some(3));
        assert_eq!(join_iter.leapfrog_next(), None);
    }

    #[test]
    fn test_leapfrog_join_iter_empty() {
        let v1: Vec<usize> = vec![];
        let v2: Vec<usize> = vec![];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }

    #[test]
    fn test_leapfrog_join_iter_no_common_elements() {
        let v1: Vec<usize> = vec![1, 3, 5];
        let v2: Vec<usize> = vec![2, 4, 6];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }

    #[test]
    fn test_leapfrog_join_iter_single_iterator() {
        let v1: Vec<usize> = vec![1, 2, 3];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(1));
    }

    #[test]
    fn test_leapfrog_join_iter_multiple_vectors_with_common_elements() {
        let v1: Vec<usize> = vec![1, 2, 3, 5];
        let v2: Vec<usize> = vec![2, 4, 5, 6];
        let v3: Vec<usize> = vec![2, 5, 7];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
        assert_eq!(join_iter.leapfrog_next(), Some(5));
        assert_eq!(join_iter.leapfrog_next(), None);
    }

    #[test]
    fn test_leapfrog_join_iter_no_common_elements_multiple_vectors() {
        let v1: Vec<usize> = vec![1, 3, 5];
        let v2: Vec<usize> = vec![2, 4, 6];
        let v3: Vec<usize> = vec![7, 8, 9];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }

    #[test]
    fn test_leapfrog_join_iter_empty_and_non_empty() {
        let v1: Vec<usize> = vec![];
        let v2: Vec<usize> = vec![1, 2, 3];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }

    #[test]
    fn test_leapfrog_join_iter_multiple_empty_vectors() {
        let v1: Vec<usize> = vec![];
        let v2: Vec<usize> = vec![];
        let v3: Vec<usize> = vec![];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }

    #[test]
    fn test_leapfrog_join_iter_single_common_element() {
        let v1: Vec<usize> = vec![1, 2, 3];
        let v2: Vec<usize> = vec![2];

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
    }

    #[test]
    fn test_leapfrog_join_iter_multiple_vectors_with_duplicates() {
        let v1: Vec<usize> = vec![1, 2, 3];
        let v2: Vec<usize> = vec![2, 4];
        let v3: Vec<usize> = vec![2, 5, 7];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
    }

    #[test]
    fn test_leapfrog_join_iter_large_vectors() {
        let v1: Vec<usize> = (1..1000).map(|x| x as usize).collect();
        let v2: Vec<usize> = (500..1500).map(|x| x as usize).collect();

        let mut join_iter = LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter()]);

        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(500));
        assert_eq!(join_iter.leapfrog_next(), Some(501));
    }

    /// The triejoin names new participants on every depth change, and after
    /// `triejoin_up` steps the join without calling `leapfrog_init`. So
    /// `set_participants` must reset the ring position as well as the ring,
    /// and the join must then run over the named iterators only.
    #[test]
    fn test_leapfrog_join_iter_set_participants_behaves_like_new() {
        let v1: Vec<usize> = vec![1, 2, 3, 5];
        let v2: Vec<usize> = vec![2, 4, 5, 6];
        let v3: Vec<usize> = vec![2, 7];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);
        join_iter.set_participants(&[0, 1]);
        assert_eq!(join_iter.k(), 2);
        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
        assert_ne!(join_iter.p, 0, "the used join should sit mid-ring");
        // A join still over all three would not report the 5 that only `v1`
        // and `v2` share.
        assert_eq!(join_iter.leapfrog_next(), Some(5));
        assert_eq!(join_iter.leapfrog_next(), None);
        assert!(join_iter.at_end());

        join_iter.set_participants(&[2]);
        assert_eq!(join_iter.ring, vec![2]);
        assert_eq!(join_iter.p, 0);
        // `v3` was never moved, so it is not at its end although the join
        // over the other two was.
        assert!(!join_iter.at_end());
        assert!(join_iter.leapfrog_init());
        assert_eq!(join_iter.key(), Some(2));
        assert_eq!(join_iter.leapfrog_next(), Some(7));
        assert_eq!(join_iter.leapfrog_next(), None);
    }

    #[test]
    fn test_leapfrog_join_iter_multiple_vectors_with_one_empty() {
        let v1: Vec<usize> = vec![1, 2, 3];
        let v2: Vec<usize> = vec![];
        let v3: Vec<usize> = vec![2, 4, 6];

        let mut join_iter =
            LeapfrogJoinIter::new(vec![v1.linear_iter(), v2.linear_iter(), v3.linear_iter()]);

        assert!(!join_iter.leapfrog_init());
    }
}
