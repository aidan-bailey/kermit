mod common;

use {
    kermit_algos::{
        BinaryHashJoin, CardinalityOptimiser, CatalogStats, CostBasedOptimiser, HashTriejoin,
        JoinOrdering, JoinQuery, LeapfrogTriejoin, LexicographicOptimiser, Planner, QueryOptimiser,
        QueryPlan, StatisticsLevel,
    },
    kermit_ds::{
        define_build_mode_provider, define_config_provider, BinarySeek, ChildCapacity, ColumnTrie,
        ColumnTrieBuildMode, Configured, EagerExpansion, GallopingSeek, HashIndex, HashTrie,
        HashTrieBuildMode, HashTrieConfig, KeyLevels, LazyExpansion, LinearSeek, LoadFactor,
        NoPruning, RadixBits, RootCapacity, SingletonPruning, Threads, TreeTrie, TreeTrieBuildMode,
    },
    kermit_iters::{FxHashStrategy, SipHashStrategy},
};

// ── Layout aliases: hasher × pruning × expansion ───────────────────────
type HashTrieSip = HashTrie<SipHashStrategy>;
type HashTrieFx = HashTrie<FxHashStrategy>;
type HashTrieSipPruned = HashTrie<SipHashStrategy, SingletonPruning>;
type HashTrieFxPruned = HashTrie<FxHashStrategy, SingletonPruning>;
type HashTrieSipLazy = HashTrie<SipHashStrategy, NoPruning, LazyExpansion>;
type HashTrieFxLazy = HashTrie<FxHashStrategy, NoPruning, LazyExpansion>;
type HashTrieSipPrunedLazy = HashTrie<SipHashStrategy, SingletonPruning, LazyExpansion>;
type HashTrieFxPrunedLazy = HashTrie<FxHashStrategy, SingletonPruning, LazyExpansion>;

// ── Layout aliases: seek strategy (sorted tries) ────────────────────────
type TreeTrieLinear = TreeTrie<LinearSeek>;
type TreeTrieBinary = TreeTrie<BinarySeek>;
type TreeTrieGalloping = TreeTrie<GallopingSeek>;
type ColumnTrieLinear = ColumnTrie<LinearSeek>;
type ColumnTrieBinary = ColumnTrie<BinarySeek>;
type ColumnTrieGalloping = ColumnTrie<GallopingSeek>;

define_multiway_join_test_suite!(TreeTrieLinear, LeapfrogTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(TreeTrieLinear, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(TreeTrieLinear, LeapfrogTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(TreeTrieBinary, LeapfrogTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(TreeTrieBinary, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(TreeTrieBinary, LeapfrogTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(TreeTrieGalloping, LeapfrogTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(TreeTrieGalloping, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(TreeTrieGalloping, LeapfrogTriejoin, CostBasedOptimiser);

define_multiway_join_test_suite!(ColumnTrieLinear, LeapfrogTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(ColumnTrieLinear, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(ColumnTrieLinear, LeapfrogTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(ColumnTrieBinary, LeapfrogTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(ColumnTrieBinary, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(ColumnTrieBinary, LeapfrogTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(
    ColumnTrieGalloping,
    LeapfrogTriejoin,
    LexicographicOptimiser
);
define_multiway_join_test_suite!(ColumnTrieGalloping, LeapfrogTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(ColumnTrieGalloping, LeapfrogTriejoin, CostBasedOptimiser);

define_multiway_join_test_suite!(HashTrieSip, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSip, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSip, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFx, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFx, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFx, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieSipPruned, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipPruned, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipPruned, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxPruned, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxPruned, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxPruned, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazy, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazy, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazy, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazy, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazy, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazy, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedLazy, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedLazy, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedLazy, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedLazy, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedLazy, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedLazy, HashTriejoin, CostBasedOptimiser);

// ── Config axis: load factor ────────────────────────────────────────────
// The default-config invocations above are the `ds_config_load_factor: 0.7`
// baseline; these are the alternate (standard: baseline + ≥1 per flag).
define_config_provider!(HalfFull, HashTrieConfig, HashTrieConfig {
    load_factor: LoadFactor::percent(50).unwrap(),
    ..HashTrieConfig::default()
});

define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    LexicographicOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CardinalityOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CostBasedOptimiser,
    HalfFull
);
// Expansion builds each child under the configured cap too.
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    LexicographicOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CardinalityOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CostBasedOptimiser,
    HalfFull
);

// ── Config axis: root capacity ──────────────────────────────────────────
// The default-config invocations above are the `ds_config_root_capacity:
// "grow"` baseline; these are the alternate (#88). Under `tuples` each
// fixture's root is sized once from its tuple count instead of growing from
// 4 buckets.
define_config_provider!(PresizedRoot, HashTrieConfig, HashTrieConfig {
    root_capacity: RootCapacity::Tuples,
    ..HashTrieConfig::default()
});

define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    LexicographicOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CardinalityOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CostBasedOptimiser,
    PresizedRoot
);
// The root is never lazy, so a lazy trie's presized root holds unexpanded
// children like any other.
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    LexicographicOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CardinalityOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CostBasedOptimiser,
    PresizedRoot
);

// ── Config axis: child capacity ─────────────────────────────────────────
// The default-config invocations above are the `ds_config_child_capacity:
// "grow"` baseline; these are the alternate (#107). Under `tuples` every
// child is sized once from its list, as Algorithm 2's line 3 sizes it.
define_config_provider!(SizedChildren, HashTrieConfig, HashTrieConfig {
    child_capacity: ChildCapacity::Tuples,
    ..HashTrieConfig::default()
});

define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    LexicographicOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CardinalityOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieFx,
    HashTriejoin,
    CostBasedOptimiser,
    SizedChildren
);
// Expansion sizes each child from its pending list, so a lazy trie's children
// are sized too.
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    LexicographicOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CardinalityOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipLazy,
    HashTriejoin,
    CostBasedOptimiser,
    SizedChildren
);

// ── BuildMode axis: ColumnTrie's build ──────────────────────────────────
// The plain ColumnTrie invocations above build with the default (`bulk`);
// these run the alternate. Every mode must build the same trie (issue #84).
define_build_mode_provider!(
    Incremental,
    ColumnTrieBuildMode,
    ColumnTrieBuildMode::Incremental
);

define_multiway_join_test_suite_for_build_mode!(
    ColumnTrie,
    LeapfrogTriejoin,
    LexicographicOptimiser,
    Incremental
);
define_multiway_join_test_suite_for_build_mode!(
    ColumnTrie,
    LeapfrogTriejoin,
    CardinalityOptimiser,
    Incremental
);
define_multiway_join_test_suite_for_build_mode!(
    ColumnTrie,
    LeapfrogTriejoin,
    CostBasedOptimiser,
    Incremental
);

// ── BuildMode axis: TreeTrie's parallel build ───────────────────────────
// The plain TreeTrie invocations above build serially; these build on two
// threads. Every mode must build the same trie (issue #94).
define_build_mode_provider!(
    Parallel2,
    TreeTrieBuildMode,
    TreeTrieBuildMode::Parallel(Threads::new(2).expect("2 is not zero"))
);

define_multiway_join_test_suite_for_build_mode!(
    TreeTrie,
    LeapfrogTriejoin,
    LexicographicOptimiser,
    Parallel2
);
define_multiway_join_test_suite_for_build_mode!(
    TreeTrie,
    LeapfrogTriejoin,
    CardinalityOptimiser,
    Parallel2
);
define_multiway_join_test_suite_for_build_mode!(
    TreeTrie,
    LeapfrogTriejoin,
    CostBasedOptimiser,
    Parallel2
);

// ── BuildMode axis: HashTrie's build ────────────────────────────────────
// The plain HashTrie invocations above build `bulk` (Algorithm 2, the
// default); these run the radix build, which must build an equivalent trie
// (issue #91): the same contents, its rows stored in partition order
// (#101). Two bits make four partitions, so the 3–5 tuple fixtures spread
// over several partitions with several keys in each. Sip/off/eager,
// Fx/on/eager and Sip/on/lazy cover both hashers, both pruning policies and
// both expansion policies, each under every optimiser.
define_build_mode_provider!(
    Radix2,
    HashTrieBuildMode,
    HashTrieBuildMode::Radix(RadixBits::new(2).unwrap())
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    LexicographicOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CardinalityOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CostBasedOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    LexicographicOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CardinalityOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CostBasedOptimiser,
    Radix2
);

// ── BuildMode axis: HashTrie's per-tuple build ──────────────────────────
// The plain HashTrie invocations above build `bulk` (Algorithm 2, the
// default); these run `incremental`, the build before #107, which builds
// the identical trie. The same three Layouts as the radix rows.
// ColumnTrie's provider is `Incremental`, so this one is `HashIncremental`.
// `incremental` requires `child-capacity=grow` (it cannot size a child before
// its list is known), so it runs under the default config only.
define_build_mode_provider!(
    HashIncremental,
    HashTrieBuildMode,
    HashTrieBuildMode::Incremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    LexicographicOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CardinalityOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CostBasedOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    LexicographicOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CardinalityOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CostBasedOptimiser,
    HashIncremental
);

// ── BuildMode axis: HashTrie's parallel build ───────────────────────────
// These build on two threads, in eight partitions, copying the rows into
// partition order (#101); the trie holds the bulk trie's contents (issue
// #94). The same three Layouts as the radix rows above (Sip/off/eager,
// Fx/on/eager, Sip/on/lazy), under every optimiser. TreeTrie's provider is
// `Parallel2`, so this one is `HashParallel2`.
define_build_mode_provider!(
    HashParallel2,
    HashTrieBuildMode,
    HashTrieBuildMode::Parallel(Threads::new(2).expect("2 is not zero"))
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    LexicographicOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CardinalityOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSip,
    HashTriejoin,
    CostBasedOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    LexicographicOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CardinalityOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPruned,
    HashTriejoin,
    CostBasedOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    LexicographicOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CardinalityOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CostBasedOptimiser,
    HashParallel2
);

// ── BuildMode × Config: the presized build ──────────────────────────────
// `presized:2` requires root-capacity=tuples (#88, `PresizedRoot` above),
// so it is stacked on the presized aliases only: the presized build (#94;
// regions and a tail are kermit's, the hash partitioning is §3.3.2's), which
// builds an equivalent trie (Amendment 2). The same
// three Layouts, under every optimiser. This is the stacked cell the
// standard's prerequisite rule asks for.
define_build_mode_provider!(
    HashPresized2,
    HashTrieBuildMode,
    HashTrieBuildMode::Presized(Threads::new(2).expect("2 is not zero"))
);
type HashTrieSipPresized = Configured<HashTrieSip, PresizedRoot>;
type HashTrieFxPrunedPresized = Configured<HashTrieFxPruned, PresizedRoot>;
type HashTrieSipPrunedLazyPresized = Configured<HashTrieSipPrunedLazy, PresizedRoot>;
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPresized,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPresized,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPresized,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPrunedPresized,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPrunedPresized,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieFxPrunedPresized,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPresized,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPresized,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPresized,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);

// ── BuildMode × Config: sized children under every partitioned build ────
// Under `child-capacity=tuples` (#107) the partitioned builds size every
// child as `bulk` does (at build time in the radix row, at expansion in the
// two lazy rows). The last three are the closest-to-paper configuration:
// root and children sized at a load factor of 0.8, pruned and lazy, under
// `presized:2`. `presized:N` requires `root-capacity=tuples`, so only the
// paper cell (`PaperSizing`) stacks it.
define_config_provider!(PaperSizing, HashTrieConfig, HashTrieConfig {
    load_factor: LoadFactor::percent(80).unwrap(),
    root_capacity: RootCapacity::Tuples,
    child_capacity: ChildCapacity::Tuples,
});
type HashTrieSipSizedChildren = Configured<HashTrieSip, SizedChildren>;
type HashTrieSipLazySizedChildren = Configured<HashTrieSipLazy, SizedChildren>;
type HashTrieSipPrunedLazyPaper = Configured<HashTrieSipPrunedLazy, PaperSizing>;
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipSizedChildren,
    HashTriejoin,
    LexicographicOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipSizedChildren,
    HashTriejoin,
    CardinalityOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipSizedChildren,
    HashTriejoin,
    CostBasedOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipLazySizedChildren,
    HashTriejoin,
    LexicographicOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipLazySizedChildren,
    HashTriejoin,
    CardinalityOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipLazySizedChildren,
    HashTriejoin,
    CostBasedOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPaper,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPaper,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyPaper,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);
// The paper sizing under the default `bulk` build, on the pruned lazy trie.
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    LexicographicOptimiser,
    PaperSizing
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CardinalityOptimiser,
    PaperSizing
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazy,
    HashTriejoin,
    CostBasedOptimiser,
    PaperSizing
);

// ── Layout: join-key levels (#116) ───────────────────────────────────────
// The eight Layout cells again under `--ds-layout-levels keys`: a HashTrie
// index has levels only up to its last join-key column, and its payload
// stays in the leaf rows, bound by Hash Triejoin's leaf product. Then one
// `Keys` alias per Config and BuildMode group above, as lazy expansion
// joined them: Sip in the three config groups, the pruned lazy Sip trie in
// the rest, and the closest-to-paper stack with `keys` added last.
type HashTrieSipKeys = HashTrie<SipHashStrategy, NoPruning, EagerExpansion, KeyLevels>;
type HashTrieFxKeys = HashTrie<FxHashStrategy, NoPruning, EagerExpansion, KeyLevels>;
type HashTrieSipPrunedKeys = HashTrie<SipHashStrategy, SingletonPruning, EagerExpansion, KeyLevels>;
type HashTrieFxPrunedKeys = HashTrie<FxHashStrategy, SingletonPruning, EagerExpansion, KeyLevels>;
type HashTrieSipLazyKeys = HashTrie<SipHashStrategy, NoPruning, LazyExpansion, KeyLevels>;
type HashTrieFxLazyKeys = HashTrie<FxHashStrategy, NoPruning, LazyExpansion, KeyLevels>;
type HashTrieSipPrunedLazyKeys =
    HashTrie<SipHashStrategy, SingletonPruning, LazyExpansion, KeyLevels>;
type HashTrieFxPrunedLazyKeys =
    HashTrie<FxHashStrategy, SingletonPruning, LazyExpansion, KeyLevels>;
type HashTrieSipPrunedLazyKeysPresized = Configured<HashTrieSipPrunedLazyKeys, PresizedRoot>;
type HashTrieSipPrunedLazyKeysPaper = Configured<HashTrieSipPrunedLazyKeys, PaperSizing>;
define_multiway_join_test_suite!(HashTrieSipKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipPrunedKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazyKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazyKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieSipLazyKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazyKeys, HashTriejoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazyKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxLazyKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser
);
define_multiway_join_test_suite!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CardinalityOptimiser
);
define_multiway_join_test_suite!(HashTrieSipPrunedLazyKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite!(
    HashTrieFxPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser
);
define_multiway_join_test_suite!(HashTrieFxPrunedLazyKeys, HashTriejoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashTrieFxPrunedLazyKeys, HashTriejoin, CostBasedOptimiser);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    LexicographicOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CardinalityOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CostBasedOptimiser,
    HalfFull
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    LexicographicOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CardinalityOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CostBasedOptimiser,
    PresizedRoot
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    LexicographicOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CardinalityOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipKeys,
    HashTriejoin,
    CostBasedOptimiser,
    SizedChildren
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser,
    PaperSizing
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CardinalityOptimiser,
    PaperSizing
);
define_multiway_join_test_suite_with_config!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CostBasedOptimiser,
    PaperSizing
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CardinalityOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CostBasedOptimiser,
    Radix2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CardinalityOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CostBasedOptimiser,
    HashIncremental
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    LexicographicOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CardinalityOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeys,
    HashTriejoin,
    CostBasedOptimiser,
    HashParallel2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPresized,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPresized,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPresized,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPaper,
    HashTriejoin,
    LexicographicOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPaper,
    HashTriejoin,
    CardinalityOptimiser,
    HashPresized2
);
define_multiway_join_test_suite_for_build_mode!(
    HashTrieSipPrunedLazyKeysPaper,
    HashTriejoin,
    CostBasedOptimiser,
    HashPresized2
);

// ── The keyed family: HashIndex under BinaryHashJoin ────────────────────
// The third iterator family, planned under `ProbeKeys`: the executed body is
// in join order and each index is keyed on the variables the atoms before it
// bind. It has no Layout beyond the hasher, no Config and no BuildMode, so
// the cells are the two hashers under every optimiser. Every variable order
// is covered separately by `all_orders.rs`. `CostBasedOptimiser` pairs the
// search's join order with its variable plan, the others the derived rule; the
// two test-only optimisers below pair each variable plan with the other join
// order, so every one of the four hash-index combinations of (variable plan,
// join order) runs the 16 patterns.
type HashIndexSip = HashIndex<SipHashStrategy>;
type HashIndexFx = HashIndex<FxHashStrategy>;
define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, CostBasedOptimiser);
define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, LexicographicOptimiser);
define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, CardinalityOptimiser);
define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, CostBasedOptimiser);

/// Plans like [`CostBasedOptimiser`] but keeps the derived join order: the
/// search's variable plan with the old join order.
#[derive(Default)]
struct CostBasedDerivedJoins;

impl QueryOptimiser for CostBasedDerivedJoins {
    fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
        CostBasedOptimiser::default().plan(query, stats)
    }

    fn required_statistics(&self) -> StatisticsLevel { StatisticsLevel::ColumnDistinct }

    fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::Derived }
}

/// Plans like [`LexicographicOptimiser`] but pairs the search's join order:
/// the old variable plan with the search's join order. It leaves
/// `required_statistics` at the default, so the planner's `ColumnDistinct`
/// can only come from the join order.
#[derive(Default)]
struct LexicographicCostBasedJoins;

impl QueryOptimiser for LexicographicCostBasedJoins {
    fn plan(&self, query: &JoinQuery, stats: &CatalogStats) -> QueryPlan {
        LexicographicOptimiser.plan(query, stats)
    }

    fn default_join_ordering(&self) -> JoinOrdering { JoinOrdering::CostBased }
}

define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, CostBasedDerivedJoins);
define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, CostBasedDerivedJoins);
define_multiway_join_test_suite!(HashIndexSip, BinaryHashJoin, LexicographicCostBasedJoins);
define_multiway_join_test_suite!(HashIndexFx, BinaryHashJoin, LexicographicCostBasedJoins);

#[test]
fn the_test_only_optimisers_pair_as_named() {
    assert_eq!(
        CostBasedDerivedJoins.default_join_ordering(),
        JoinOrdering::Derived
    );
    assert_eq!(
        LexicographicCostBasedJoins.default_join_ordering(),
        JoinOrdering::CostBased
    );
    assert_eq!(
        Planner::new(Box::new(CostBasedDerivedJoins)).required_statistics(),
        StatisticsLevel::ColumnDistinct
    );
    assert_eq!(
        Planner::new(Box::new(LexicographicCostBasedJoins)).required_statistics(),
        StatisticsLevel::ColumnDistinct
    );
    assert_eq!(
        Planner::new(Box::new(LexicographicOptimiser)).required_statistics(),
        StatisticsLevel::TupleCounts
    );
}
