//! The LSQB generator through the layer's public API: `run` over an
//! `LsqbGenerator` on the vendored `example` archive, then the Parquet files,
//! `benchmark.yml` and `meta.json` it leaves behind, read back the way
//! `bench run` reads them.

use {
    kermit_bench::{BenchmarkDefinition, LsqbQuery, LsqbScale},
    kermit_ds::{read_parquet, Tuples},
    kermit_generate::{
        lsqb::{LsqbExtras, LsqbGenerator, LsqbSource, COUNTS_SOURCE, VENDORED_SHA256},
        run, GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    sha2::{Digest, Sha256},
    std::{
        collections::{BTreeMap, HashMap},
        fs,
        path::{Path, PathBuf},
    },
};

/// The benchmark's name, which is also the last component of its directory.
const BENCH_NAME: &str = "lsqb-test";

/// The 17 relations in write order: name, columns and the rows `example`
/// gives.
const RELATIONS: [(&str, &[&str], u64); 17] = [
    ("country", &["id"], 2),
    ("forum", &["id"], 2),
    ("tagclass", &["id"], 3),
    ("city_ispartof_country", &["city", "country"], 3),
    ("person_islocatedin_city", &["person", "city"], 5),
    ("forum_hasmember_person", &["forum", "person"], 5),
    ("forum_containerof_post", &["forum", "post"], 2),
    ("comment_replyof_post", &["comment", "post"], 3),
    ("comment_hastag_tag", &["comment", "tag"], 6),
    ("tag_hastype_tagclass", &["tag", "tagclass"], 2),
    ("person_knows_person", &["person1", "person2"], 12),
    ("comment_hascreator_person", &["comment", "person"], 6),
    ("post_hascreator_person", &["post", "person"], 2),
    ("message_hastag_tag", &["message", "tag"], 8),
    ("message_hascreator_person", &["message", "person"], 8),
    ("comment_replyof_message", &["comment", "message"], 6),
    ("person_likes_message", &["person", "message"], 5),
];

/// The four queries: name, rule and LSQB's published count for `example`.
const QUERIES: [(&str, &str, u64); 4] = [
    (
        "q1",
        "Q(Co, Ci, P, F, Po, Cm, T, Tc) :- country(Co), city_ispartof_country(Ci, Co), \
         person_islocatedin_city(P, Ci), forum_hasmember_person(F, P), forum(F), \
         forum_containerof_post(F, Po), comment_replyof_post(Cm, Po), comment_hastag_tag(Cm, T), \
         tag_hastype_tagclass(T, Tc), tagclass(Tc).",
        8,
    ),
    (
        "q2",
        "Q(P1, P2, Cm, Po) :- person_knows_person(P1, P2), comment_hascreator_person(Cm, P1), \
         comment_replyof_post(Cm, Po), post_hascreator_person(Po, P2).",
        3,
    ),
    (
        "q3",
        "Q(CiA, Co, CiB, CiC, PA, PB, PC) :- city_ispartof_country(CiA, Co), \
         city_ispartof_country(CiB, Co), city_ispartof_country(CiC, Co), \
         person_islocatedin_city(PA, CiA), person_islocatedin_city(PB, CiB), \
         person_islocatedin_city(PC, CiC), person_knows_person(PA, PB), person_knows_person(PB, \
         PC), person_knows_person(PC, PA).",
        6,
    ),
    (
        "q4",
        "Q(M, T, P, Cm, L) :- message_hastag_tag(M, T), message_hascreator_person(M, P), \
         comment_replyof_message(Cm, M), person_likes_message(L, M).",
        8,
    ),
];

/// The data rows of each CSV file of the 14 tables, as the vendored archive
/// holds them (the header excluded).
const INPUT_ROWS: [(&str, u64); 14] = [
    ("City.csv", 3),
    ("Comment.csv", 6),
    ("Comment_hasTag_Tag.csv", 6),
    ("Country.csv", 2),
    ("Forum.csv", 2),
    ("Forum_hasMember_Person.csv", 5),
    ("Person.csv", 5),
    ("Person_knows_Person.csv", 6),
    ("Person_likes_Comment.csv", 3),
    ("Person_likes_Post.csv", 2),
    ("Post.csv", 2),
    ("Post_hasTag_Tag.csv", 2),
    ("Tag.csv", 2),
    ("TagClass.csv", 3),
];

/// One generated benchmark, read back from disk.
struct Output {
    /// Keeps the directory alive.
    _dir: tempfile::TempDir,
    out_dir: PathBuf,
    meta: GeneratedMeta<LsqbExtras>,
    definition: BenchmarkDefinition,
    /// Each relation as `read_parquet` returns it, by name.
    relations: HashMap<String, Tuples>,
}

impl Output {
    fn tuples(&self, name: &str) -> &Tuples { &self.relations[name] }

    /// The names of the `.parquet` files in the output directory, sorted.
    fn parquet_files(&self) -> Vec<String> { files_ending(&self.out_dir, ".parquet") }
}

/// The sorted names of the files in `dir` that end in `suffix`.
fn files_ending(dir: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(suffix))
        .collect();
    names.sort();
    names
}

/// Generates `example` over the vendored archive into `<tempdir>/lsqb-test`,
/// with tag `test` and no spec hash.
fn generate(queries: Option<&[LsqbQuery]>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let out_dir = dir.path().join(BENCH_NAME);
    let target = Target {
        out_dir: &out_dir,
        bench_name: BENCH_NAME,
        tag: "test",
        spec_hash: None,
    };
    let generator = LsqbGenerator::new(target, LsqbScale::Example, LsqbSource::Vendored, queries);
    let meta = run(&generator).unwrap();
    let yaml = fs::read_to_string(out_dir.join("benchmark.yml")).unwrap();
    let definition: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    let relations = definition
        .relations
        .iter()
        .map(|relation| {
            let path = out_dir.join(format!("{}.parquet", relation.name));
            (relation.name.clone(), read_parquet(path).unwrap().1)
        })
        .collect();
    Output {
        _dir: dir,
        out_dir,
        meta,
        definition,
        relations,
    }
}

#[test]
fn the_example_writes_every_relation_and_the_four_queries() {
    let out = generate(None);

    // The 17 relations, in table order, on disk and in both records.
    let names: Vec<&str> = RELATIONS.iter().map(|(name, ..)| *name).collect();
    let mut sorted: Vec<String> = names.iter().map(|name| format!("{name}.parquet")).collect();
    sorted.sort();
    assert_eq!(out.parquet_files(), sorted);
    assert!(files_ending(&out.out_dir, ".part").is_empty());
    let yaml_names: Vec<&str> = out
        .definition
        .relations
        .iter()
        .map(|relation| relation.name.as_str())
        .collect();
    assert_eq!(yaml_names, names);
    let recorded: Vec<(&str, Vec<&str>, u64)> = out
        .meta
        .relations
        .iter()
        .map(|record| {
            (
                record.name.as_str(),
                record.columns.iter().map(String::as_str).collect(),
                record.rows,
            )
        })
        .collect();
    let expected: Vec<(&str, Vec<&str>, u64)> = RELATIONS
        .iter()
        .map(|&(name, columns, rows)| (name, columns.to_vec(), rows))
        .collect();
    assert_eq!(recorded, expected);
    for (name, _, rows) in RELATIONS {
        assert_eq!(out.tuples(name).len() as u64, rows, "{name}");
    }

    // The four queries, with LSQB's published counts for the example.
    assert_eq!(
        out.definition.description,
        "LSQB at SF example over the LDBC SNB social network (merged-fk): 17 relations; each \
         query counts homomorphisms"
    );
    let queries: Vec<(&str, &str, Option<u64>)> = out
        .definition
        .queries
        .iter()
        .map(|q| (q.name.as_str(), q.query.as_str(), q.expected))
        .collect();
    let expected: Vec<(&str, &str, Option<u64>)> = QUERIES
        .iter()
        .map(|&(name, rule, count)| (name, rule, Some(count)))
        .collect();
    assert_eq!(queries, expected);

    // meta.json's own fields.
    assert_eq!(out.meta.kind, "lsqb");
    assert_eq!(out.meta.relation_count, 17);
    assert_eq!(out.meta.query_count, 4);
    let extras = &out.meta.extras;
    assert_eq!(extras.scale, "example");
    assert_eq!(extras.source, "vendored");
    assert_eq!(extras.archive_sha256, VENDORED_SHA256);
    assert_eq!(extras.counts_source, COUNTS_SOURCE);
    let input_rows: BTreeMap<String, u64> = INPUT_ROWS
        .iter()
        .map(|&(file, rows)| (file.to_string(), rows))
        .collect();
    assert_eq!(extras.input_rows, input_rows);
}

#[test]
fn a_query_subset_writes_only_the_relations_it_reads() {
    let out = generate(Some(&[LsqbQuery::Q2]));

    assert_eq!(out.parquet_files(), [
        "comment_hascreator_person.parquet",
        "comment_replyof_post.parquet",
        "person_knows_person.parquet",
        "post_hascreator_person.parquet",
    ]);
    // Written in table order, not in the order the spec lists them above.
    let yaml_names: Vec<&str> = out
        .definition
        .relations
        .iter()
        .map(|relation| relation.name.as_str())
        .collect();
    assert_eq!(yaml_names, [
        "comment_replyof_post",
        "person_knows_person",
        "comment_hascreator_person",
        "post_hascreator_person",
    ]);
    assert_eq!(out.definition.queries.len(), 1);
    assert_eq!(out.definition.queries[0].name, "q2");
    assert_eq!(out.definition.queries[0].expected, Some(3));
    assert_eq!(
        out.definition.description,
        "LSQB at SF example over the LDBC SNB social network (merged-fk): 4 relations; each query \
         counts homomorphisms"
    );
    // Only the tables those relations read were read.
    let input_rows: BTreeMap<String, u64> = [
        ("Comment.csv", 6),
        ("Person_knows_Person.csv", 6),
        ("Post.csv", 2),
    ]
    .iter()
    .map(|&(file, rows)| (file.to_string(), rows))
    .collect();
    assert_eq!(out.meta.extras.input_rows, input_rows);
}

#[test]
fn knows_holds_each_pair_both_ways() {
    let out = generate(None);
    // Person_knows_Person.csv holds 1|2, 1|3, 1|4, 2|3, 3|4, 4|5.
    assert_eq!(out.tuples("person_knows_person").to_vecs(), [
        vec![1, 2],
        vec![2, 1],
        vec![1, 3],
        vec![3, 1],
        vec![1, 4],
        vec![4, 1],
        vec![2, 3],
        vec![3, 2],
        vec![3, 4],
        vec![4, 3],
        vec![4, 5],
        vec![5, 4],
    ]);
}

/// The SHA-256 of each relation's data (not of its file, which records the
/// `parquet` crate's version): every value of `as_flat()`, in order, as
/// `(v as u64).to_le_bytes()`.
fn digest(tuples: &Tuples) -> String {
    let mut hasher = Sha256::new();
    for &value in tuples.as_flat() {
        hasher.update((value as u64).to_le_bytes());
    }
    hex(&hasher.finalize())
}

/// Lowercase hex, as `bench fetch` compares digests.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a String never fails");
    }
    out
}

/// The `example` archive's relations, in table order, with the SHA-256 of
/// each one's data.
const GOLDEN: [(&str, &str); 17] = [
    (
        "country",
        "fe6d3d3bb5dd778af1128cc7b2b33668d51b9a52dfc8f2342be37ddc06a0072d",
    ),
    (
        "forum",
        "0c730b69905c5ef7a4ca5269f72365400bde2dd2c04eaf9bbb3d1c4a265a0131",
    ),
    (
        "tagclass",
        "e2e2033ae7e19d680599d4eb0a1359a2b48ec5baac75066c317fbf85159c54ef",
    ),
    (
        "city_ispartof_country",
        "8c70c372bf2ce66c260701d66f84bcb82cd3e5f2409d00224d9db3f06802cca3",
    ),
    (
        "person_islocatedin_city",
        "018830c3299f74145edbf1e4100e336cd8838927b1210e24cc781853f67582d8",
    ),
    (
        "forum_hasmember_person",
        "dd5a910c9f85c38af111f8a23e2b685bb52d434a064ed7e91ef50fcc7f77b01d",
    ),
    (
        "forum_containerof_post",
        "9360c3018bdaf75ce7a4ae7d6034d04b03af22ed3349bfb2b99c630873d167b0",
    ),
    (
        "comment_replyof_post",
        "852534ff701b6bc70c1b40629e627969b8b2f3adf4659c1cf1091584cead8eea",
    ),
    (
        "comment_hastag_tag",
        "c42ccc6b0f99cf8165e23dab857ff80c6a79418158345a3c3b8d0fae6fc5e595",
    ),
    (
        "tag_hastype_tagclass",
        "c323a0f168d63ec3e8b94a1f60cfc9e38a42fc746b9ff89f0f0696bad59c5e57",
    ),
    (
        "person_knows_person",
        "cd223aa2fb3617d731bbbe76057aa41438e51239527d095f6ddd4ececcb24a52",
    ),
    (
        "comment_hascreator_person",
        "f5d214d65f8dd515275ecc92b859c7726bec3fd4a415f0060eaa84cd21d8a740",
    ),
    (
        "post_hascreator_person",
        "1a18d49cbc714ba10f1de90843dd371a320931d1f33f6a0077c2b0b2fb84a136",
    ),
    (
        "message_hastag_tag",
        "882a5ca22806a058956925059944b2a69d92f178001aad64fcae60cbc81957ee",
    ),
    (
        "message_hascreator_person",
        "2a3dffc075113f721a923539b66ad5fde4c40aec44860580a0ae4e932e01a3a0",
    ),
    (
        "comment_replyof_message",
        "aada677b14121c33008481e554af185d0962577f85cea038e773e924ad1dc42e",
    ),
    (
        "person_likes_message",
        "2c98345c9a81915d1b1e10aa9f32edfa0f510522be48f696c765879e4acb461c",
    ),
];

/// Pins the `example` archive's relations to digests computed by an
/// independent model of the vendored CSVs that shares no code with this crate
/// (never invented, never copied from the generator's output). They also pin
/// the order of every union: a source file's rows come in archive order,
/// `Comment_hasTag_Tag` before `Post_hasTag_Tag`.
///
/// A failure of this test stops the story for a report. After a deliberate
/// output change, bump `META_SCHEMA_VERSION` and add an `lsqb` floor to
/// `OUTDATED_BEFORE`, so that caches generated before the change are reported
/// as outdated rather than passing as hits; only then does the printer below
/// refresh the digests.
#[test]
fn the_example_matches_its_golden_digests() {
    let out = generate(None);
    for (name, expected) in GOLDEN {
        assert_eq!(digest(out.tuples(name)), expected, "{name}");
    }
}

/// Prints `GOLDEN`'s lines from the generator's own output. It only refreshes
/// the pins after a deliberate output change, never to make a failing test
/// pass:
/// `cargo test -p kermit-generate --test lsqb print_example_digests --
/// --ignored --nocapture`.
#[test]
#[ignore = "prints the golden digests; run by hand"]
fn print_example_digests() {
    let out = generate(None);
    for (name, ..) in RELATIONS {
        println!("    (\"{name}\", \"{}\"),", digest(out.tuples(name)));
    }
}
