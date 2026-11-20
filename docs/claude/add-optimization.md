# Adding an optimization to a data structure or algorithm

Follow this when you add a Layout, Config or BuildMode to a structure or algorithm. The full standard is [`docs/specs/optimization-standard.md`](../specs/optimization-standard.md); this is its short version.

Optimizations fall into one of three categories — Layout, Config, or BuildMode.
Each has a prescribed Rust shape, CLI surface, bench-axis namespace, and test
obligation:

1. Classify the optimization by the shape/value/process rule (see
   [`docs/specs/optimization-standard.md`](../specs/optimization-standard.md)
   § "How to classify"): **Layout** = a shape (which variants, encodings, or
   hash functions exist — zero cost for non-users, by monomorphisation),
   **Config** = a value read on a path the code already takes (replacing a
   constant adds no branch), **BuildMode** = a process yielding the same
   shape. The test is the non-user tax: if a run that leaves the
   optimization off would pay anything for its existence, it is a shape.
2. Define the relevant Rust types implementing `LayoutOption`/`ConfigOption`/
   `BuildMode` from `kermit_iters::optimization`. A Config on a data structure
   also implements `ConfigurableRelation` (`kermit-ds/src/relation.rs`) so the
   value can reach the constructor; `Configured<R, P>`
   (`kermit-ds/src/configured.rs`) lifts it to a type for the test macros. A
   BuildMode on a data structure implements `BuildModeRelation`; `BuiltWith<R, P>`
   lifts it to a type.
3. Extend the DS or algorithm's `HasOptimizationAxes` impl with the new
   axis under the right prefix (`ds_layout_*` / `ds_config_*`). A BuildMode axis
   (`ds_build_mode`) is emitted by the bench family instead
   (`RelationFamily::build_mode_axes`), since the relation is identical under
   every mode.
4. Add CLI surface (`--ds-layout-<dim>` / `--ds-config <flag>=<value>[,...]` /
   `--ds-build <structure>=<mode>,...`). The option groups, their validators, and the
   `with_hash_trie_layout!` / `with_hash_index_layout!` / `with_sorted_trie_layout!`
   product macros live in `kermit/src/options.rs`; `validate_config_choices` /
   `validate_build_choices` reject `--ds-config` / `--ds-build` on structures
   without the axis, and every `--ds-*` flag resolves through `DsChoices::resolve`.
   A new flag needs a `DsFlag` variant, with its row in `DsFlag::structures` (the
   one table of which structure has which flag's axis), which both that check and
   `resolve_sweep` read; the latter rejects a flag that `-a` leaves without a
   cell (`-i all -a leapfrog-triejoin --ds-config …`, #86). `HashHtj` derives its
   report labels from its Layout types (`hasher_of::<H>()` / `pruning_of::<P>()`),
   never from the flags. `--ds-build` is keyed per structure
   (`DsFlag::Build(IndexStructure)`); a new BuildMode consumer adds its key to
   `BuildChoices::STRUCTURES` and a field to `BuildModes`.
5. If the optimization is valid only under another axis's value, declare a prerequisite: see
   `docs/specs/optimization-standard.md` § Dependencies between optimisations, which lists the
   four edits; an optimization that would behave differently under another axis is two
   optimizations.
6. Extend the test suite per the standard (type aliases for Layout, new
   macro invocations for Config/BuildMode); a BuildMode also gets a cell in
   `kermit/tests/tuple_allocation.rs`, which pins that a build allocates
   nothing per input row.
7. Update the DS or algorithm's per-component doc with an "Optimizations"
   subsection.

Deviations from this recipe need explicit justification, per Priorities item 6.
