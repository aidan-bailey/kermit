//! The LSQB example's published counts (LSQB's `expected-output.csv`), shared
//! by `lsqb_generate.rs` (the generator and the joins in-process) and
//! `cli_lsqb_gen.rs` (the binary). They are literals, not
//! `kermit_generate::lsqb::published_count`, so the tests stay independent of
//! the pins they check.

/// The example's published answer counts, in query order.
pub const EXAMPLE_COUNTS: [(&str, u64); 4] = [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)];
