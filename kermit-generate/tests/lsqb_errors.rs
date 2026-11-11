//! The LSQB generator's streaming checks and its download path, end to end.
//!
//! Each test builds a small `.tar.zst` in memory (the texts of the vendored
//! example's `Comment.csv`, `Post.csv` and `Person_knows_Person.csv`, with at
//! most one defect), serves it on a loopback port and generates `q2` at
//! SF 0.1 from that URL, so the whole path runs: download, digest check,
//! zstd, tar, header and row checks, `meta.json` written last. `q2` reads
//! exactly those three tables, so the archive holds no others but two the
//! generator must read past. A refused archive must leave no `meta.json`.

use {
    kermit_bench::{BenchError, BenchmarkDefinition, LsqbQuery, LsqbScale},
    kermit_generate::{
        lsqb::{published_count, LsqbExtras, LsqbGenerator, LsqbSource, VENDORED_SHA256},
        run, GeneratedMeta,
    },
    kermit_rdf::generator::Target,
    sha2::{Digest, Sha256},
    std::{
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
        thread,
    },
};

/// The vendored example archive, as `LsqbSource::Vendored` embeds it.
const VENDORED: &[u8] = include_bytes!("../vendor/lsqb/social-network-sfexample-merged-fk.tar.zst");

/// The top directory and file name of the SF 0.1 archives built here.
const TOP: &str = "social-network-sf0.1-merged-fk";
const ARCHIVE: &str = "social-network-sf0.1-merged-fk.tar.zst";

/// The benchmark name every generation here uses; `run` requires the output
/// directory to end in it.
const BENCH: &str = "lsqb-sf0.1-t";

/// The example's `Comment.csv`: comments 1, 2 and 6 reply to a post, 3 to 5
/// to a comment.
const COMMENT_HEADER: &str =
    "id|hascreator_person|islocatedin_country|replyof_post|replyof_comment";
const COMMENT_ROWS: &str = "1|3|3|10|\n2|1|3|10|\n3|3|3||2\n4|1|3||3\n5|4|3||4\n6|1|3|20|\n";

/// The example's `Post.csv`.
const POST_HEADER: &str = "id|hascreator_person|forum_containerof|islocatedin_country";
const POST_ROWS: &str = "10|2|1|3\n20|3|2|3\n";

/// The example's `Person_knows_Person.csv`: each pair once, the lower id
/// first.
const KNOWS_HEADER: &str = "person1id|person2id";
const KNOWS_ROWS: &str = "1|2\n1|3\n1|4\n2|3\n3|4\n4|5\n";

/// An archive's files: entry name under the top directory, and its text.
type Files = Vec<(&'static str, String)>;

/// The defect-free archive: the three tables `q2` reads, a `.gitignore` and
/// a `Tag.csv` with a header no table has, both of which the generator must
/// read past.
fn base_files() -> Files {
    vec![
        (".gitignore", "*\n".to_string()),
        ("Comment.csv", format!("{COMMENT_HEADER}\n{COMMENT_ROWS}")),
        (
            "Person_knows_Person.csv",
            format!("{KNOWS_HEADER}\n{KNOWS_ROWS}"),
        ),
        ("Post.csv", format!("{POST_HEADER}\n{POST_ROWS}")),
        ("Tag.csv", "this|is|not|a header\n".to_string()),
    ]
}

/// `files` with the first `from` in `name`'s text replaced by `to`.
fn edit(mut files: Files, name: &str, from: &str, to: &str) -> Files {
    let (_, text) = files
        .iter_mut()
        .find(|(file, _)| *file == name)
        .unwrap_or_else(|| panic!("the base archive has no {name}"));
    assert!(text.contains(from), "{name} holds no {from:?}");
    *text = text.replacen(from, to, 1);
    files
}

/// `files` without `name`.
fn without(mut files: Files, name: &str) -> Files {
    files.retain(|(file, _)| *file != name);
    files
}

/// `files` with `name` appended a second time.
fn twice(mut files: Files, name: &str) -> Files {
    let entry = files
        .iter()
        .find(|(file, _)| *file == name)
        .unwrap_or_else(|| panic!("the base archive has no {name}"))
        .clone();
    files.push(entry);
    files
}

/// A `.tar.zst` of a directory entry for `TOP`, then each of `files` under it.
fn archive(files: &Files) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut directory = tar::Header::new_gnu();
    directory.set_entry_type(tar::EntryType::Directory);
    directory.set_size(0);
    directory.set_mode(0o755);
    builder
        .append_data(&mut directory, format!("{TOP}/"), std::io::empty())
        .unwrap();
    for (name, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        builder
            .append_data(&mut header, format!("{TOP}/{name}"), text.as_bytes())
            .unwrap();
    }
    let tar_bytes = builder.into_inner().unwrap();
    zstd::encode_all(&tar_bytes[..], 3).unwrap()
}

/// Lowercase hex SHA-256 of `bytes`, as the pins are written.
fn sha256_of(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let mut hex = String::new();
    for byte in hasher.finalize().iter() {
        write!(hex, "{byte:02x}").expect("writing to a String never fails");
    }
    hex
}

/// A loopback HTTP server that answers every request with the same body and
/// records each request's path.
struct Server {
    base: String,
    paths: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Binds a loopback port and serves `body` from detached threads that
    /// end with the test process.
    fn start(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        let body: Arc<[u8]> = body.into();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                let body = Arc::clone(&body);
                thread::spawn(move || respond(stream, &seen, &body));
            }
        });
        Self {
            base,
            paths,
        }
    }

    /// The URL of `file` on this server.
    fn url(&self, file: &str) -> String { format!("{}/{file}", self.base) }

    /// The paths requested so far, in arrival order.
    fn requested(&self) -> Vec<String> { self.paths.lock().unwrap().clone() }
}

/// Reads one request head, records its path, then answers `200 OK` with
/// `body` and closes.
fn respond(mut stream: TcpStream, seen: &Mutex<Vec<String>>, body: &[u8]) {
    let mut request = Vec::new();
    let mut buf = [0u8; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf) {
            | Ok(0) | Err(_) => return,
            | Ok(n) => request.extend_from_slice(&buf[..n]),
        }
    }
    // The request line is `GET /path HTTP/1.1`.
    let head = String::from_utf8_lossy(&request);
    if let Some(path) = head.split_whitespace().nth(1) {
        seen.lock().unwrap().push(path.to_string());
    }
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.write_all(body);
}

/// One generation from a served archive.
struct Generation {
    /// Keeps the output directory alive.
    _root: tempfile::TempDir,
    /// `<root>/<bench>`, the output directory.
    out: PathBuf,
    server: Server,
    result: anyhow::Result<GeneratedMeta<LsqbExtras>>,
}

/// Serves `bytes` and generates `scale` from a `Remote` source whose digest is
/// `sha256`, or the digest of `bytes` when `None`.
fn generate(
    scale: LsqbScale, bench: &str, bytes: Vec<u8>, sha256: Option<String>,
    queries: Option<&[LsqbQuery]>,
) -> Generation {
    let sha256 = sha256.unwrap_or_else(|| sha256_of(&bytes));
    let server = Server::start(bytes);
    let url = server.url(&format!("social-network-sf{scale}-merged-fk.tar.zst"));
    let root = tempfile::tempdir().unwrap();
    let out = root.path().join(bench);
    let generator = LsqbGenerator::new(
        Target {
            out_dir: &out,
            bench_name: bench,
            tag: "t",
            spec_hash: None,
        },
        scale,
        LsqbSource::Remote {
            url,
            sha256,
        },
        queries,
    );
    let result = run(&generator);
    Generation {
        _root: root,
        out,
        server,
        result,
    }
}

/// Each query's name and `expected` in the `benchmark.yml` under `out`.
fn expected_counts(out: &Path) -> Vec<(String, Option<u64>)> {
    let yaml = fs::read_to_string(out.join("benchmark.yml")).expect("benchmark.yml is written");
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    bench
        .queries
        .into_iter()
        .map(|q| (q.name, q.expected))
        .collect()
}

/// The names in `dir`, empty when it does not exist.
fn file_names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// The example's four counts, from the published table.
fn example_counts() -> Vec<(String, Option<u64>)> {
    [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)]
        .into_iter()
        .map(|(name, count)| (name.to_string(), Some(count)))
        .collect()
}

/// The defect-free archive generates `q2` with the published SF 0.1 count as
/// its `expected` (the generator writes that, not the count of the tiny
/// archive's rows) and requests the one path a download of that archive
/// asks for. It is what makes every "is refused" test below mean what it
/// says.
#[test]
fn the_baseline_archive_generates() {
    let generation = generate(
        LsqbScale::Sf0_1,
        BENCH,
        archive(&base_files()),
        None,
        Some(&[LsqbQuery::Q2]),
    );
    let meta = generation
        .result
        .as_ref()
        .unwrap_or_else(|e| panic!("the baseline archive must generate: {e:#}"));
    assert_eq!(meta.relation_count, 4);
    assert_eq!(expected_counts(&generation.out), [(
        "q2".to_string(),
        Some(published_count(LsqbScale::Sf0_1, LsqbQuery::Q2))
    )]);
    assert_eq!(meta.extras.input_rows.get("Comment.csv"), Some(&6));
    assert_eq!(
        meta.extras.input_rows.get("Person_knows_Person.csv"),
        Some(&6)
    );
    assert_eq!(meta.extras.input_rows.get("Post.csv"), Some(&2));
    assert_eq!(generation.server.requested(), [format!("/{ARCHIVE}")]);
    assert!(generation.out.join("meta.json").is_file());
}

/// A `Remote` source on a loopback server generates what `Vendored`
/// generates, relation for relation, and the downloaded archive is deleted
/// afterwards (a `.part` too would be a leak).
#[test]
fn a_remote_archive_on_loopback_generates() {
    let bench = "lsqb-sfexample-t";
    let file = "social-network-sfexample-merged-fk.tar.zst";
    let remote = generate(
        LsqbScale::Example,
        bench,
        VENDORED.to_vec(),
        Some(VENDORED_SHA256.to_string()),
        None,
    );
    let meta = remote
        .result
        .as_ref()
        .unwrap_or_else(|e| panic!("the remote example must generate: {e:#}"));
    assert_eq!(remote.server.requested(), [format!("/{file}")]);
    assert_eq!(meta.extras.source, remote.server.url(file));
    assert_eq!(meta.extras.archive_sha256, VENDORED_SHA256);
    assert_eq!(expected_counts(&remote.out), example_counts());
    let left = file_names(&remote.out.join("raw"));
    assert!(
        left.is_empty(),
        "the downloaded archive is deleted, and no .part is left: {left:?}"
    );

    let root = tempfile::tempdir().unwrap();
    let out = root.path().join(bench);
    let vendored = run(&LsqbGenerator::new(
        Target {
            out_dir: &out,
            bench_name: bench,
            tag: "t",
            spec_hash: None,
        },
        LsqbScale::Example,
        LsqbSource::Vendored,
        None,
    ))
    .unwrap();
    assert_eq!(vendored.extras.source, "vendored");
    assert_eq!(expected_counts(&out), example_counts());
    let digests = |meta: &GeneratedMeta<LsqbExtras>| {
        meta.relations
            .iter()
            .map(|r| (r.name.clone(), r.rows, r.sha256.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(digests(meta), digests(&vendored));
    assert_eq!(meta.extras.input_rows, vendored.extras.input_rows);
}

/// A digest that is not the served bytes' is `BenchError::Integrity`, the
/// error names both digests, and nothing a benchmark could be read from is
/// left: no `meta.json`, no `benchmark.yml`, no archive or `.part` in `raw/`.
#[test]
fn a_wrong_digest_is_refused_and_leaves_no_meta() {
    let wrong = "0".repeat(64);
    let generation = generate(
        LsqbScale::Example,
        "lsqb-sfexample-t",
        VENDORED.to_vec(),
        Some(wrong.clone()),
        None,
    );
    let error = match &generation.result {
        | Ok(_) => panic!("a wrong digest must be refused"),
        | Err(error) => error,
    };
    assert!(
        error.chain().any(|cause| matches!(
            cause.downcast_ref::<BenchError>(),
            Some(BenchError::Integrity { .. })
        )),
        "{error:#}"
    );
    let message = format!("{error:#}");
    assert!(message.contains(&wrong), "{message}");
    assert!(message.contains(VENDORED_SHA256), "{message}");
    assert_eq!(generation.server.requested().len(), 1);
    assert!(!generation.out.join("meta.json").exists());
    assert!(!generation.out.join("benchmark.yml").exists());
    let left = file_names(&generation.out.join("raw"));
    assert!(left.is_empty(), "raw/ holds {left:?}");
}

/// Generates `q2` from the archive of `files` and returns the refusal's
/// message, panicking when the archive generates. A refused archive is not a
/// cache, so no `meta.json` may exist.
fn refusal(files: Files) -> String {
    let generation = generate(
        LsqbScale::Sf0_1,
        BENCH,
        archive(&files),
        None,
        Some(&[LsqbQuery::Q2]),
    );
    let message = match &generation.result {
        | Ok(_) => panic!("the archive generated, but its defect should have refused it"),
        | Err(error) => format!("{error:#}"),
    };
    assert!(
        !generation.out.join("meta.json").exists(),
        "a refused archive left a meta.json: {message}"
    );
    message
}

/// A header that is not the table's names the entry and shows both lines.
#[test]
fn a_wrong_header_is_refused() {
    let wrong = format!("{COMMENT_HEADER}x");
    let message = refusal(edit(base_files(), "Comment.csv", COMMENT_HEADER, &wrong));
    assert!(
        message.contains(&format!(
            "{TOP}/Comment.csv: header is {wrong:?}, expected {COMMENT_HEADER:?}"
        )),
        "{message}"
    );
}

/// A row with more or fewer fields than the header names its line (the header
/// is line 1) and both counts.
#[test]
fn a_wrong_field_count_is_refused() {
    let cases = [
        // (file, from, to, line, found, width)
        ("Post.csv", "\n10|2|1|3\n", "\n10|2|1\n", 2, 3, 4),
        ("Person_knows_Person.csv", "\n1|2\n", "\n1|2|9\n", 2, 3, 2),
    ];
    for (file, from, to, line, found, width) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/{file}:{line}: {found} fields, expected {width}"
            )),
            "{message}"
        );
    }
}

/// An id field that is a word, ends in `\r` (a CRLF file) or is past
/// `u64::MAX` is not an id.
#[test]
fn an_id_that_is_not_a_number_is_refused() {
    let cases = [
        // (file, from, to, line, the bad column, the bad field)
        (
            "Comment.csv",
            "\n1|3|3|10|\n",
            "\nx1|3|3|10|\n",
            2,
            "id",
            "x1",
        ),
        (
            "Person_knows_Person.csv",
            "\n1|2\n",
            "\n1|2\r\n",
            2,
            "person2id",
            "2\r",
        ),
        (
            "Post.csv",
            "\n10|2|1|3\n",
            "\n18446744073709551616|2|1|3\n",
            2,
            "id",
            "18446744073709551616",
        ),
    ];
    for (file, from, to, line, column, field) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/{file}:{line}: column {column} is {field:?}, not an id"
            )),
            "{message}"
        );
    }
}

/// A required id that is empty names its line. (An empty `replyof_post` or
/// `replyof_comment` is not an error: the baseline holds such rows.)
#[test]
fn an_empty_required_field_is_refused() {
    let cases = [
        // (file, from, to, line, the empty column)
        (
            "Post.csv",
            "\n10|2|1|3\n",
            "\n10||1|3\n",
            2,
            "hascreator_person",
        ),
        (
            "Comment.csv",
            "\n2|1|3|10|\n",
            "\n2||3|10|\n",
            3,
            "hascreator_person",
        ),
    ];
    for (file, from, to, line, column) in cases {
        let message = refusal(edit(base_files(), file, from, to));
        assert!(
            message.contains(&format!("{TOP}/{file}:{line}: column {column} is empty")),
            "{message}"
        );
    }
}

/// `knows` stores each unordered pair once with `person1id < person2id`; a
/// row that is reversed, or has both ids equal, is refused.
#[test]
fn knows_out_of_order_is_refused() {
    let cases = [
        // (from, to, line, person1id, person2id)
        ("\n1|3\n", "\n3|2\n", 3, 3, 2),
        ("\n2|3\n", "\n4|4\n", 5, 4, 4),
    ];
    for (from, to, line, a, b) in cases {
        let message = refusal(edit(base_files(), "Person_knows_Person.csv", from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/Person_knows_Person.csv:{line}: person1id {a} is not below person2id {b}"
            )),
            "{message}"
        );
    }
}

/// A comment replies to exactly one message: both parents set, or neither,
/// is refused with both fields shown.
#[test]
fn a_comment_with_two_parents_or_none_is_refused() {
    let cases = [
        // (from, to, line, replyof_post, replyof_comment)
        ("\n1|3|3|10|\n", "\n1|3|3|10|2\n", 2, "10", "2"),
        ("\n6|1|3|20|\n", "\n6|1|3||\n", 7, "", ""),
    ];
    for (from, to, line, post, comment) in cases {
        let message = refusal(edit(base_files(), "Comment.csv", from, to));
        assert!(
            message.contains(&format!(
                "{TOP}/Comment.csv:{line}: a comment replies to exactly one message, but \
                 replyof_post is {post:?} and replyof_comment is {comment:?}"
            )),
            "{message}"
        );
    }
}

/// A table the selected queries read that never appears is refused.
#[test]
fn a_missing_table_is_refused() {
    let message = refusal(without(base_files(), "Post.csv"));
    assert!(
        message.contains(&format!("the archive has no {TOP}/Post.csv")),
        "{message}"
    );
}

/// A table that appears twice is refused, not read twice.
#[test]
fn a_table_twice_is_refused() {
    let message = refusal(twice(base_files(), "Comment.csv"));
    assert!(
        message.contains(&format!("the archive holds {TOP}/Comment.csv twice")),
        "{message}"
    );
}
