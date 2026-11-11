//! The `add-benchmark` skill (`.claude/skills/add-benchmark/`) cites repo
//! paths and code items. This test checks that each still exists, so a
//! renamed file or function cannot leave the skill pointing at nothing.
//!
//! A backticked token is a repo path when its first `/`-separated segment is
//! a top-level entry of the workspace (`kermit-bench`, `docs`, `CLAUDE.md`,
//! …). A code item is cited as `path/to/file.rs::item` (or
//! `path/to/file.rs::Type::item`): the file must exist and every `::`
//! segment after it must occur in the file as a whole word. Tokens holding
//! whitespace, `<`, `*`, `{` or `YYYY` are commands or placeholders and are
//! skipped, as is anything inside a fenced code block.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the kermit crate sits in the workspace")
        .to_path_buf()
}

/// The names of `root`'s entries, without the build directory.
fn top_level_entries(root: &Path) -> BTreeSet<String> {
    fs::read_dir(root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name != "target")
        .collect()
}

/// A Markdown file's text outside fenced code blocks.
fn prose(markdown: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The text of every single-backtick span.
fn backticked(text: &str) -> impl Iterator<Item = &str> { text.split('`').skip(1).step_by(2) }

fn is_placeholder(token: &str) -> bool {
    token.is_empty()
        || token.chars().any(char::is_whitespace)
        || ["<", "*", "{", "YYYY"]
            .iter()
            .any(|mark| token.contains(mark))
}

/// Whether `word` occurs in `text` with no identifier character either side.
fn contains_word(text: &str, word: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// Every citation in `file` that names a missing path or item.
fn problems(root: &Path, top: &BTreeSet<String>, file: &Path) -> Vec<String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let mut found = Vec::new();
    for token in backticked(&prose(&text)) {
        if is_placeholder(token) {
            continue;
        }
        let (path, items) = match token.split_once(".rs::") {
            | Some((stem, items)) => (format!("{stem}.rs"), items.split("::").collect()),
            | None => (token.trim_end_matches('/').to_string(), Vec::new()),
        };
        if !top.contains(path.split('/').next().unwrap_or_default()) {
            continue;
        }
        let full = root.join(&path);
        if !full.exists() {
            found.push(format!(
                "{}: `{token}`: {path} does not exist",
                file.display()
            ));
            continue;
        }
        if items.is_empty() {
            continue;
        }
        let source = fs::read_to_string(&full).unwrap_or_else(|e| panic!("{path}: {e}"));
        for item in items {
            if !contains_word(&source, item) {
                found.push(format!(
                    "{}: `{token}`: `{item}` does not occur in {path}",
                    file.display()
                ));
            }
        }
    }
    found
}

#[test]
fn every_path_and_item_the_skill_cites_exists() {
    let root = workspace_root();
    let skill = root.join(".claude/skills/add-benchmark");
    let top = top_level_entries(&root);
    let mut files: Vec<PathBuf> = fs::read_dir(&skill)
        .unwrap_or_else(|e| panic!("{}: {e}", skill.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    assert!(
        files.iter().any(|file| file.ends_with("SKILL.md")),
        "{} has no SKILL.md",
        skill.display()
    );
    let found: Vec<String> = files
        .iter()
        .flat_map(|file| problems(&root, &top, file))
        .collect();
    assert!(
        found.is_empty(),
        "the add-benchmark skill cites what does not exist:\n{}",
        found.join("\n")
    );
}

/// The checker itself: it reports a missing file and a missing item, and
/// skips commands, placeholders, fenced code and tokens outside the workspace.
#[test]
fn the_checker_reports_missing_paths_and_items_only() {
    let root = tempfile::tempdir().expect("a temporary directory");
    fs::create_dir(root.path().join("src")).unwrap();
    fs::write(
        root.path().join("src/lib.rs"),
        "pub fn present() {}\npub fn presently() {}\n",
    )
    .unwrap();
    let skill = root.path().join("skill.md");
    fs::write(
        &skill,
        "`src/lib.rs` `src/lib.rs::present` `src/lib.rs::absent` `src/gone.rs`\n`cargo test -p x` \
         `src/<kind>.rs` `elsewhere/x.rs` `src/lib.rs::presen`\n```\n`src/fenced.rs`\n```\n",
    )
    .unwrap();
    let top: BTreeSet<String> = ["src".to_string()].into();

    let found = problems(root.path(), &top, &skill);

    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(
        found[0].contains("`absent` does not occur in src/lib.rs"),
        "{found:#?}"
    );
    assert!(
        found[1].contains("src/gone.rs does not exist"),
        "{found:#?}"
    );
    assert!(
        found[2].contains("`presen` does not occur in src/lib.rs"),
        "{found:#?}"
    );
}
