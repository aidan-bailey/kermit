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

mod pins;

pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};
