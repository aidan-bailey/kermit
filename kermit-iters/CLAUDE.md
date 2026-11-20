# kermit-iters

The core iterator traits, the tuple batch every structure is built from, and the borrowed view a build reads. A leaf crate: keep it free of internal dependencies. The traits and types are described in `ARCHITECTURE.md` ("Iterator Traits", "Tuple batches"); this file holds the rules.

## Rules

- **Keep the three iterator families separate.** `HashTrieIterator` is a parallel family, not a `TrieIterator` subtrait, and `KeyedIterable` is a third: `LinearIterator::seek` is least-upper-bound and needs sorted data, while hash navigation and `probe` are exact-match, so the contracts cannot merge (rationale in `src/hash_trie.rs`, citing the SIGMOD 2020 paper). The fork propagates up the whole stack (algorithm, join entry point, test suites, bench cell), which leaves exactly four valid (structure, algorithm) pairs.
- **`KeyedIterable` lends, in source order, and never allocates.** `probe(key)` lends the rows whose first `key_len()` values equal `key`; `scan` lends every row. `key_len()` is the header's `levels()`, which `kermit::db::prepare` sets under `TrieLevels::ProbeKeys`. It has no `open` / `up`, no per-level hash and no order.
- **`Tuples` is one arity, row-major, with an explicit row count**, so a nullary batch keeps its count; at most `u32::MAX` rows, each addressed by a 4-byte `RowId`. `From<Vec<Vec<usize>>>` panics on mixed arity.
- **`ChainLinks` links are `AtomicU32`, accessed `Relaxed`, and each link has exactly one writer**, in the parallel builds too. The atomics exist only so a lazy HashTrie can re-thread a child's rows inside `HashTrieIter::open` through `&self`; a second writer, or a read that relies on ordering between links, is a race no test reliably catches. No `unsafe` is involved; keep it that way.
- **`LeafRows` is read by walking, never by index** (`len`, `iter()`, `ids()`, an iterator, or a `LeafCursor`'s `first` / `advance` / `row_at`): `row(i)` would be O(i) on a linked chain, so do not add random access. Its rows borrow the tuple buffer, not the view, which is why the leaf product allocates nothing. It has two forms: linked (a trie's chain, its head and length over the buffer and the links) and listed (a slice of ids, a pruned level's singleton frame).
- **`to_vecs()` (on `Tuples` and `LeafRows`) is for tests and diagnostics** only; a timed path that calls it allocates per row.
- **`Filter` is closed to the two equalities a query can express**: `constants` (`(column, value)`) and `equalities` (`(earlier column, later column)`), both kept sorted so equal filters compare equal; index specs merge on that equality. Its `Display` prints `-` for none, else `col{c}={value}` then `col{a}=col{b}`, which reports and the `index` metadata lines show.
- **A `TupleView` with no output columns is legal**: its `count()` is an all-constant atom's multiplicity. `count()` is free when unfiltered.
- **Every build reads a view and copies its matching rows exactly once**, through `materialize()` (source order, exact capacity), `materialize_sorted()` / `gather_sorted(rows)` (sorted, one copy at every arity), or `matches` / `write` row by row. No build allocates per input row: `kermit/tests/tuple_allocation.rs` pins it.

## Tests

This crate unit-tests `TupleView`: filters, equalities, projection, permutation, views with no columns, exact `materialize` capacity, and morsel row ranges. A change to a view method adds its case there.
