//! LSQB, the large-scale subgraph query benchmark, over the LDBC SNB social
//! network.
//!
//! The generator reads one pinned `merged-fk` archive (LDBC's
//! `social-network-sf{SF}-merged-fk.tar.zst`, or the `example` archive that
//! kermit embeds) and writes the binary and unary relations LSQB's queries Q1
//! to Q4 read, each query with the count LSQB publishes for it.
//!
//! - `pins`: the digest of every archive, the embedded example, and the
//!   published counts. Nothing in it is fetched or computed at run time.
//! - `schema`: which CSV file feeds which relation, and the four rules, as
//!   data.
//! - `csv`: the row parser of the pipe-delimited files.
//! - [`LsqbSource`]: where the archive comes from.

mod csv;
mod pins;
mod schema;

pub use pins::{archive_sha256, published_count, COUNTS_SOURCE, LDBC_BASE, VENDORED_SHA256};
use {
    crate::{
        generator::{Generated, Generator},
        sink::{RelationSink, RelationWriters},
    },
    anyhow::{bail, Context},
    kermit_bench::{cache::download_verified, LsqbQuery, LsqbScale, QueryDefinition},
    kermit_ds::{RelationHeader, Tuples},
    kermit_rdf::generator::Target,
    schema::{query_description, relations_read_by, rule, Emit, Feed, RelationDef, Table, FEEDS},
    serde::{Deserialize, Serialize},
    std::{
        collections::{BTreeMap, BTreeSet},
        fs::{self, File},
        io::{BufRead, BufReader, Read},
    },
};

/// Where an LSQB archive comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LsqbSource {
    /// The `example` archive embedded in the binary.
    Vendored,
    /// An archive to download, checked against its pinned digest.
    Remote {
        /// Where to download the `.tar.zst` from.
        url: String,
        /// The archive's SHA-256, 64 lowercase hex characters.
        sha256: String,
    },
}

impl LsqbSource {
    /// The source of `scale`'s archive: `Vendored` for `example` (a mirror is
    /// ignored there), otherwise `{base}/{archive_name}` with its pinned
    /// digest, where `base` is `mirror` without trailing `/`s, or
    /// [`LDBC_BASE`].
    pub fn for_scale(scale: LsqbScale, mirror: Option<&str>) -> Self {
        if scale == LsqbScale::Example {
            return Self::Vendored;
        }
        let base = mirror.unwrap_or(LDBC_BASE).trim_end_matches('/');
        Self::Remote {
            url: format!("{base}/{}", archive_name(scale)),
            sha256: archive_sha256(scale).to_string(),
        }
    }
}

/// The archive's file name: `social-network-sf{scale}-merged-fk.tar.zst`.
pub fn archive_name(scale: LsqbScale) -> String {
    format!("social-network-sf{scale}-merged-fk.tar.zst")
}

/// The one top directory every entry of the archive sits under:
/// `social-network-sf{scale}-merged-fk`.
pub fn top_dir(scale: LsqbScale) -> String { format!("social-network-sf{scale}-merged-fk") }

/// Rows buffered per relation before a batch goes to its writer.
pub(crate) const BATCH_ROWS: usize = 65_536;

/// `Comment.csv`'s `replyof_post` and `replyof_comment` columns: a comment
/// replies to exactly one of a post and a comment.
const COMMENT_REPLYOF_POST: usize = 3;
const COMMENT_REPLYOF_COMMENT: usize = 4;

/// LSQB's own `meta.json` fields, flattened beside the common ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsqbExtras {
    /// The scale factor, as `LsqbScale::as_str` writes it.
    pub scale: String,
    /// The URL the archive was fetched from, or `vendored`.
    pub source: String,
    /// The SHA-256 of the archive read, whichever its source.
    pub archive_sha256: String,
    /// The data rows of each CSV file read (the header excluded), by file
    /// name (`Comment.csv`). Only the tables a chosen relation reads appear.
    pub input_rows: BTreeMap<String, u64>,
    /// Where the published counts come from.
    pub counts_source: String,
}

/// Generates an LSQB benchmark: the binary and unary relations the selected
/// queries read, streamed in one pass over the archive, and up to four
/// queries, each with LSQB's published count as `expected`.
#[derive(Debug)]
pub struct LsqbGenerator<'a> {
    target: Target<'a>,
    scale: LsqbScale,
    source: LsqbSource,
    /// Already defaulted to all four when the caller gave none.
    queries: Vec<LsqbQuery>,
}

impl<'a> LsqbGenerator<'a> {
    /// `queries: None` means [`LsqbQuery::ALL`].
    pub fn new(
        target: Target<'a>, scale: LsqbScale, source: LsqbSource, queries: Option<&[LsqbQuery]>,
    ) -> Self {
        Self {
            target,
            scale,
            source,
            queries: queries.map_or_else(|| LsqbQuery::ALL.to_vec(), <[LsqbQuery]>::to_vec),
        }
    }

    /// Streams `archive` (a zstd-compressed tar) through the feeds of
    /// `relations`, with every relation's writer open at once, and finishes
    /// the writers. Returns the data rows read from each CSV file.
    ///
    /// A table is read only when a chosen relation reads it, and an entry
    /// that is not a regular file of the right path (the directory, a
    /// `.gitignore`, a table no chosen relation reads) is read past.
    fn stream<R: Read>(
        &self, archive: R, relations: &[&RelationDef], headers: &[RelationHeader],
        sink: &mut RelationSink,
    ) -> anyhow::Result<BTreeMap<String, u64>> {
        let top = top_dir(self.scale);

        // Every (relation index, feed) pair a chosen relation takes.
        let feeds: Vec<(usize, &Feed)> = FEEDS
            .iter()
            .filter_map(|feed| {
                relations
                    .iter()
                    .position(|relation| relation.name == feed.relation)
                    .map(|at| (at, feed))
            })
            .collect();
        let needed: BTreeSet<Table> = feeds.iter().map(|(_, feed)| feed.table).collect();
        let mut buffers: Vec<Tuples> = relations
            .iter()
            .map(|relation| Tuples::with_capacity(relation.columns.len(), BATCH_ROWS))
            .collect();

        let mut writers = sink.open_many(headers)?;
        let decoder = zstd::Decoder::new(archive).context("starting the zstd decompressor")?;
        let mut tar = tar::Archive::new(decoder);
        let mut seen = BTreeSet::new();
        let mut input_rows = BTreeMap::new();
        for entry in tar.entries().context("reading the archive")? {
            let mut entry = entry.context("reading an archive entry")?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry
                .path()
                .context("reading an archive entry's path")?
                .to_string_lossy()
                .into_owned();
            let Some(table) = table_at(&top, &path) else {
                continue;
            };
            if !needed.contains(&table) {
                continue;
            }
            if !seen.insert(table) {
                bail!("the archive holds {path} twice");
            }
            let table_feeds: Vec<(usize, &Feed)> = feeds
                .iter()
                .filter(|(_, feed)| feed.table == table)
                .copied()
                .collect();
            let rows = read_table(
                &path,
                table,
                BufReader::new(&mut entry),
                &table_feeds,
                &mut buffers,
                &mut writers,
            )?;
            input_rows.insert(table.file_name().to_string(), rows);
        }
        if let Some(missing) = needed.iter().find(|table| !seen.contains(table)) {
            bail!("the archive has no {top}/{}", missing.file_name());
        }

        for (at, buffer) in buffers.iter_mut().enumerate() {
            if !buffer.is_empty() {
                flush(&mut writers, at, buffer)?;
            }
        }
        writers.finish()?;
        Ok(input_rows)
    }
}

impl Generator for LsqbGenerator<'_> {
    type Extras = LsqbExtras;

    const KIND: &'static str = "lsqb";

    fn target(&self) -> Target<'_> { self.target }

    fn generate(&self, sink: &mut RelationSink) -> anyhow::Result<Generated<LsqbExtras>> {
        let relations = relations_read_by(&self.queries);
        let headers: Vec<RelationHeader> =
            relations.iter().map(|relation| relation.header()).collect();

        let (input_rows, source, archive_sha256) = match &self.source {
            | LsqbSource::Vendored => {
                let rows = self.stream(pins::VENDORED_EXAMPLE, &relations, &headers, sink)?;
                (
                    rows,
                    "vendored".to_string(),
                    pins::VENDORED_SHA256.to_string(),
                )
            },
            | LsqbSource::Remote {
                url,
                sha256,
            } => {
                let dest = sink.raw_dir()?.join(archive_name(self.scale));
                download_verified(url, &dest, sha256)
                    .with_context(|| format!("downloading {url}"))?;
                let file =
                    File::open(&dest).with_context(|| format!("opening {}", dest.display()))?;
                let rows = self.stream(file, &relations, &headers, sink)?;
                // Only a finished generation deletes the archive: a failed one
                // leaves it for inspection, and `run` writes no `meta.json`.
                fs::remove_file(&dest).with_context(|| format!("deleting {}", dest.display()))?;
                (rows, url.clone(), sha256.clone())
            },
        };

        let queries = self
            .queries
            .iter()
            .map(|&query| QueryDefinition {
                name: query.name().to_string(),
                description: query_description(query).to_string(),
                query: rule(query).to_string(),
                expected: Some(pins::published_count(self.scale, query)),
            })
            .collect();

        Ok(Generated {
            description: format!(
                "LSQB at SF {} over the LDBC SNB social network (merged-fk): {} relations; each \
                 query counts homomorphisms",
                self.scale,
                relations.len()
            ),
            queries,
            extras: LsqbExtras {
                scale: self.scale.as_str().to_string(),
                source,
                archive_sha256,
                input_rows,
                counts_source: pins::COUNTS_SOURCE.to_string(),
            },
        })
    }
}

/// The table whose file is `<top>/<Table>.csv`, if `path` is one.
fn table_at(top: &str, path: &str) -> Option<Table> {
    let file = path.strip_prefix(top)?.strip_prefix('/')?;
    Table::ALL
        .into_iter()
        .find(|table| table.file_name() == file)
}

/// Reads one table's CSV file, `entry` being its archive path: checks the
/// header, then parses each row, checks it and appends the tuples of every
/// feed to its relation's buffer, flushing a buffer at [`BATCH_ROWS`].
/// Returns the data rows read.
///
/// Lines end at `\n` only; a `\r` stays in its field, so an id that carries
/// one fails to parse. The last line needs no newline. Line numbers count
/// from 1, the header being line 1.
fn read_table<R: BufRead>(
    entry: &str, table: Table, mut reader: R, feeds: &[(usize, &Feed)], buffers: &mut [Tuples],
    writers: &mut RelationWriters<'_>,
) -> anyhow::Result<u64> {
    let columns: Vec<&str> = table.header().split('|').collect();
    let mut line = Vec::new();

    reader
        .read_until(b'\n', &mut line)
        .with_context(|| format!("{entry}:1: reading the header"))?;
    strip_newline(&mut line);
    // Lossy decoding is sound: U+FFFD is a non-digit, so it can only fail a
    // comparison or an id parse, never pass one.
    csv::check_header(entry, table, &String::from_utf8_lossy(&line))?;

    let mut line_no = 1;
    // The fields of one line borrow that line, which the next one overwrites,
    // so the vector's allocation is handed through `recycle` between lines.
    let mut spare: Vec<&'static str> = Vec::with_capacity(table.width());
    // The ids parsed from the current row, so no column is parsed twice.
    let mut ids: Vec<Option<usize>> = vec![None; table.width()];
    loop {
        line.clear();
        let read = reader
            .read_until(b'\n', &mut line)
            .with_context(|| format!("{entry}:{}: reading the line", line_no + 1))?;
        if read == 0 {
            break;
        }
        line_no += 1;
        strip_newline(&mut line);
        // A non-UTF-8 byte becomes U+FFFD, a non-digit: in an id field it fails
        // `parse_id`; in a column that is only counted it is accepted.
        let text = String::from_utf8_lossy(&line);
        let mut fields: Vec<&str> = spare;
        csv::split_row(entry, line_no, &text, table.width(), &mut fields)?;
        let mut row = Row::new(entry, line_no, &columns, &fields, &mut ids);
        check_row(table, &mut row)?;
        for &(at, feed) in feeds {
            emit_row(&mut row, &feed.emit, &mut buffers[at])?;
            if buffers[at].len() >= BATCH_ROWS {
                flush(writers, at, &mut buffers[at])?;
            }
        }
        spare = recycle(fields);
    }
    Ok(line_no - 1)
}

/// Removes the one `\n` that ends a line, and nothing else.
fn strip_newline(line: &mut Vec<u8>) {
    if line.last() == Some(&b'\n') {
        line.pop();
    }
}

/// Empties `fields` and returns its allocation for the next line's borrows.
fn recycle(mut fields: Vec<&str>) -> Vec<&'static str> {
    fields.clear();
    fields
        .into_iter()
        .map(|_| -> &'static str { unreachable!("the vector is empty") })
        .collect()
}

/// One row of a table: its fields, and the ids parsed from them so far. The
/// checks and every feed of the row share it, so a column is parsed at most
/// once however many of them read it.
struct Row<'a> {
    entry: &'a str,
    line_no: u64,
    columns: &'a [&'a str],
    fields: &'a [&'a str],
    /// `ids[c]` is column `c`'s id once it has been parsed.
    ids: &'a mut [Option<usize>],
}

impl<'a> Row<'a> {
    /// A row with no id parsed yet; `ids` is reset and needs one slot per
    /// column.
    fn new(
        entry: &'a str, line_no: u64, columns: &'a [&'a str], fields: &'a [&'a str],
        ids: &'a mut [Option<usize>],
    ) -> Self {
        ids.fill(None);
        Self {
            entry,
            line_no,
            columns,
            fields,
            ids,
        }
    }

    /// The id in `column`, parsed on first use (non-empty, all digits).
    fn id(&mut self, column: usize) -> anyhow::Result<usize> {
        if let Some(id) = self.ids[column] {
            return Ok(id);
        }
        let id = csv::parse_id(
            self.entry,
            self.line_no,
            self.columns[column],
            self.fields[column],
        )?;
        self.ids[column] = Some(id);
        Ok(id)
    }
}

/// The checks that depend on a row's table: a comment replies to exactly one
/// message, and `knows` lists each unordered pair once, smaller id first.
fn check_row(table: Table, row: &mut Row<'_>) -> anyhow::Result<()> {
    let (entry, line_no) = (row.entry, row.line_no);
    match table {
        | Table::Comment => {
            let post = row.fields[COMMENT_REPLYOF_POST];
            let comment = row.fields[COMMENT_REPLYOF_COMMENT];
            if post.is_empty() == comment.is_empty() {
                bail!(
                    "{entry}:{line_no}: a comment replies to exactly one message, but \
                     replyof_post is {post:?} and replyof_comment is {comment:?}"
                );
            }
        },
        | Table::PersonKnowsPerson => {
            let a = row.id(0)?;
            let b = row.id(1)?;
            if a >= b {
                bail!("{entry}:{line_no}: person1id {a} is not below person2id {b}");
            }
        },
        | _ => {},
    }
    Ok(())
}

/// Appends the tuples `emit` makes of one row. Every column it reads is
/// required, except the `to` of a `PairIfSet`, which is read only when set.
fn emit_row(row: &mut Row<'_>, emit: &Emit, out: &mut Tuples) -> anyhow::Result<()> {
    match *emit {
        | Emit::Unary {
            column,
        } => out.push(&[row.id(column)?]),
        | Emit::Pair {
            from,
            to,
        } => out.push(&[row.id(from)?, row.id(to)?]),
        | Emit::PairBothWays {
            from,
            to,
        } => {
            let (a, b) = (row.id(from)?, row.id(to)?);
            out.push(&[a, b]);
            out.push(&[b, a]);
        },
        | Emit::PairIfSet {
            from,
            to,
        } => {
            if !row.fields[to].is_empty() {
                out.push(&[row.id(from)?, row.id(to)?]);
            }
        },
    }
    Ok(())
}

/// Writes `buffer` to relation `at`'s writer and empties it.
fn flush(writers: &mut RelationWriters<'_>, at: usize, buffer: &mut Tuples) -> anyhow::Result<()> {
    writers.write_batch(at, buffer)?;
    *buffer = Tuples::with_capacity(buffer.arity(), BATCH_ROWS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use {super::*, kermit_bench::LsqbScale};

    const ARCHIVE_SF0_1: &str = "social-network-sf0.1-merged-fk.tar.zst";

    #[test]
    fn example_is_vendored_and_a_mirror_is_ignored() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, None),
            LsqbSource::Vendored
        );
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Example, Some("http://127.0.0.1:1")),
            LsqbSource::Vendored
        );
    }

    #[test]
    fn a_remote_scale_reads_ldbcs_host_and_its_pinned_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf0_1, None),
            LsqbSource::Remote {
                url: format!("https://datasets.ldbcouncil.org/lsqb/{ARCHIVE_SF0_1}"),
                sha256: archive_sha256(LsqbScale::Sf0_1).to_string(),
            }
        );
        for scale in LsqbScale::ALL.into_iter().skip(1) {
            let LsqbSource::Remote {
                url,
                sha256,
            } = LsqbSource::for_scale(scale, None)
            else {
                panic!("{scale} must be remote");
            };
            assert_eq!(url, format!("{LDBC_BASE}/{}", archive_name(scale)));
            assert_eq!(sha256, archive_sha256(scale));
        }
    }

    #[test]
    fn a_mirror_replaces_the_host_and_keeps_the_digest() {
        assert_eq!(
            LsqbSource::for_scale(LsqbScale::Sf1, Some("http://127.0.0.1:8080/lsqb")),
            LsqbSource::Remote {
                url: "http://127.0.0.1:8080/lsqb/social-network-sf1-merged-fk.tar.zst".to_string(),
                sha256: archive_sha256(LsqbScale::Sf1).to_string(),
            }
        );
    }

    #[test]
    fn trailing_slashes_on_a_mirror_are_trimmed() {
        for mirror in ["http://m:1/", "http://m:1//", "http://m:1"] {
            let LsqbSource::Remote {
                url, ..
            } = LsqbSource::for_scale(LsqbScale::Sf0_1, Some(mirror))
            else {
                panic!("SF 0.1 must be remote");
            };
            assert_eq!(url, format!("http://m:1/{ARCHIVE_SF0_1}"), "{mirror}");
        }
    }

    #[test]
    fn archive_and_top_dir_names_follow_the_scale() {
        assert_eq!(archive_name(LsqbScale::Sf0_1), ARCHIVE_SF0_1);
        assert_eq!(top_dir(LsqbScale::Sf0_1), "social-network-sf0.1-merged-fk");
        assert_eq!(
            archive_name(LsqbScale::Example),
            "social-network-sfexample-merged-fk.tar.zst"
        );
        assert_eq!(top_dir(LsqbScale::Sf300), "social-network-sf300-merged-fk");
    }
}

#[cfg(test)]
mod generate_tests {
    use {
        super::*,
        crate::sink::RelationSink,
        kermit_ds::{RelationHeader, Tuples},
        schema::{Emit, Feed, Table},
        std::fmt::Write as _,
    };

    /// Table `Person_knows_Person` feeding `person_knows_person` both ways.
    const KNOWS: Feed = Feed {
        table: Table::PersonKnowsPerson,
        relation: "person_knows_person",
        emit: Emit::PairBothWays {
            from: 0,
            to: 1,
        },
    };

    /// Reads `text` as `Person_knows_Person.csv` named `k.csv`. Returns the
    /// result, the rows still buffered, and the rows the relation holds once
    /// the buffer is flushed and the writer finished (0 after an error).
    fn read_knows(text: &str) -> (anyhow::Result<u64>, usize, u64) {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let header = RelationHeader::new("person_knows_person", vec![
            "person1".to_string(),
            "person2".to_string(),
        ]);
        let mut writers = sink.open_many(std::slice::from_ref(&header)).unwrap();
        let feeds = [(0, &KNOWS)];
        let mut buffers = [Tuples::with_capacity(2, BATCH_ROWS)];
        let result = read_table(
            "k.csv",
            Table::PersonKnowsPerson,
            text.as_bytes(),
            &feeds,
            &mut buffers,
            &mut writers,
        );
        let buffered = buffers[0].len();
        if result.is_err() {
            return (result, buffered, 0);
        }
        flush(&mut writers, 0, &mut buffers[0]).unwrap();
        writers.finish().unwrap();
        let written = sink.records()[0].rows;
        (result, buffered, written)
    }

    fn knows_csv(rows: &str) -> String { format!("{}\n{rows}", Table::PersonKnowsPerson.header()) }

    #[test]
    fn a_batch_is_flushed_when_the_buffer_reaches_batch_rows() {
        let mut text = knows_csv("");
        for k in 1..=40_000_u64 {
            writeln!(text, "{k}|{}", k + 1).unwrap();
        }
        let (result, buffered, written) = read_knows(&text);
        assert_eq!(result.unwrap(), 40_000);
        // 32,768 rows give 65,536 tuples, one flush; the other 7,232 rows wait.
        assert_eq!(buffered, 14_464);
        assert_eq!(written, 80_000);
    }

    #[test]
    fn the_last_line_needs_no_newline_and_an_empty_table_has_no_rows() {
        let (result, buffered, written) = read_knows(&knows_csv("1|2\n3|4"));
        assert_eq!(result.unwrap(), 2);
        assert_eq!((buffered, written), (4, 4));
        let (result, buffered, written) = read_knows(&knows_csv(""));
        assert_eq!(result.unwrap(), 0);
        assert_eq!((buffered, written), (0, 0));
    }

    #[test]
    fn a_carriage_return_is_not_stripped() {
        let (result, ..) = read_knows(&knows_csv("1|2\r\n"));
        let message = result.unwrap_err().to_string();
        assert!(message.starts_with("k.csv:2: "), "{message}");
        assert!(message.contains("person2id"), "{message}");
    }

    #[test]
    fn an_empty_file_has_no_header() {
        let (result, ..) = read_knows("");
        let message = result.unwrap_err().to_string();
        assert!(message.starts_with("k.csv: header is \"\""), "{message}");
    }

    #[test]
    fn knows_must_list_each_pair_with_the_smaller_id_first() {
        for row in ["2|1", "3|3"] {
            let (result, ..) = read_knows(&knows_csv(&format!("{row}\n")));
            let (a, b) = row.split_once('|').unwrap();
            assert_eq!(
                result.unwrap_err().to_string(),
                format!("k.csv:2: person1id {a} is not below person2id {b}")
            );
        }
    }

    #[test]
    fn a_comment_replies_to_exactly_one_message() {
        let comment = |post: &str, reply: &str| {
            let (columns, fields) = (["a", "b", "c", "d", "e"], ["1", "2", "3", post, reply]);
            let mut ids = [None; 5];
            check_row(
                Table::Comment,
                &mut Row::new("c.csv", 7, &columns, &fields, &mut ids),
            )
        };
        assert!(comment("10", "").is_ok());
        assert!(comment("", "2").is_ok());
        assert_eq!(
            comment("10", "2").unwrap_err().to_string(),
            "c.csv:7: a comment replies to exactly one message, but replyof_post is \"10\" and \
             replyof_comment is \"2\""
        );
        assert_eq!(
            comment("", "").unwrap_err().to_string(),
            "c.csv:7: a comment replies to exactly one message, but replyof_post is \"\" and \
             replyof_comment is \"\""
        );
    }

    #[test]
    fn rows_of_other_tables_are_not_checked_for_replies() {
        let (columns, fields) = (["a", "b", "c", "d"], ["10", "2", "1", ""]);
        let mut ids = [None; 4];
        let mut row = Row::new("p.csv", 2, &columns, &fields, &mut ids);
        assert!(check_row(Table::Post, &mut row).is_ok());
    }

    #[test]
    fn emit_writes_what_each_kind_says() {
        let columns = ["id", "other"];
        let mut out = Tuples::new(2);
        let mut push = |emit: Emit, fields: &[&str]| {
            let mut ids = [None; 2];
            emit_row(
                &mut Row::new("e.csv", 5, &columns, fields, &mut ids),
                &emit,
                &mut out,
            )
        };
        push(
            Emit::Pair {
                from: 1,
                to: 0,
            },
            &["7", "8"],
        )
        .unwrap();
        push(
            Emit::PairBothWays {
                from: 0,
                to: 1,
            },
            &["1", "2"],
        )
        .unwrap();
        push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["3", ""],
        )
        .unwrap();
        push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["4", "5"],
        )
        .unwrap();
        assert_eq!(out.to_vecs(), [vec![8, 7], vec![1, 2], vec![2, 1], vec![
            4, 5
        ]]);

        let mut unary = Tuples::new(1);
        let mut ids = [None; 2];
        emit_row(
            &mut Row::new("e.csv", 5, &columns, &["9", ""], &mut ids),
            &Emit::Unary {
                column: 0,
            },
            &mut unary,
        )
        .unwrap();
        assert_eq!(unary.to_vecs(), [vec![9]]);
    }

    #[test]
    fn emit_refuses_an_empty_required_field_and_a_set_optional_one_that_is_no_id() {
        let columns = ["id", "other"];
        let mut out = Tuples::new(2);
        let mut push = |emit: Emit, fields: &[&str]| {
            let mut ids = [None; 2];
            emit_row(
                &mut Row::new("e.csv", 5, &columns, fields, &mut ids),
                &emit,
                &mut out,
            )
        };
        let required = push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["", "2"],
        );
        assert_eq!(
            required.unwrap_err().to_string(),
            "e.csv:5: column id is empty"
        );
        let both = push(
            Emit::Pair {
                from: 0,
                to: 1,
            },
            &["1", ""],
        );
        assert_eq!(
            both.unwrap_err().to_string(),
            "e.csv:5: column other is empty"
        );
        let optional = push(
            Emit::PairIfSet {
                from: 0,
                to: 1,
            },
            &["1", "x"],
        );
        assert_eq!(
            optional.unwrap_err().to_string(),
            "e.csv:5: column other is \"x\", not an id"
        );
        assert_eq!(out.len(), 0);
    }
}
