//! The random streams behind H2O's data.
//!
//! The generator itself (`SplitMix64`, Lemire's bounded draws and the
//! Fisher-Yates shuffle) is shared with the other generators and lives in
//! `crate::rng`, where its reasons for being in-repo are written down.
//!
//! Key generation gives every (column, step) pair its own stream (see
//! [`stream`]), so no relation's data depends on the order in which the
//! others are made.

use crate::rng::{mix, SplitMix64};

/// H2O's key columns, numbered as the streams number them. Renumbering one
/// changes every relation the generator writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyColumn {
    /// `id1`, the key of `small`.
    Id1 = 0,
    /// `id2`, the key of `medium`.
    Id2 = 1,
    /// `id3`, the key of `big`.
    Id3 = 2,
}

/// The steps of key generation that draw random numbers, numbered as the
/// streams number them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Shuffling the pool of keys.
    Pool = 0,
    /// Drawing the keys that pad `x`'s column out to N rows.
    Pad = 1,
    /// Shuffling `x`'s column.
    LeftShuffle = 2,
    /// Shuffling the right-hand table.
    RightShuffle = 3,
}

/// The generator of one (column, step) pair under `seed`. Its state is
/// `mix(seed << 32 | (column * 4 + step))`. That input is injective in
/// (seed, column, step) and `mix` is a bijection, so every stream starts at
/// its own point on the 2⁶⁴ cycle, and no relation depends on the order in
/// which the others are generated.
pub(crate) fn stream(seed: u32, column: KeyColumn, step: Step) -> SplitMix64 {
    let id = column as u64 * 4 + step as u64;
    SplitMix64::new(mix((u64::from(seed) << 32) | id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All twelve (column, step) pairs, in stream-number order.
    const ALL_STREAMS: [(KeyColumn, Step); 12] = [
        (KeyColumn::Id1, Step::Pool),
        (KeyColumn::Id1, Step::Pad),
        (KeyColumn::Id1, Step::LeftShuffle),
        (KeyColumn::Id1, Step::RightShuffle),
        (KeyColumn::Id2, Step::Pool),
        (KeyColumn::Id2, Step::Pad),
        (KeyColumn::Id2, Step::LeftShuffle),
        (KeyColumn::Id2, Step::RightShuffle),
        (KeyColumn::Id3, Step::Pool),
        (KeyColumn::Id3, Step::Pad),
        (KeyColumn::Id3, Step::LeftShuffle),
        (KeyColumn::Id3, Step::RightShuffle),
    ];

    #[test]
    fn streams_are_seeded_by_seed_column_and_step() {
        assert_eq!(
            stream(108, KeyColumn::Id3, Step::Pool).next_u64(),
            0x44a7_9af1_687f_f9dc
        );
        assert_eq!(
            stream(108, KeyColumn::Id1, Step::Pad).next_u64(),
            0xa1b0_6f19_77ea_1cb8
        );
        assert_eq!(
            stream(108, KeyColumn::Id2, Step::RightShuffle).next_u64(),
            0xde70_fad6_0a6e_c795
        );
        let firsts: std::collections::HashSet<u64> = ALL_STREAMS
            .iter()
            .map(|&(column, step)| stream(108, column, step).next_u64())
            .collect();
        assert_eq!(firsts.len(), 12, "two (column, step) pairs share a stream");
        assert_ne!(
            stream(109, KeyColumn::Id3, Step::Pool).next_u64(),
            stream(108, KeyColumn::Id3, Step::Pool).next_u64(),
            "the seed must reach the stream"
        );
    }
}
