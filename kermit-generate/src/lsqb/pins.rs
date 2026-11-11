//! What an LSQB run is checked against: where LDBC serves the archives, the
//! SHA-256 of each, the `example` archive kermit embeds, and the counts LSQB
//! publishes for each scale factor. Nothing here is fetched or computed at
//! run time.

use kermit_bench::{LsqbQuery, LsqbScale};

/// Where LDBC serves the archives:
/// `{LDBC_BASE}/social-network-sf{SF}-merged-fk.tar.zst`.
pub const LDBC_BASE: &str = "https://datasets.ldbcouncil.org/lsqb";

/// SHA-256 (lowercase hex) of the embedded `example` archive, checked against
/// the embedded bytes by a unit test. The bytes are the pin, not the command
/// in `vendor/lsqb/README.md`.
pub const VENDORED_SHA256: &str =
    "33a580e99d74841f9d607f55668a743306daab66d6da8cfdb190f90c68dd90f9";

/// The `example` archive, embedded so that `scale: example` reads no file at
/// run time. LDBC does not host this scale factor.
// Read by the generator's streaming pass (Story 4), which removes this allow.
#[allow(dead_code)]
pub(crate) const VENDORED_EXAMPLE: &[u8] =
    include_bytes!("../../vendor/lsqb/social-network-sfexample-merged-fk.tar.zst");

/// The upstream file and commit the published counts are read from;
/// `meta.json` records it.
pub const COUNTS_SOURCE: &str =
    "ldbc/lsqb expected-output/expected-output.csv at 3e455f6255cbbf017f0bcb0144b50d3f1b582f58";

/// The pinned SHA-256 (64 lowercase hex characters) of `scale`'s archive.
///
/// The remote digests were measured by downloading each archive once from
/// [`LDBC_BASE`] on 2026-11-11; `Example` is [`VENDORED_SHA256`].
pub fn archive_sha256(scale: LsqbScale) -> &'static str {
    match scale {
        | LsqbScale::Example => VENDORED_SHA256,
        | LsqbScale::Sf0_1 => "1b7a44c23b4adf7ddb0407cb194f33bf6f7c5ccc81b5e7fa1a67e88c1b2bcbd1",
        | LsqbScale::Sf0_3 => "b5468702e77502ff4949b48b5786274053a4c70ff96e32e747841bfd6a406e5b",
        | LsqbScale::Sf1 => "0d56264a388720addeb30cc6d5cd15f52c22505b87cc6cbff448ae4f30c2615d",
        | LsqbScale::Sf3 => "8ec285f7c1228739edce1c2abd8c506a76db1ddaba5b506d73d6cd1879523d31",
        | LsqbScale::Sf10 => "4f258746e0df49074edc6e79f41e6e2dbb3eef602714e2004c86b523553321bd",
        | LsqbScale::Sf30 => "25ed48bc0f6d99af8d277d23a29411d5ec1f8c142b409d7efff6c723793f89e1",
        | LsqbScale::Sf100 => "ecb5166b00de180d7697e083756c7053b7c02fbf7e8ae3a82b209a70d643b822",
        | LsqbScale::Sf300 => "5afded8874552162c88f1ffef01083be5901a2e01c5d80ee27671b619d674e8d",
    }
}

/// The count LSQB publishes for `query` at `scale`
/// (`expected-output/expected-output.csv`, see [`COUNTS_SOURCE`]).
pub fn published_count(scale: LsqbScale, query: LsqbQuery) -> u64 {
    let [q1, q2, q3, q4] = match scale {
        | LsqbScale::Example => [8, 3, 6, 8],
        | LsqbScale::Sf0_1 => [8773828, 82990, 30456, 784511],
        | LsqbScale::Sf0_3 => [45515831, 277454, 140736, 3461431],
        | LsqbScale::Sf1 => [221636419, 1085627, 753570, 14836038],
        | LsqbScale::Sf3 => [817102702, 3340333, 3186204, 50077955],
        | LsqbScale::Sf10 => [3113376721, 11407928, 15028644, 191214151],
        | LsqbScale::Sf30 => [10492206756, 34873120, 60722082, 654535635],
        | LsqbScale::Sf100 => [38292918372, 115430115, 255675126, 2428631485],
        | LsqbScale::Sf300 => [125171172305, 339888678, 888232530, 7977229449],
    };
    match query {
        | LsqbQuery::Q1 => q1,
        | LsqbQuery::Q2 => q2,
        | LsqbQuery::Q3 => q3,
        | LsqbQuery::Q4 => q4,
    }
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        kermit_bench::{LsqbQuery, LsqbScale},
        sha2::{Digest, Sha256},
        std::collections::HashSet,
    };

    /// Lowercase hex, as `bench fetch` compares digests.
    fn hex(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(out, "{byte:02x}").expect("writing to a String never fails");
        }
        out
    }

    #[test]
    fn the_embedded_example_matches_its_pin() {
        let mut hasher = Sha256::new();
        hasher.update(VENDORED_EXAMPLE);
        assert_eq!(hex(&hasher.finalize()), VENDORED_SHA256);
    }

    #[test]
    fn every_scale_has_a_lowercase_hex_digest() {
        for scale in LsqbScale::ALL {
            let digest = archive_sha256(scale);
            assert_eq!(digest.len(), 64, "{scale}");
            assert!(
                digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
                "{scale}: {digest}"
            );
        }
    }

    #[test]
    fn the_digests_are_all_different() {
        let digests: HashSet<&str> = LsqbScale::ALL.into_iter().map(archive_sha256).collect();
        assert_eq!(digests.len(), LsqbScale::ALL.len());
        assert_eq!(archive_sha256(LsqbScale::Example), VENDORED_SHA256);
    }

    #[test]
    fn published_counts_match_the_spec_table() {
        let row = |scale| LsqbQuery::ALL.map(|query| published_count(scale, query));
        assert_eq!(row(LsqbScale::Example), [8, 3, 6, 8]);
        assert_eq!(row(LsqbScale::Sf0_1), [8773828, 82990, 30456, 784511]);
        assert_eq!(row(LsqbScale::Sf0_3), [45515831, 277454, 140736, 3461431]);
        assert_eq!(row(LsqbScale::Sf1), [221636419, 1085627, 753570, 14836038]);
        assert_eq!(row(LsqbScale::Sf3), [817102702, 3340333, 3186204, 50077955]);
        assert_eq!(row(LsqbScale::Sf10), [
            3113376721, 11407928, 15028644, 191214151
        ]);
        assert_eq!(row(LsqbScale::Sf30), [
            10492206756,
            34873120,
            60722082,
            654535635
        ]);
        assert_eq!(row(LsqbScale::Sf100), [
            38292918372,
            115430115,
            255675126,
            2428631485
        ]);
        assert_eq!(row(LsqbScale::Sf300), [
            125171172305,
            339888678,
            888232530,
            7977229449
        ]);
    }

    #[test]
    fn counts_grow_with_the_scale_factor() {
        // A transposed row or a mistyped digit breaks the order of the real
        // scale factors (the example is a toy graph and comes first).
        for query in LsqbQuery::ALL {
            let counts: Vec<u64> = LsqbScale::ALL
                .into_iter()
                .map(|scale| published_count(scale, query))
                .collect();
            assert!(
                counts.windows(2).all(|pair| pair[0] < pair[1]),
                "{}: {counts:?}",
                query.name()
            );
        }
    }
}
