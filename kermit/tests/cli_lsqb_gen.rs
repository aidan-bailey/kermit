//! CLI end-to-end for LSQB: `bench gen lsqb` on the vendored example, and its
//! `--lsqb-mirror` / `KERMIT_LSQB_MIRROR` against a loopback HTTP server. No
//! network is used.
//!
//! `XDG_CACHE_HOME`, `KERMIT_WORKSPACE` and `CRITERION_HOME` point at temp
//! dirs, so the shared cache, the real `benchmarks/` and Criterion's output
//! are never touched. Linux only, as the other CLI tests that set
//! `XDG_CACHE_HOME`.
//!
//! The server records the path of every request, so a test can tell which
//! archive a mirror was asked for.

use {
    kermit_bench::{BenchmarkDefinition, LsqbScale},
    kermit_generate::lsqb::{archive_sha256, COUNTS_SOURCE, VENDORED_SHA256},
    std::{
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        process::{Command, Output},
        sync::{Arc, Mutex},
    },
    tempfile::TempDir,
};

/// The path a mirror is asked for at SF 0.1.
const ARCHIVE_PATH: &str = "/social-network-sf0.1-merged-fk.tar.zst";

fn kermit_bin() -> PathBuf { PathBuf::from(env!("CARGO_BIN_EXE_kermit")) }

fn skip_unsupported() -> bool {
    if cfg!(not(target_os = "linux")) {
        eprintln!("skipping cli_lsqb_gen test: XDG_CACHE_HOME needs Linux");
        return true;
    }
    false
}

/// A loopback HTTP server that answers every request with the same body and
/// records each request's path.
struct Server {
    base: String,
    paths: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Binds a loopback port and serves `body` from detached threads that end
    /// with the test process.
    fn start(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&paths);
        let body: Arc<[u8]> = body.into();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = Arc::clone(&seen);
                let body = Arc::clone(&body);
                std::thread::spawn(move || respond(stream, &seen, &body));
            }
        });
        Self {
            base,
            paths,
        }
    }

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

/// Three temp dirs: the cache root, the workspace and Criterion's home.
struct Sandbox {
    cache: TempDir,
    workspace: TempDir,
    criterion: TempDir,
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self {
            cache: tempfile::tempdir().unwrap(),
            workspace: tempfile::tempdir().unwrap(),
            criterion: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(sandbox.workspace.path().join("benchmarks")).unwrap();
        sandbox
    }

    /// `<cache>/kermit/benchmarks/<name>`, where the binary keeps a benchmark.
    fn cache_subdir(&self, name: &str) -> PathBuf {
        self.cache.path().join("kermit/benchmarks").join(name)
    }

    /// A `kermit` command inside the sandbox, with no mirror in its
    /// environment unless the test sets one.
    fn kermit(&self) -> Command {
        let mut command = Command::new(kermit_bin());
        command
            .env("RUST_BACKTRACE", "0")
            .env("RUST_LIB_BACKTRACE", "0")
            .env("XDG_CACHE_HOME", self.cache.path())
            .env("KERMIT_WORKSPACE", self.workspace.path())
            .env("CRITERION_HOME", self.criterion.path())
            .env_remove("KERMIT_LSQB_MIRROR")
            // Reach the loopback server directly and nothing else: the proxies
            // name a closed port, so a command that ignored its mirror and went
            // for the real archive would fail at once instead of downloading.
            .env("HTTPS_PROXY", "http://127.0.0.1:9")
            .env("HTTP_PROXY", "http://127.0.0.1:9")
            .env("NO_PROXY", "127.0.0.1")
            .env("no_proxy", "127.0.0.1");
        command
    }

    /// `bench gen lsqb --scale <scale> --tag t <extra…>`.
    fn gen_lsqb(&self, scale: &str, extra: &[&str]) -> Output {
        self.kermit()
            .args(["bench", "gen", "lsqb", "--scale", scale, "--tag", "t"])
            .args(extra)
            .output()
            .unwrap()
    }
}

/// Everything a process printed.
fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The names in `dir`, sorted; empty when it does not exist.
fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// A mirror that served the wrong bytes: the run failed on the pinned SF 0.1
/// digest after one request for the archive's path, and left nothing a
/// benchmark could be read from (`prepare` created the directory, but there is
/// no `meta.json` and no `benchmark.yml`, and `raw/` holds no archive and no
/// `.part`).
fn assert_refused_on_the_digest(sandbox: &Sandbox, server: &Server, output: &Output) {
    let text = combined(output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("integrity check failed"), "{text}");
    assert!(
        text.contains(archive_sha256(LsqbScale::Sf0_1)),
        "the pinned digest is named: {text}"
    );
    assert_eq!(server.requested(), [ARCHIVE_PATH], "{text}");

    let dir = sandbox.cache_subdir("lsqb-sf0.1-t");
    assert!(
        !dir.join("meta.json").exists(),
        "a failed run is not a cache"
    );
    assert!(!dir.join("benchmark.yml").exists());
    let raw = file_names(&dir.join("raw"));
    assert!(
        raw.iter()
            .all(|name| !name.ends_with(".tar.zst") && !name.ends_with(".part")),
        "raw/ holds {raw:?}"
    );
}

/// `bench gen lsqb --scale example` reads the embedded archive (no network),
/// writes `lsqb-sfexample-t` with its 17 relations, `benchmark.yml` and
/// `meta.json`, and records the published counts and where they come from.
#[test]
fn bench_gen_lsqb_example_writes_a_cache() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();

    let output = sandbox.gen_lsqb("example", &[]);
    let text = combined(&output);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("[gen lsqb] wrote"), "{text}");
    assert!(text.contains("lsqb-sfexample-t"), "{text}");
    assert!(text.contains("relations=17, queries=4"), "{text}");

    let dir = sandbox.cache_subdir("lsqb-sfexample-t");
    for file in [
        "benchmark.yml",
        "meta.json",
        "country.parquet",
        "person_knows_person.parquet",
        "person_likes_message.parquet",
    ] {
        assert!(
            dir.join(file).is_file(),
            "{file} missing from {}",
            dir.display()
        );
    }
    let meta = read_json(&dir.join("meta.json"));
    assert_eq!(meta["kind"], "lsqb");
    assert_eq!(meta["tag"], "t");
    assert_eq!(meta["relation_count"], 17);
    assert_eq!(meta["scale"], "example");
    assert_eq!(meta["source"], "vendored");
    assert_eq!(meta["archive_sha256"], VENDORED_SHA256);
    assert_eq!(meta["counts_source"], COUNTS_SOURCE);
    assert!(
        meta.get("spec_hash").is_none_or(|hash| hash.is_null()),
        "an imperative run records no spec hash: {meta}"
    );

    let yaml = fs::read_to_string(dir.join("benchmark.yml")).unwrap();
    let bench: BenchmarkDefinition = serde_yaml::from_str(&yaml).unwrap();
    let counts: Vec<(String, Option<u64>)> = bench
        .queries
        .into_iter()
        .map(|q| (q.name, q.expected))
        .collect();
    let want: Vec<(String, Option<u64>)> = [("q1", 8), ("q2", 3), ("q3", 6), ("q4", 8)]
        .into_iter()
        .map(|(name, count)| (name.to_string(), Some(count)))
        .collect();
    assert_eq!(counts, want);
}

/// `--lsqb-mirror` redirects the download to the mirror, and the pinned digest
/// is still checked: a mirror serving other bytes fails on it.
#[test]
fn a_mirror_serving_the_wrong_bytes_fails_on_the_digest() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let server = Server::start(b"these bytes are not an archive".to_vec());

    let output = sandbox.gen_lsqb("0.1", &["--lsqb-mirror", &server.base]);
    assert_refused_on_the_digest(&sandbox, &server, &output);
}

/// `KERMIT_LSQB_MIRROR` is the flag's environment fallback, and a trailing
/// `/` on the base does not double the slash in the requested path.
#[test]
fn the_mirror_environment_variable_is_read() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();
    let server = Server::start(b"these bytes are not an archive".to_vec());

    let output = sandbox
        .kermit()
        .env("KERMIT_LSQB_MIRROR", format!("{}/", server.base))
        .args(["bench", "gen", "lsqb", "--scale", "0.1", "--tag", "t"])
        .output()
        .unwrap();
    assert_refused_on_the_digest(&sandbox, &server, &output);
}

/// A mirror that is not `http://` or `https://` is refused by the preflight,
/// which exits 1 naming the flag before any file or directory exists.
#[test]
fn a_mirror_that_is_not_http_is_refused() {
    if skip_unsupported() {
        return;
    }
    let sandbox = Sandbox::new();

    let output = sandbox.gen_lsqb("0.1", &["--lsqb-mirror", "ftp://x"]);
    let text = combined(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("--lsqb-mirror \"ftp://x\" must start with http:// or https://"),
        "{text}"
    );
    assert!(
        !sandbox.cache_subdir("lsqb-sf0.1-t").exists(),
        "the preflight creates no directory"
    );
}
