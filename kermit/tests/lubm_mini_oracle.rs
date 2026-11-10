//! Java-free miniature LUBM oracle: the 14 real LUBM queries over a
//! hand-built Univ-Bench ABox (57 triples) with hand-counted answers.
//!
//! `lubm_cardinalities.rs` checks the paper's LUBM(1, 0) counts but needs the
//! vendored jar and `java`, so it skips on CI. This test runs the same
//! post-driver path — Univ-Bench entailment, partition, translate, emit
//! (`kermit_rdf::lubm::pipeline::process_artifacts`) into a cache directory,
//! with the hand counts as each query's `expected` — on the committed
//! `tests/fixtures/lubm-mini/abox.nt`, with no external tool. The shared hook
//! (`common/generated.rs`) then runs `bench probe -i all -a all` over it under
//! every optimiser, so the 14 queries run on all four cells; the sorted tries'
//! three seek strategies and the `KeyLevels` HashTrie cells, which the hook's
//! default Layouts do not reach, are joined in-process. It lives in the
//! `kermit` crate for the same reason as `lubm_cardinalities.rs`: only the
//! binary depends on both `kermit-rdf` and the join engine.
//!
//! # Derivation
//!
//! Counts follow the rule set `kermit_rdf::lubm::entailment` implements and
//! were derived by hand from the ABox. Every query projects all of its
//! variables, so a count is the number of distinct bindings. *Raw* is the
//! count over the ABox with no entailment; only q1 and q14 cannot differ,
//! because no rule derives `GraduateStudent` or `UndergraduateStudent`.
//! *Rules* lists the rule families the answers need — subClassOf (SC),
//! subPropertyOf (SP), inverseOf (INV), `subOrganizationOf` transitivity
//! (TR), `Chair` realisation (RE) — so dropping one family from the
//! entailment fails exactly the rows naming it. The file has 58 lines, 57
//! distinct triples (one type assertion is repeated, as UBA does); entailment
//! adds 51 (108 in total).
//!
//! | query | expected | raw | rules           |
//! |-------|---------:|----:|-----------------|
//! | q1    |        1 |   1 | —               |
//! | q2    |        1 |   0 | TR              |
//! | q3    |        2 |   1 | SC              |
//! | q4    |        2 |   0 | SC, SP, RE      |
//! | q5    |        5 |   0 | SC, SP, RE      |
//! | q6    |        3 |   0 | SC              |
//! | q7    |        3 |   0 | SC              |
//! | q8    |        2 |   0 | SC, TR          |
//! | q9    |        3 |   0 | SC              |
//! | q10   |        2 |   0 | SC              |
//! | q11   |        1 |   0 | TR              |
//! | q12   |        1 |   0 | SP, TR, RE      |
//! | q13   |        4 |   0 | SC, SP, INV, RE |
//! | q14   |        1 |   1 | —               |
//!
//! The answers, with each individual abbreviated to the distinguishing part
//! of its IRI (`http://www.University0.edu` is University0). Individuals of
//! University1 are prefixed `U1/`:
//!
//! - **q1** GraduateStudent0: asserted type and `takesCourse GraduateCourse0`.
//! - **q2** (GraduateStudent0, University0, Department0): Department0 is a
//!   sub-organisation of University0 only through College0 (TR).
//! - **q3** Publication0 (asserted `Publication`) and Publication1
//!   (`JournalArticle ⊑ Article ⊑ Publication`).
//! - **q4** FullProfessor0, which has no asserted type: `Chair` by RE, then
//!   `Professor`; `worksFor Department0` from `headOf`. AssociateProfessor0:
//!   `AssociateProfessor ⊑ Professor`. AssistantProfessor0 is a `Professor`
//!   working for Department0 but has no name, email or telephone.
//! - **q5** Members of Department0: GraduateStudent0 and UndergraduateStudent0
//!   (asserted); AssociateProfessor0 and AssistantProfessor0 (from `worksFor`
//!   by SP); FullProfessor0 (from `headOf`, by SP twice). All five are `Person`
//!   by SC (FullProfessor0 only after RE).
//! - **q6** GraduateStudent0, UndergraduateStudent0, U1/GraduateStudent0: each
//!   a `Student` by SC.
//! - **q7** (GraduateStudent0, GraduateCourse0), (UndergraduateStudent0,
//!   Course0), (UndergraduateStudent0, GraduateCourse0): AssociateProfessor0
//!   teaches both courses; `GraduateCourse ⊑ Course`.
//! - **q8** GraduateStudent0 and UndergraduateStudent0, each with Department0
//!   and their one email; Department0 reaches University0 by TR.
//! - **q9** The three q7 pairs, each with advisor AssociateProfessor0
//!   (`AssociateProfessor ⊑ Professor ⊑ Faculty`).
//! - **q10** GraduateStudent0, UndergraduateStudent0: both take
//!   GraduateCourse0.
//! - **q11** ResearchGroup0: two TR hops, via Department0 and College0.
//! - **q12** (FullProfessor0, Department0): `Chair` by RE, `worksFor` from
//!   `headOf` by SP, and Department0 under University0 by TR.
//! - **q13** FullProfessor0, AssociateProfessor0, GraduateStudent0: each has a
//!   doctoral, masters or undergraduate degree from University0, which SP lifts
//!   to `degreeFrom` and INV turns into `hasAlumnus`. AssistantProfessor0: an
//!   asserted `hasAlumnus`, which also keeps the relation present when SP or
//!   INV is dropped. All four are `Person` by SC (FullProfessor0 only after
//!   RE).
//! - **q14** UndergraduateStudent0: asserted type.
//!
//! # Distractors
//!
//! Every non-class constant in the queries excludes at least one would-be
//! answer, so a constant the pipeline or the engine fails to enforce changes a
//! count. Each entry gives the counts with that constant widened to an unbound
//! variable (kermit counts every binding, the widened variable included) and
//! the triples it excludes:
//!
//! - GraduateCourse0 (q1 → 2, q10 → 4): U1/GraduateStudent0 takes U1/Course0.
//! - AssistantProfessor0 (q3 → 3): AssociateProfessor0 wrote
//!   AssociateProfessor0/Publication0.
//! - Department0 (q4 → 3, q5 → 7): U1/FullProfessor0 heads, and
//!   U1/GraduateStudent0 belongs to, U1/Department0.
//! - AssociateProfessor0 (q7 → 4): U1/FullProfessor0 teaches U1/Course0.
//! - University0 (q8 → 5, q11 → 5, q12 → 3, q13 → 5): U1/Department0 and its
//!   research group sit under University1, whose alumnus is U1/FullProfessor0.
//!
//! A complete OWL reasoner over the published `univ-bench.owl` reaches some of
//! these memberships by extra routes (`emailAddress` has domain `Person`,
//! `teacherOf` has range `Course`, …) but yields the same 14 counts on this
//! ABox, so the oracle does not depend on where kermit's hardcoded rule set
//! stops.

mod common;

use {
    clap::ValueEnum,
    common::{
        generated::{assert_every_cell_answers_expected, bench_dir},
        utils::{catalog_of, join_under_planner, load_parquet_inputs, JoinEntry},
    },
    kermit_algos::{BinaryHashJoin, HashTriejoin, JoinQuery, LeapfrogTriejoin, Optimiser, Planner},
    kermit_bench::BenchmarkDefinition,
    kermit_ds::{
        BinarySeek, Cardinality, ColumnTrie, EagerExpansion, GallopingSeek, HashIndex, HashTrie,
        KeyLevels, LazyExpansion, LinearSeek, NoPruning, Relation, SingletonPruning, TreeTrie,
    },
    kermit_iters::SipHashStrategy,
    kermit_rdf::{
        generator::{MetaHeader, META_SCHEMA_VERSION},
        lubm::{
            driver::{LubmDriverInputs, LubmRawArtifacts, DEFAULT_ONTOLOGY_IRI},
            pipeline::{process_artifacts, LubmMeta, LubmPipelineInputs, LubmQuerySpec},
            queries::lubm_query_specs,
            sandbox::LubmStagingDir,
        },
    },
    std::{
        collections::HashMap,
        fs,
        path::{Path, PathBuf},
    },
};

/// HashTrie cells (#116): the default trie, and two under join-key levels,
/// one with pruning and lazy expansion, so real data, with its long chains and
/// deep pruning, reaches the leaf product's payload binding.
type HashTrieSipKeys = HashTrie<SipHashStrategy, NoPruning, EagerExpansion, KeyLevels>;
type HashTrieSipPrunedLazyKeys =
    HashTrie<SipHashStrategy, SingletonPruning, LazyExpansion, KeyLevels>;

/// Hand-counted cardinalities; see the module doc for each derivation.
const EXPECTED: &[(&str, u64)] = &[
    ("q1", 1),
    ("q2", 1),
    ("q3", 2),
    ("q4", 2),
    ("q5", 5),
    ("q6", 3),
    ("q7", 3),
    ("q8", 2),
    ("q9", 3),
    ("q10", 2),
    ("q11", 1),
    ("q12", 1),
    ("q13", 4),
    ("q14", 1),
];

/// The benchmark name every generation here uses, so a cache directory is
/// `<cache_home>/kermit/benchmarks/lubm-mini` (`bench_dir`).
const BENCH_NAME: &str = "lubm-mini";

fn abox_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lubm-mini/abox.nt")
}

/// Runs the post-driver LUBM pipeline over the committed mini ABox into a
/// fresh temp dir, returning the dir and the `meta.json` it recorded.
fn generate_mini(specs: &[LubmQuerySpec]) -> (tempfile::TempDir, LubmMeta) {
    let out = tempfile::tempdir().expect("create temp dir");
    let meta = generate_mini_into(specs, out.path());
    (out, meta)
}

/// As [`generate_mini`], into `out_dir` (created if missing), so a test can
/// generate into a cache directory the shared hook reads.
fn generate_mini_into(specs: &[LubmQuerySpec], out_dir: &Path) -> LubmMeta {
    // Stand in for the driver: put the ABox where the jar's gunzipped output
    // would be. No jar runs, but `LubmMeta` records the jar's SHA-256, so
    // point `jar_path` at a placeholder file.
    let stage = LubmStagingDir::create().expect("create staging dir");
    let data_nt = stage.ntriples_output_path();
    fs::copy(abox_path(), &data_nt).expect("stage the ABox");
    let jar_placeholder = stage.root().join("no-jar-was-run");
    fs::write(&jar_placeholder, b"").expect("write jar placeholder");

    let inputs = LubmPipelineInputs {
        driver: LubmDriverInputs {
            jar_path: &jar_placeholder,
            scale: 1,
            seed: 0,
            start_index: 0,
            threads: 1,
            ontology_iri: DEFAULT_ONTOLOGY_IRI,
        },
        out_dir,
        bench_name: BENCH_NAME,
        tag: "mini-oracle",
        queries: specs,
        spec_hash: None,
    };
    let raw = LubmRawArtifacts {
        data_nt,
        scale: 1,
        seed: 0,
        start_index: 0,
        ontology_iri: DEFAULT_ONTOLOGY_IRI.to_string(),
        stage,
    };
    process_artifacts(&inputs, &raw).expect("mini LUBM pipeline must succeed")
}

/// Parses the `benchmark.yml` a generation emitted into `dir`.
fn emitted_benchmark(dir: &Path) -> BenchmarkDefinition {
    let yaml =
        fs::read_to_string(dir.join("benchmark.yml")).expect("emitted benchmark.yml missing");
    serde_yaml::from_str(&yaml).expect("benchmark.yml malformed")
}

/// Loads the generated relations flat into a catalog gathered at what
/// `planner` reads, joins every query as `R` (each builds the indexes its
/// plan reads), and returns one line per query whose result count differs
/// from the hand-counted cardinality. `label` names the optimiser in each
/// line.
fn cardinality_mismatches<R: Relation + Cardinality, JA: JoinEntry<R>>(
    bench: &BenchmarkDefinition, dir: &Path, planner: &Planner, label: &str,
    expected: &HashMap<&str, u64>,
) -> Vec<String> {
    let inputs = load_parquet_inputs(dir, bench.relations.iter().map(|r| r.name.as_str()));
    let catalog = catalog_of(&inputs, planner.required_statistics());

    let mut mismatches = Vec::new();
    for q in &bench.queries {
        let want = expected[q.name.as_str()];
        let parsed: JoinQuery = q.query.parse().expect("datalog parse failure");
        let (rows, _) = join_under_planner::<R, JA>(&catalog, parsed, planner)
            .unwrap_or_else(|e| panic!("query {}: {e}", q.name));
        let got = rows.len() as u64;
        if got != want {
            mismatches.push(format!(
                "  [{label} / {}] {}: got {got}, expected {want}\n    query: {}",
                std::any::type_name::<R>(),
                q.name,
                q.query
            ));
        }
    }
    mismatches
}

#[test]
fn mini_lubm_abox_query_cardinalities_match_hand_derivation() {
    // The hand counts travel in the emitted `benchmark.yml` as each query's
    // `expected`, which the shared hook then verifies on every cell.
    let specs: Vec<LubmQuerySpec> = lubm_query_specs(false)
        .into_iter()
        .map(|spec| LubmQuerySpec {
            expected_cardinality: EXPECTED
                .iter()
                .find(|(name, _)| *name == spec.name)
                .map(|&(_, count)| count),
            ..spec
        })
        .collect();
    let expected: HashMap<&str, u64> = EXPECTED.iter().copied().collect();
    let spec_names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
    let expected_names: Vec<&str> = EXPECTED.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        spec_names, expected_names,
        "every LUBM query needs a hand-counted cardinality"
    );

    let cache = tempfile::tempdir().expect("create the cache home");
    let out = bench_dir(cache.path(), BENCH_NAME);
    let meta = generate_mini_into(&specs, &out);
    let bench = emitted_benchmark(&out);
    assert_eq!(bench.queries.len(), EXPECTED.len());
    for q in &bench.queries {
        assert_eq!(
            q.expected,
            Some(expected[q.name.as_str()]),
            "{}: the emitted `expected` is not the hand count",
            q.name
        );
    }

    // All 14 queries on every cell the binary sweeps, under every optimiser:
    // `bench probe -i all -a all`, which stops at the first count that differs
    // from its `expected`.
    assert_every_cell_answers_expected(cache.path(), BENCH_NAME);

    // The plan an optimiser picks changes the join's descent order, never its
    // answer. Iterating the CLI enum covers every optimiser, including ones
    // added later, with no edit here. The hook runs default Layouts only, so
    // the Layouts it cannot reach are joined in-process.
    let optimisers = Optimiser::value_variants();
    let mut mismatches: Vec<String> = Vec::new();
    for &optimiser in optimisers {
        let planner = Planner::new(optimiser.instantiate());
        let label = optimiser.axis_value().to_string();
        // Every seek strategy must give every answer on both sorted
        // tries: the strategy changes how far a seek looks, never where
        // it lands (issue #80).
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<LinearSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<BinarySeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            TreeTrie<GallopingSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<LinearSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<BinarySeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            ColumnTrie<GallopingSeek>,
            LeapfrogTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<
            HashTrie<SipHashStrategy>,
            HashTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        mismatches.extend(cardinality_mismatches::<HashTrieSipKeys, HashTriejoin>(
            &bench, &out, &planner, &label, &expected,
        ));
        mismatches.extend(cardinality_mismatches::<
            HashTrieSipPrunedLazyKeys,
            HashTriejoin,
        >(&bench, &out, &planner, &label, &expected));
        // The keyed family: the binary join over `HashIndex`, which keeps
        // duplicates like `HashTrie`, so its counts are the same.
        mismatches.extend(cardinality_mismatches::<
            HashIndex<SipHashStrategy>,
            BinaryHashJoin,
        >(&bench, &out, &planner, &label, &expected));
    }
    assert!(
        mismatches.is_empty(),
        "mini LUBM cardinality mismatches ({} across {} queries x {} optimisers x (2 sorted tries \
         x 3 seek strategies + 3 HashTrie cells + 1 HashIndex cell)):\n{}",
        mismatches.len(),
        bench.queries.len(),
        optimisers.len(),
        mismatches.join("\n"),
    );

    // 58 input lines, 57 of them distinct; `derived_triple_count` must count
    // against the distinct triples.
    assert_eq!(meta.triple_count_pre_entailment, 58);
    assert_eq!(meta.derived_triple_count, 51);
    assert_eq!(meta.triple_count_post_entailment, 108);
}

/// Every file a generation writes whose bytes depend only on the input: the
/// entailed N-Triples partition reads, the dictionary, and each relation.
/// `benchmark.yml` (its relation URLs name the output dir) and `meta.json`
/// (a timestamp) are compared separately or not at all.
fn encoded_artifacts(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read output dir")
        .map(|e| PathBuf::from(e.expect("dir entry").file_name()))
        .filter(|f| f.extension().is_some_and(|ext| ext == "parquet"))
        .collect();
    files.sort();
    files.push(PathBuf::from("raw/data.entailed.nt"));
    files
}

/// Issue #74: one ABox must encode identically on every generation — the
/// same dictionary ids, relation row order and query constants — or a LUBM
/// timing cannot be reproduced from its spec. Entailment once wrote its
/// closure in per-run hash order, which partition turned into a per-run
/// encoding; this also pins partition and translation as deterministic.
#[test]
fn mini_lubm_generation_is_byte_reproducible() {
    let specs = lubm_query_specs(false);
    let (first, first_meta) = generate_mini(&specs);
    let (second, second_meta) = generate_mini(&specs);

    let files = encoded_artifacts(first.path());
    assert_eq!(files, encoded_artifacts(second.path()));
    for file in &files {
        let a = fs::read(first.path().join(file)).expect("read first generation");
        let b = fs::read(second.path().join(file)).expect("read second generation");
        assert!(a == b, "{} differs between two generations", file.display());
    }

    let queries = |dir: &Path| -> Vec<(String, String)> {
        emitted_benchmark(dir)
            .queries
            .into_iter()
            .map(|q| (q.name, q.query))
            .collect()
    };
    assert_eq!(queries(first.path()), queries(second.path()));

    // `meta.json` records the two hashes that pin an encoding, so two caches
    // can be compared without regenerating either.
    assert_eq!(
        first_meta.partition_input_sha256,
        second_meta.partition_input_sha256
    );
    assert_eq!(first_meta.dict_sha256, second_meta.dict_sha256);
}

/// The mini ABox's encoding hashes: of the entailed N-Triples file, and of the
/// dictionary's decoded rows ([`dict_contents_sha256`]). Equal to what the
/// pipeline wrote before #75 changed only the emitted variable names (checked
/// by restoring the uppercase mapping), so they pin that the bump left the
/// encoding alone.
///
/// The dictionary is pinned by its rows, not by `meta.json`'s `dict_sha256`:
/// that hashes the file's bytes, which change with the `parquet` release that
/// writes them (the footer records `created_by`). 59.3.1 changed them while
/// the rows stayed the same, so a pin on the file failed on every fresh lock.
const MINI_PARTITION_INPUT_SHA256: &str =
    "2d647306eb390b0187e7dbaac3acb6f980b56d2c152b4479e43a33e2af2fa650";
const MINI_DICT_CONTENTS_SHA256: &str =
    "eae479cd15f1c06b25b62fac0ad370939b0b07a63893e808b1c56362cc378e65";

/// SHA-256 of `<out_dir>/dict.parquet`'s rows, one `<id>\t<value>\n` line
/// each, in file order.
fn dict_contents_sha256(out_dir: &Path) -> String {
    use {
        arrow::{array::AsArray, datatypes::Int64Type},
        kermit_rdf::parquet::{DICT_ID_COL, DICT_VALUE_COL},
        parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder,
        sha2::{Digest, Sha256},
        std::fmt::Write as _,
    };

    let file = fs::File::open(out_dir.join("dict.parquet")).expect("open dict.parquet");
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .expect("read dict.parquet's footer")
        .build()
        .expect("build a dict.parquet reader");
    let mut hasher = Sha256::new();
    for batch in reader {
        let batch = batch.expect("read a dict.parquet batch");
        let ids = batch
            .column_by_name(DICT_ID_COL)
            .expect("dict.parquet has an id column")
            .as_primitive::<Int64Type>();
        let values = batch
            .column_by_name(DICT_VALUE_COL)
            .expect("dict.parquet has a value column")
            .as_string::<i32>();
        for row in 0..batch.num_rows() {
            hasher.update(format!("{}\t{}\n", ids.value(row), values.value(row)).as_bytes());
        }
    }
    hasher
        .finalize()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Issue #75 bumped the meta schema to 4 with a floor for every generator,
/// because emitted query text changed under a fixed spec. A cache from
/// before the bump is outdated, and regenerating it — what `bench run
/// --force` does: wipe the directory, rerun the pipeline — reproduces the
/// same encoding at the new schema: same entailed input, same dictionary.
#[test]
fn regenerating_a_cache_from_before_the_variable_mapping_keeps_its_encoding() {
    let specs = lubm_query_specs(false);
    let (old, old_meta) = generate_mini(&specs);
    assert_eq!(old_meta.partition_input_sha256, MINI_PARTITION_INPUT_SHA256);
    assert_eq!(dict_contents_sha256(old.path()), MINI_DICT_CONTENTS_SHA256);

    // Mark the cache as written at schema 3, before #75.
    let meta_path = old.path().join("meta.json");
    let mut meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&meta_path).unwrap()).unwrap();
    meta["schema_version"] = 3.into();
    fs::write(&meta_path, meta.to_string()).unwrap();
    let reason = MetaHeader::read(old.path()).unwrap().outdated_reason();
    assert!(reason.is_some_and(|r| r.contains("#75")), "{reason:?}");

    let (_regenerated, new_meta) = generate_mini(&specs);
    assert_eq!(new_meta.schema_version, META_SCHEMA_VERSION);
    assert_eq!(
        new_meta.partition_input_sha256,
        old_meta.partition_input_sha256
    );
    assert_eq!(new_meta.dict_sha256, old_meta.dict_sha256);
}
