//! Pins the `spec_hash` of every committed generator spec.
//!
//! `GeneratorSpec::spec_hash` is the SHA-256 of the spec's YAML serialization,
//! and `materialize` compares it with each cache's `meta.json`. A change to
//! how any committed spec serializes would make every cache of that kind
//! `SpecDrift`, refused without `--force`. These tests record the hash of each
//! committed spec, of each kind's bare form, and of a fully-populated form of
//! each kind (every optional key present with a non-default value), so a
//! refactor of the spec types cannot move one unnoticed.
//!
//! The tables below are printed by `print_committed_spec_hashes`
//! (`cargo test -p kermit-bench --test spec_hashes -- --ignored --nocapture`),
//! never typed by hand. Regenerate them only for a deliberate change to a
//! spec's serialization, which also needs a `META_SCHEMA_VERSION` bump and an
//! `OUTDATED_BEFORE` floor.

use {
    kermit_bench::{BenchmarkDefinition, GeneratorSpec},
    std::{collections::BTreeMap, fs, path::Path},
};

/// The `benchmarks/*.yml` files that carry a `generator:` block: 33 JOB
/// templates, two each of H2O, SNAP, LUBM and WatDiv, `watdiv-basic`, the
/// four LSQB scale factors (`lsqb-sf0.1`, `lsqb-sf1`, `lsqb-sf10`,
/// `lsqb-sf100`), `rmat-example` and the nine R-MAT grid points
/// (`rmat-{uniform,mild}-s{12,16,20}`, `rmat-graph500-s{12,14,16}`).
const COMMITTED_SPEC_COUNT: usize = 56;

/// `(file name, spec_hash)` of every committed generator spec.
const COMMITTED: &[(&str, &str)] = &[
    (
        "h2o-sorted.yml",
        "5aa02ea0f5fe039740971fb039e451030f69a5cbed651d05b7678cceaafe6d7c",
    ),
    (
        "h2o.yml",
        "da0a1bf9c1194db5a990db51efd5d89e4f2e478da36afc85b61f45a756af1dec",
    ),
    (
        "job-1.yml",
        "b4362bfd3661feeba97ec4bbb25c078a80fd7f6f2637e38a0540ca69c83e9043",
    ),
    (
        "job-10.yml",
        "9d23c68345368aec15bda29518763f8098acf1ad0c281ba51cd559b954933579",
    ),
    (
        "job-11.yml",
        "914e406c1ee63b1683098d7ccb1a92def062acfb93d2376808c0f3fe9bbc5f86",
    ),
    (
        "job-12.yml",
        "20faa23cee22530d34671c9ad72724db3d57e5534d1666f411aa531ce0523422",
    ),
    (
        "job-13.yml",
        "38852a1ead92b368eb642652bcf79a1ee4aa51f70adf0516887c1c38aefb9f41",
    ),
    (
        "job-14.yml",
        "fee8105351e57e7adccc0bc5dda992ef766ee84fa5a1cfbf21b1047d4a04e030",
    ),
    (
        "job-15.yml",
        "57d94045dec0a74272d9995dbcc1adc781528e913e54a37cdb63e3a202115d9d",
    ),
    (
        "job-16.yml",
        "29810e9395c5a3d9def5635bafa22a4bcda978f8cde0648ff51c672689b64c60",
    ),
    (
        "job-17.yml",
        "9c4c2b476f15dd289705b1f2e5607dbdf41ec377779e873c7f247b5ce3e4d110",
    ),
    (
        "job-18.yml",
        "a6163aef0ecd09b71111e7f4d10232e723778930879208020f536b9eca23e55b",
    ),
    (
        "job-19.yml",
        "cd29791b035bd16ab5e4485eefc6391639f445dbcdbbee63cd1682008da2bd69",
    ),
    (
        "job-2.yml",
        "54d0ce8b5032f68abc0a19e8bfbf989fbe13a0d2e36b7726d19041f45a0400fc",
    ),
    (
        "job-20.yml",
        "6630322d645064016a4dfeed168f105a3497004ac1064fce9bf437cd1992cca0",
    ),
    (
        "job-21.yml",
        "a1d3c760027f63f5280faccc49c904f08fdf579b6b6479201e5707e87665d455",
    ),
    (
        "job-22.yml",
        "2e7d5170ddaa647febe621cad0f13948437f3bc0484d277b83916917b8a3b2ad",
    ),
    (
        "job-23.yml",
        "60bc7ff7ff8d734f4cee3e2abd30cf9bdd10df6ea6d36e4afd54219cb21df687",
    ),
    (
        "job-24.yml",
        "d243629d70fab99f53bb085d14e21700072e3e2766afea3319a1f95dce170de2",
    ),
    (
        "job-25.yml",
        "e1c2d0c04a7df2f63f2b6de78997f969b48b28bf4de1cd0daa80a6b96830c535",
    ),
    (
        "job-26.yml",
        "c8af1939cc49cada1062e05b70b1803111967ecdc58ca4bc1f8be8e1c969451c",
    ),
    (
        "job-27.yml",
        "6a2249ab130f4336be45b7c83483d82d4d79221df84bce4c24a5b15ec5f20468",
    ),
    (
        "job-28.yml",
        "cbcfeaf1a0532523ce262b8b6e9c9d4f0e55d1f5b0180b574b35848a78ca4d21",
    ),
    (
        "job-29.yml",
        "5b93e62492337c79ae933f7a0adb5e011637eeb5e39192ce2994434fe30282db",
    ),
    (
        "job-3.yml",
        "945977f91515891ec0ca989c6f984444899861fe1319128baf866f0a21e173d1",
    ),
    (
        "job-30.yml",
        "82b85bdf69c5537d321d6412783ce034c51cc82f9a6c4cd393e681e2522c19cf",
    ),
    (
        "job-31.yml",
        "927dcb58b2ec6c19dfedb7c74e22beeb5ec6983d108fcddb9e3541fa077ef7b2",
    ),
    (
        "job-32.yml",
        "0cff495fe995c1a5e5a318473e0ebdda4f7ccf98d0d1c69895684661c219a901",
    ),
    (
        "job-33.yml",
        "5036f87a4289f8dfd07d24650e4177d1a727c75d02357b0f113381dbdda19c81",
    ),
    (
        "job-4.yml",
        "634ee4f56ceea64146abcf018954b93a57fe40d98397727192859a296ad3a019",
    ),
    (
        "job-5.yml",
        "3196231864e2e5bba86df9ec3540f76eaa03a707c8a84f40e00e5a3cdf8557de",
    ),
    (
        "job-6.yml",
        "149660bf90c0f7c94cfd7222113541d13d53534ef173a22dff7fce1a4abfa737",
    ),
    (
        "job-7.yml",
        "969790ac231f71c8201e66ebc0b19b25a2704573feefb520c1ab687bce813f69",
    ),
    (
        "job-8.yml",
        "0de16bf5c09760b51cc4144c898334363fe7709f8e19305f2d064f2fc9052929",
    ),
    (
        "job-9.yml",
        "85c78494907c572ba9c53f0cf0da9f7d98b57e8b70e547c24c094f7c5b6f3bec",
    ),
    (
        "lsqb-sf0.1.yml",
        "2382fd7f444973eaf0f86a210a11296d1aa4537580b3431749d49f8d51d970be",
    ),
    (
        "lsqb-sf1.yml",
        "8cadfc6d203f115d123e4f4642de3119a5762176e812254005ccc1c894db5f44",
    ),
    (
        "lsqb-sf10.yml",
        "2ee621128706ed83cde560f95e1edd2ddcbb50e0878a7efebdade5911f2b08bd",
    ),
    (
        "lsqb-sf100.yml",
        "92cdc971eb46b3bf180eff41c9725079589622188b335f20370535564c038659",
    ),
    (
        "lubm-example.yml",
        "7f006bb519b2d0724edcc2c90864d80cddbc6e186c32905989d0fada3b2e584f",
    ),
    (
        "lubm-reference.yml",
        "ba3d3aa2a23847144902b694833e51bbaca085d4d5541750ff5e89907700f136",
    ),
    (
        "rmat-example.yml",
        "411e76726e1aaa21cc7761bc4cb0acde828edca1395c34605c9d9bd52d63f216",
    ),
    (
        "rmat-graph500-s12.yml",
        "b053c0b084433e3f6ffc769248fd600ac5bf0326d89da1cb93ec5f24778193b4",
    ),
    (
        "rmat-graph500-s14.yml",
        "0361edf961ca880dd6921a5f9f14981027b437e813a1d96ba57bd1797959b7fa",
    ),
    (
        "rmat-graph500-s16.yml",
        "5980a9bb73ee261eb7f3cd67d03555e8e9349571f4906d8f0f79566a478c9b2f",
    ),
    (
        "rmat-mild-s12.yml",
        "5eab6e01b5fb41a9136c7f1f0f16dce65c31f73d007db27cdeef271dca80bccb",
    ),
    (
        "rmat-mild-s16.yml",
        "0f9e470a7e22ac0aa97ac4e97114fd2753efeb594c58463f21e10999bc31c360",
    ),
    (
        "rmat-mild-s20.yml",
        "5db5090d984fb815dab500262e8c8ab693fdb6c082d9530706bcaef286f0cdce",
    ),
    (
        "rmat-uniform-s12.yml",
        "66875fbb18cea9885180cbd1fe5564c014711e0afccabb09b530f85d5e74173e",
    ),
    (
        "rmat-uniform-s16.yml",
        "cb1d1bcf1938ab2c320ff8732ef7dbf22f93b16ca4cbc4dda25e1cdcc76b8b7e",
    ),
    (
        "rmat-uniform-s20.yml",
        "00538af664239386b943edbfbe3b20e2e1eb72fffceb7e4e6cb84ec4e569e2b3",
    ),
    (
        "snap-amazon.yml",
        "1b8d1fff6438a623f252440e683d20a1b48521052e89256625827caab1991a00",
    ),
    (
        "snap-dblp.yml",
        "eefb271266597375556b943f09734ad5303bb6fdd98d5bf0b2a715c5063ffb7e",
    ),
    (
        "watdiv-basic.yml",
        "23be65740e4e4298ee9e8ef8ec880069bc1bec4a5ff3bf89e6f3cbef1aa56209",
    ),
    (
        "watdiv-example.yml",
        "99f770ecfd4cd4d5e3ada3570b4e1e454090010f32f833404d79ab63a926800e",
    ),
    (
        "watdiv-stress-default.yml",
        "8016b5597b7d7e56333585453f3fec62ebe976691dbdfc49fabcb006c09f257b",
    ),
];

/// `(kind, spec_hash)` of each kind's bare form in `KIND_FORMS`.
const OMITTED_DEFAULTS: &[(&str, &str)] = &[
    (
        "watdiv",
        "f1494f43c09048cd832dc634925fe0bf16aad65a99be4b5986167bc8e55513f9",
    ),
    (
        "watdiv-basic",
        "25ece42c7d777a21c3954ff96832695ee42e2c9ef001fb9edc7350f572ad1794",
    ),
    (
        "lubm",
        "9a4b02332dd590cfa1b90c81d683defc7c2bf5371a01eaec9e1389fcf969243d",
    ),
    (
        "snap",
        "1b8d1fff6438a623f252440e683d20a1b48521052e89256625827caab1991a00",
    ),
    (
        "h2o",
        "da0a1bf9c1194db5a990db51efd5d89e4f2e478da36afc85b61f45a756af1dec",
    ),
    (
        "job",
        "149660bf90c0f7c94cfd7222113541d13d53534ef173a22dff7fce1a4abfa737",
    ),
    (
        "lsqb",
        "8cadfc6d203f115d123e4f4642de3119a5762176e812254005ccc1c894db5f44",
    ),
    (
        "rmat",
        "29cf0f55544233806d7123ef949578de23a09a388a26bbe46ec325f58ee8f582",
    ),
];

/// `(form name, spec_hash)` of each form in `FULLY_POPULATED`.
const FULLY_POPULATED_HASHES: &[(&str, &str)] = &[
    (
        "watdiv",
        "ec04dfa62fe765ef693c15122359a2cb86f4b1efd4527526a90de642f4beabeb",
    ),
    (
        "lubm",
        "77229ed2c843f1cd5f3a6756a728ac7242be9bb1ba1e63eb0f85be59eb54b2a2",
    ),
    (
        "snap-graph",
        "cf70d982338eb38afd62464f324e784d5884cf384c753375378423bf8eab9f87",
    ),
    (
        "snap-url",
        "f97d1f7f182fe85062300dbac9c7eca0738ca02bd881817b8af108941b02aedb",
    ),
    (
        "h2o",
        "9157d32787a65b2b7eac369448d245147c41bd11cc7df8f5b7643d8f55f03dd1",
    ),
    (
        "lsqb",
        "0433388c8e6de99405348e51119b5dc33314729a1c4876a54ec95424f19af65f",
    ),
    (
        "rmat",
        "895b5113fa22c5a69ff985319ab62e4338b1052118817539fc5f4fd04bf8f7c1",
    ),
];

/// One kind's spec written three ways, as the text under `generator:`.
struct KindForms {
    /// The `kind:` value.
    kind: &'static str,
    /// Only the keys the kind requires.
    omitted: &'static str,
    /// The same spec with every default written out.
    written: &'static str,
    /// The bare form with one default changed, when the kind has a default.
    changed: Option<&'static str>,
}

const KIND_FORMS: &[KindForms] = &[
    KindForms {
        kind: "watdiv",
        omitted: "kind: watdiv\nscale: 7\n",
        written: "kind: watdiv\nscale: 7\nstress:\n  max_query_size: 5\n  query_count: 20\n  \
                  constants_per_query: 2\n  allow_join_vertex: false\n",
        changed: Some("kind: watdiv\nscale: 7\nstress:\n  query_count: 21\n"),
    },
    KindForms {
        kind: "watdiv-basic",
        omitted: "kind: watdiv-basic\nscale: 7\n",
        written: "kind: watdiv-basic\nscale: 7\n",
        changed: None,
    },
    KindForms {
        kind: "lubm",
        omitted: "kind: lubm\nscale: 2\n",
        written: "kind: lubm\nscale: 2\nseed: 0\nthreads: 1\nstart_index: 0\nontology: \
                  \"http://www.lehigh.edu/~zhp2/2004/0401/univ-bench.owl\"\n",
        changed: Some("kind: lubm\nscale: 2\nseed: 1\n"),
    },
    KindForms {
        kind: "snap",
        omitted: "kind: snap\ngraph: com-amazon\n",
        written: "kind: snap\ngraph: com-amazon\n",
        changed: None,
    },
    KindForms {
        kind: "h2o",
        omitted: "kind: h2o\nscale: 10000000\n",
        written: "kind: h2o\nscale: 10000000\nseed: 108\norder: shuffled\n",
        changed: Some("kind: h2o\nscale: 10000000\nseed: 109\n"),
    },
    KindForms {
        kind: "job",
        omitted: "kind: job\ntemplate: 6\n",
        written: "kind: job\ntemplate: 6\n",
        changed: None,
    },
    KindForms {
        kind: "lsqb",
        omitted: "kind: lsqb\nscale: 1\n",
        written: "kind: lsqb\nscale: 1\n",
        changed: None,
    },
    KindForms {
        kind: "rmat",
        omitted: "kind: rmat\nscale: 10\n",
        written: "kind: rmat\nscale: 10\nedge_factor: 16\na: 0.57\nb: 0.19\nc: 0.19\nseed: 1\n\
                  order: shuffled\n",
        changed: Some("kind: rmat\nscale: 10\nseed: 2\n"),
    },
];

/// One spec with every optional key present and non-default, as the text
/// under `generator:`. `watdiv-basic` and `job` have no optional key, so their
/// bare forms cover them.
/// SNAP's `graph` conflicts with `url` and `sha256`, so it has two forms.
const FULLY_POPULATED: &[(&str, &str)] = &[
    (
        "watdiv",
        "kind: watdiv\nscale: 7\nstress:\n  max_query_size: 6\n  query_count: 21\n  \
         constants_per_query: 3\n  allow_join_vertex: true\n",
    ),
    (
        "lubm",
        "kind: lubm\nscale: 2\nseed: 3\nthreads: 2\nstart_index: 4\nontology: \
         \"http://example.org/univ-bench.owl\"\nqueries: [q3, q1]\n",
    ),
    (
        "snap-graph",
        "kind: snap\ngraph: com-dblp\nqueries: [clique4, triangle]\n",
    ),
    (
        "snap-url",
        "kind: snap\nurl: \"https://example.org/graph.txt.gz\"\nsha256: \
         \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n\
         queries: [cycle4, path3]\n",
    ),
    (
        "h2o",
        "kind: h2o\nscale: 10000001\nseed: 109\norder: sorted\n",
    ),
    (
        "lsqb",
        "kind: lsqb\nscale: 0.1\nqueries: [q4, q2]\n",
    ),
    (
        "rmat",
        "kind: rmat\nscale: 11\nedge_factor: 8\na: 0.45\nb: 0.22\nc: 0.22\nseed: 7\norder: \
         sorted\nqueries: [clique4, triangle]\n",
    ),
];

/// The spec a `generator:` block names, parsed and validated through a
/// definition that holds nothing else.
fn spec_of(block: &str) -> GeneratorSpec {
    let indented: String = block.lines().map(|line| format!("  {line}\n")).collect();
    let yaml = format!("name: pinned\ndescription: \"pinned\"\ngenerator:\n{indented}");
    let def: BenchmarkDefinition =
        serde_yaml::from_str(&yaml).unwrap_or_else(|error| panic!("{block:?}: {error}"));
    def.validate()
        .unwrap_or_else(|error| panic!("{block:?}: {error}"));
    def.generator.expect("the block names a generator")
}

/// `(file name, spec_hash)` of every `benchmarks/*.yml` with a `generator:`
/// block, sorted by file name.
fn committed_hashes() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("benchmarks");
    let mut found = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("yml") {
            continue;
        }
        let file = path.file_name().unwrap().to_str().unwrap().to_string();
        let text = fs::read_to_string(&path).unwrap();
        let def: BenchmarkDefinition =
            serde_yaml::from_str(&text).unwrap_or_else(|error| panic!("{file}: {error}"));
        if let Some(spec) = def.generator {
            found.push((file, spec.spec_hash()));
        }
    }
    found.sort();
    found
}

#[test]
fn committed_specs_keep_their_hashes() {
    let actual = committed_hashes();
    assert_eq!(
        actual.len(),
        COMMITTED_SPEC_COUNT,
        "the number of committed generator specs changed: add or remove it in the pin"
    );
    assert_eq!(
        COMMITTED.len(),
        COMMITTED_SPEC_COUNT,
        "the pin holds {} entries, not {COMMITTED_SPEC_COUNT}: regenerate it with \
         `print_committed_spec_hashes`",
        COMMITTED.len()
    );
    let pinned: BTreeMap<&str, &str> = COMMITTED.iter().copied().collect();
    assert_eq!(pinned.len(), COMMITTED.len(), "a file is pinned twice");
    for (file, hash) in &actual {
        let expected = pinned
            .get(file.as_str())
            .unwrap_or_else(|| panic!("{file} is not pinned (its spec_hash is {hash})"));
        assert_eq!(
            hash, expected,
            "{file}: spec_hash is {hash} but the pin records {expected}"
        );
    }
}

#[test]
fn omitted_defaults_hash_as_written_defaults() {
    let pinned: BTreeMap<&str, &str> = OMITTED_DEFAULTS.iter().copied().collect();
    assert_eq!(
        pinned.len(),
        KIND_FORMS.len(),
        "the pin holds {} kinds, not {}: regenerate it with `print_committed_spec_hashes`",
        pinned.len(),
        KIND_FORMS.len()
    );
    for forms in KIND_FORMS {
        let kind = forms.kind;
        let omitted = spec_of(forms.omitted);
        let written = spec_of(forms.written);
        assert_eq!(omitted, written, "{kind}: omitted and written specs differ");
        let hash = omitted.spec_hash();
        assert_eq!(
            hash,
            written.spec_hash(),
            "{kind}: omitting the defaults changes the hash"
        );
        if let Some(changed) = forms.changed {
            assert_ne!(
                hash,
                spec_of(changed).spec_hash(),
                "{kind}: changing a default leaves the hash unchanged"
            );
        }
        let expected = pinned
            .get(kind)
            .unwrap_or_else(|| panic!("{kind} is not pinned (its spec_hash is {hash})"));
        assert_eq!(
            &hash, expected,
            "{kind}: spec_hash is {hash} but the pin records {expected}"
        );
    }
}

#[test]
fn fully_populated_forms_keep_their_hashes() {
    let pinned: BTreeMap<&str, &str> = FULLY_POPULATED_HASHES.iter().copied().collect();
    assert_eq!(
        pinned.len(),
        FULLY_POPULATED.len(),
        "the pin holds {} forms, not {}: regenerate it with `print_committed_spec_hashes`",
        pinned.len(),
        FULLY_POPULATED.len()
    );
    for (name, block) in FULLY_POPULATED {
        let hash = spec_of(block).spec_hash();
        let expected = pinned
            .get(name)
            .unwrap_or_else(|| panic!("{name} is not pinned (its spec_hash is {hash})"));
        assert_eq!(
            &hash, expected,
            "{name}: spec_hash is {hash} but the pin records {expected}"
        );
    }
}

/// Prints `COMMITTED`, `OMITTED_DEFAULTS` and `FULLY_POPULATED_HASHES` as they
/// appear in this file. Run by hand on code whose serialization is the one to
/// keep.
#[test]
#[ignore = "prints the pin tables; run by hand"]
fn print_committed_spec_hashes() {
    println!("/// `(file name, spec_hash)` of every committed generator spec.");
    println!("const COMMITTED: &[(&str, &str)] = &[");
    for (file, hash) in committed_hashes() {
        println!("    (\"{file}\", \"{hash}\"),");
    }
    println!("];");
    println!();
    println!("/// `(kind, spec_hash)` of each kind's bare form in `KIND_FORMS`.");
    println!("const OMITTED_DEFAULTS: &[(&str, &str)] = &[");
    for forms in KIND_FORMS {
        println!(
            "    (\"{}\", \"{}\"),",
            forms.kind,
            spec_of(forms.omitted).spec_hash()
        );
    }
    println!("];");
    println!();
    println!("/// `(form name, spec_hash)` of each form in `FULLY_POPULATED`.");
    println!("const FULLY_POPULATED_HASHES: &[(&str, &str)] = &[");
    for (name, block) in FULLY_POPULATED {
        println!("    (\"{name}\", \"{}\"),", spec_of(block).spec_hash());
    }
    println!("];");
}
