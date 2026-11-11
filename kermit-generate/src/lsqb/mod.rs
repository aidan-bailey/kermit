//! LSQB, the large-scale subgraph query benchmark, over the LDBC SNB social
//! network.
//!
//! The generator reads one pinned `merged-fk` archive (LDBC's
//! `social-network-sf{SF}-merged-fk.tar.zst`, or the `example` archive that
//! kermit embeds) and writes the binary and unary relations LSQB's queries Q1
//! to Q4 read, each query with the count LSQB publishes for it.
//!
//! - `pins`: the digest of every archive, the embedded example, and the
//!   published counts. Nothing in it is fetched or computed at run time.
//! - `schema`: which CSV file feeds which relation, and the four rules, as
//!   data.
//! - `csv`: the row parser of the pipe-delimited files.
//! - [`LsqbSource`]: where the archive comes from.

// The row parser and the table mapping are read by the generator's streaming
// pass (Story 4), which removes these allows; until then only their tests use
// them.
#[allow(dead_code)]
mod csv;
mod pins;
#[allow(dead_code)]
mod schema;

use kermit_bench::LsqbScale;
pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};

/// Where an LSQB archive comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LsqbSource {
    /// The `example` archive embedded in the binary.
    Vendored,
    /// An archive to download, checked against its pinned digest.
    Remote {
        /// Where to download the `.tar.zst` from.
        url: String,
        /// The archive's SHA-256, 64 lowercase hex characters.
        sha256: String,
    },
}

impl LsqbSource {
    /// The source of `scale`'s archive: `Vendored` for `example` (a mirror is
    /// ignored there), otherwise `{base}/{archive_name}` with its pinned
    /// digest, where `base` is `mirror` without trailing `/`s, or
    /// [`LDBC_BASE`].
    pub fn for_scale(scale: LsqbScale, mirror: Option<&str>) -> Self {
        if scale == LsqbScale::Example {
            return Self::Vendored;
        }
        let base = mirror.unwrap_or(LDBC_BASE).trim_end_matches('/');
        Self::Remote {
            url: format!("{base}/{}", archive_name(scale)),
            sha256: archive_sha256(scale).to_string(),
        }
    }
}

/// The archive's file name: `social-network-sf{scale}-merged-fk.tar.zst`.
pub fn archive_name(scale: LsqbScale) -> String {
    format!("social-network-sf{scale}-merged-fk.tar.zst")
}

/// The one top directory every entry of the archive sits under:
/// `social-network-sf{scale}-merged-fk`.
pub fn top_dir(scale: LsqbScale) -> String { format!("social-network-sf{scale}-merged-fk") }

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::LsqbScale};

    const ARCHIVE_SF0_1: &str = "social-network-sf0.1-merged-fk.tar.zst";

    #[test]
    fn example_is_vendored_and_a_mirror_is_ignored() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, None),
            LsqbSource::Vendored
        );
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, Some("http://127.0.0.1:1")),
            LsqbSource::Vendored
        );
    }

    #[test]
    fn a_remote_scale_reads_ldbcs_host_and_its_pinned_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf0_1, None),
            LsqbSource::Remote {
                url: format!("https://datasets.ldbcouncil.org/lsqb/{ARCHIVE_SF0_1}"),
                sha256: archive_sha256(LsqbScale::Sf0_1).to_string(),
            }
        );
        for scale in LsqbScale::ALL.into_iter().skip(1) {
            let LsqbSource::Remote {
                url,
                sha256,
            } = LsqbSource::for_scale(scale, None)
            else {
                panic!("{scale} must be remote");
            };
            assert_eq!(url, format!("{LDBC_BASE}/{}", archive_name(scale)));
            assert_eq!(sha256, archive_sha256(scale));
        }
    }

    #[test]
    fn a_mirror_replaces_the_host_and_keeps_the_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf1, Some("http://127.0.0.1:8080/lsqb")),
            LsqbSource::Remote {
                url: "http://127.0.0.1:8080/lsqb/social-network-sf1-merged-fk.tar.zst".to_string(),
                sha256: archive_sha256(LsqbScale::Sf1).to_string(),
            }
        );
    }

    #[test]
    fn trailing_slashes_on_a_mirror_are_trimmed() {
        for mirror in ["http://m:1/", "http://m:1//", "http://m:1"] {
            let LsqbSource::Remote {
                url, ..
            } = LsqbSource::for_scale(LsqbScale::Sf0_1, Some(mirror))
            else {
                panic!("SF 0.1 must be remote");
            };
            assert_eq!(url, format!("http://m:1/{ARCHIVE_SF0_1}"), "{mirror}");
        }
    }

    #[test]
    fn archive_and_top_dir_names_follow_the_scale() {
        assert_eq!(archive_name(LsqbScale::Sf0_1), ARCHIVE_SF0_1);
        assert_eq!(top_dir(LsqbScale::Sf0_1), "social-network-sf0.1-merged-fk");
        assert_eq!(
            archive_name(LsqbScale::Example),
            "social-network-sfexample-merged-fk.tar.zst"
        );
        assert_eq!(top_dir(LsqbScale::Sf300), "social-network-sf300-merged-fk");
    }
}
