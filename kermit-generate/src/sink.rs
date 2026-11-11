//! Writing a generator's relations: [`RelationSink`] and its records.

use {
    anyhow::{bail, Context},
    kermit_bench::cache::sha256_hex,
    kermit_ds::{ParquetWriter, RelationHeader, Tuples},
    serde::{Deserialize, Serialize},
    std::path::{Path, PathBuf},
};

/// What the sink recorded about one finished relation file. `benchmark.yml`
/// and `meta.json` are both built from these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationRecord {
    /// The relation's name, which is also its file stem.
    pub name: String,
    /// The attribute names, in column order.
    pub columns: Vec<String>,
    /// The number of rows written.
    pub rows: u64,
    /// The SHA-256 of `<name>.parquet`, in the encoding `bench fetch`
    /// compares against: 64 lowercase hex characters.
    pub sha256: String,
}

/// Where a generator writes its relations: `<out_dir>/<name>.parquet`,
/// one file per relation.
///
/// Each file is written by `kermit_ds::ParquetWriter`, so it appears under
/// its real name only when complete, and its bytes do not depend on how the
/// generator batched its rows. The sink hashes every finished file and keeps
/// a [`RelationRecord`] of it, in write order.
#[derive(Debug)]
pub struct RelationSink {
    out_dir: PathBuf,
    records: Vec<RelationRecord>,
}

impl RelationSink {
    /// An empty sink over `out_dir`, which must exist.
    pub(crate) fn new(out_dir: &Path) -> Self {
        Self {
            out_dir: out_dir.to_path_buf(),
            records: Vec::new(),
        }
    }

    /// Starts the relation `header` names, to be filled batch by batch.
    ///
    /// Only one relation can be open at a time: the writer borrows the sink.
    /// [`open_many`](Self::open_many) opens several at once.
    ///
    /// # Errors
    ///
    /// Fails, before creating any file, if the name does not match
    /// `[a-z][a-z0-9_]*` or a relation of that name was already written. The
    /// lowercase rule is stricter than the Datalog parser's identifiers. It
    /// also fails if `ParquetWriter::create` does, e.g. for a positional
    /// header.
    pub fn open(&mut self, header: &RelationHeader) -> anyhow::Result<RelationWriter<'_>> {
        let name = header.name();
        self.check_unwritten(name)?;
        let path = self.out_dir.join(format!("{name}.parquet"));
        let writer = ParquetWriter::create(&path, header)
            .with_context(|| format!("creating the relation {name:?} at {}", path.display()))?;
        Ok(RelationWriter {
            sink: self,
            part: OpenRelation {
                writer,
                header: header.clone(),
                path,
            },
        })
    }

    /// Checks that `name` is a well-formed relation name that no finished
    /// relation uses yet. The one set of checks `open` and `open_many` share.
    fn check_unwritten(&self, name: &str) -> anyhow::Result<()> {
        check_relation_name(name)?;
        if self.records.iter().any(|record| record.name == name) {
            bail!("the relation {name:?} was already written");
        }
        Ok(())
    }

    /// Starts every relation `headers` names, all open at once, so that one
    /// pass over a source can feed them all. `RelationWriters::write_batch`
    /// takes the index of the header whose relation a batch extends.
    ///
    /// # Errors
    ///
    /// Fails, before creating any file, on a name that does not match
    /// `[a-z][a-z0-9_]*`, a name already written, or a name repeated within
    /// `headers` (`the relation {name:?} is named twice`). It also fails if
    /// `ParquetWriter::create` does for any header, e.g. a positional one;
    /// the files already started are then removed.
    pub fn open_many(&mut self, headers: &[RelationHeader]) -> anyhow::Result<RelationWriters<'_>> {
        for (index, header) in headers.iter().enumerate() {
            let name = header.name();
            self.check_unwritten(name)?;
            if headers[..index]
                .iter()
                .any(|earlier| earlier.name() == name)
            {
                bail!("the relation {name:?} is named twice");
            }
        }
        let mut parts = Vec::with_capacity(headers.len());
        for header in headers {
            let name = header.name();
            let path = self.out_dir.join(format!("{name}.parquet"));
            let writer = ParquetWriter::create(&path, header)
                .with_context(|| format!("creating the relation {name:?} at {}", path.display()))?;
            parts.push(OpenRelation {
                writer,
                header: header.clone(),
                path,
            });
        }
        Ok(RelationWriters {
            sink: self,
            parts,
        })
    }

    /// Writes a whole relation: [`open`](Self::open), one batch, and
    /// [`finish`](RelationWriter::finish).
    pub fn write(&mut self, header: &RelationHeader, tuples: &Tuples) -> anyhow::Result<()> {
        let mut writer = self.open(header)?;
        writer.write_batch(tuples)?;
        writer.finish()
    }

    /// `<out_dir>/raw/`, for a generator's raw artifacts (a downloaded
    /// file, say). Created on the first call.
    pub fn raw_dir(&self) -> anyhow::Result<PathBuf> {
        let dir = self.out_dir.join("raw");
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(dir)
    }

    /// The relations finished so far, in write order.
    pub fn records(&self) -> &[RelationRecord] { &self.records }

    /// The records, once the generator is done.
    pub(crate) fn into_records(self) -> Vec<RelationRecord> { self.records }
}

/// A relation being written batch by batch; see [`RelationSink::open`].
///
/// A writer dropped without [`finish`](Self::finish) records nothing and
/// leaves no file behind.
pub struct RelationWriter<'a> {
    sink: &'a mut RelationSink,
    part: OpenRelation,
}

impl RelationWriter<'_> {
    /// Appends `batch`'s rows. Batch boundaries do not show in the file,
    /// and an empty batch is a no-op at any arity.
    ///
    /// # Errors
    ///
    /// Fails as `ParquetWriter::write_batch` does: on a non-empty batch
    /// whose arity is not the header's, a value above `i64::MAX`, or more
    /// than `RowId::MAX` rows in total. After an error the writer refuses
    /// further batches.
    pub fn write_batch(&mut self, batch: &Tuples) -> anyhow::Result<()> {
        self.part.write_batch(batch)
    }

    /// Finishes the file, hashes it and records it in the sink.
    pub fn finish(self) -> anyhow::Result<()> {
        let Self {
            sink,
            part,
        } = self;
        sink.records.push(part.finish()?);
        Ok(())
    }
}

/// Shows the relation and its `ParquetWriter`, but not the sink it borrows.
impl std::fmt::Debug for RelationWriter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RelationWriter")
            .field("relation", &self.part.header.name())
            .field("writer", &self.part.writer)
            .finish_non_exhaustive()
    }
}

/// One relation being written: its writer, its header and its final path.
/// [`RelationWriter`] holds one, and [`RelationWriters`] one per relation.
struct OpenRelation {
    writer: ParquetWriter,
    header: RelationHeader,
    path: PathBuf,
}

impl OpenRelation {
    /// Appends `batch`'s rows; see `RelationWriter::write_batch`.
    fn write_batch(&mut self, batch: &Tuples) -> anyhow::Result<()> {
        self.writer.write_batch(batch).with_context(|| {
            format!(
                "writing the relation {:?} to {}",
                self.header.name(),
                self.path.display()
            )
        })
    }

    /// Finishes the file and hashes it, returning what the sink records.
    fn finish(self) -> anyhow::Result<RelationRecord> {
        let rows = self.writer.finish().with_context(|| {
            format!(
                "finishing the relation {:?} at {}",
                self.header.name(),
                self.path.display()
            )
        })?;
        let sha256 =
            sha256_hex(&self.path).with_context(|| format!("hashing {}", self.path.display()))?;
        Ok(RelationRecord {
            name: self.header.name().to_string(),
            columns: self.header.attrs().to_vec(),
            rows,
            sha256,
        })
    }
}

/// Several relations being written at once; see [`RelationSink::open_many`].
///
/// The writers are indexed by the position of their header in the slice
/// `open_many` was given. A `RelationWriters` dropped without
/// [`finish`](Self::finish) records nothing and leaves no file behind.
pub struct RelationWriters<'a> {
    sink: &'a mut RelationSink,
    parts: Vec<OpenRelation>,
}

impl RelationWriters<'_> {
    /// Appends `batch`'s rows to the relation `headers[relation]` named.
    /// Batch boundaries do not show in the file, and an empty batch is a
    /// no-op at any arity.
    ///
    /// # Errors
    ///
    /// Fails if `relation` is past the last header
    /// (`no open relation at index {relation} ({count} open)`), and as
    /// `RelationWriter::write_batch` does otherwise. After an error from a
    /// relation's writer that relation refuses further batches.
    pub fn write_batch(&mut self, relation: usize, batch: &Tuples) -> anyhow::Result<()> {
        let count = self.parts.len();
        let Some(part) = self.parts.get_mut(relation) else {
            bail!("no open relation at index {relation} ({count} open)");
        };
        part.write_batch(batch)
    }

    /// Finishes every file, hashes it, and records the relations in the
    /// sink in header order.
    ///
    /// # Errors
    ///
    /// Fails if any file cannot be finished or hashed. Nothing is recorded
    /// then, and the files of the relations after the failing one are
    /// removed; the ones already renamed stay on disk, unrecorded.
    pub fn finish(self) -> anyhow::Result<()> {
        let Self {
            sink,
            parts,
        } = self;
        let records = parts
            .into_iter()
            .map(OpenRelation::finish)
            .collect::<anyhow::Result<Vec<_>>>()?;
        sink.records.extend(records);
        Ok(())
    }
}

/// Shows the relations' names, but not the writers or the sink they borrow.
impl std::fmt::Debug for RelationWriters<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RelationWriters")
            .field(
                "relations",
                &self
                    .parts
                    .iter()
                    .map(|part| part.header.name())
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

/// Checks `name` against `[a-z][a-z0-9_]*`, by hand: the crate has no regex
/// dependency.
fn check_relation_name(name: &str) -> anyhow::Result<()> {
    let mut chars = name.chars();
    let well_formed = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !well_formed {
        bail!(
            "the relation name {name:?} must match [a-z][a-z0-9_]*, which the Datalog parser \
             accepts"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use {super::*, kermit_ds::read_parquet, std::fs};

    fn header(name: &str) -> RelationHeader {
        RelationHeader::new(name, vec!["a".to_string(), "b".to_string()])
    }

    fn pairs() -> Tuples { Tuples::from(vec![vec![1, 2], vec![3, 4]]) }

    #[test]
    fn rejects_uppercase_and_malformed_names() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        for name in ["Edge", "eDge", "1x", "x-y", ""] {
            let Err(err) = sink.open(&header(name)) else {
                panic!("the name {name:?} was accepted");
            };
            assert!(
                err.to_string().contains("[a-z][a-z0-9_]*"),
                "{name:?}: {err}"
            );
        }
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            0,
            "a rejected name left a file"
        );
        sink.write(&header("r2_d2"), &pairs()).unwrap();
        assert_eq!(sink.records().len(), 1);
    }

    #[test]
    fn rejects_duplicate_names() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        sink.write(&header("edge"), &pairs()).unwrap();
        let file = dir.path().join("edge.parquet");
        let before = fs::read(&file).unwrap();
        let Err(err) = sink.open(&header("edge")) else {
            panic!("a second `edge` was accepted");
        };
        assert!(err.to_string().contains("already"), "{err}");
        assert_eq!(sink.records().len(), 1);
        assert_eq!(
            fs::read(&file).unwrap(),
            before,
            "the first file was touched"
        );
    }

    #[test]
    fn record_hash_matches_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let (edge, rows) = (header("edge"), pairs());
        sink.write(&edge, &rows).unwrap();
        let file = dir.path().join("edge.parquet");
        assert_eq!(sink.records(), [RelationRecord {
            name: "edge".to_string(),
            columns: vec!["a".to_string(), "b".to_string()],
            rows: 2,
            sha256: sha256_hex(&file).unwrap(),
        }]);
        assert_eq!(read_parquet(&file).unwrap(), (edge, rows));
    }

    #[test]
    fn raw_dir_is_created_on_demand() {
        let dir = tempfile::tempdir().unwrap();
        let sink = RelationSink::new(dir.path());
        let raw = dir.path().join("raw");
        assert!(!raw.exists());
        assert_eq!(sink.raw_dir().unwrap(), raw);
        assert!(raw.is_dir());
        assert_eq!(
            sink.raw_dir().unwrap(),
            raw,
            "a second call must also succeed"
        );
    }

    #[test]
    fn dropped_relation_writer_records_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writer = sink.open(&header("edge")).unwrap();
        writer.write_batch(&pairs()).unwrap();
        drop(writer);
        assert!(sink.records().is_empty());
        let left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "a dropped writer left {left:?}");
        sink.write(&header("edge"), &pairs()).unwrap();
        assert_eq!(sink.records().len(), 1, "the name must be free again");
    }

    #[test]
    fn errors_name_the_relation_and_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let positional = RelationHeader::new_positional("edge", 2);
        let message = format!("{:#}", sink.open(&positional).unwrap_err());
        assert!(message.contains("edge.parquet"), "{message}");

        let node = RelationHeader::new("node", vec!["id".to_string()]);
        let mut writer = sink.open(&node).unwrap();
        writer.write_batch(&Tuples::from(vec![vec![1]])).unwrap();
        // A directory where the file must go makes the final rename fail.
        std::fs::create_dir(dir.path().join("node.parquet")).unwrap();
        let message = format!("{:#}", writer.finish().unwrap_err());
        assert!(message.contains("node.parquet"), "{message}");
        assert!(sink.records().is_empty());

        // The arity message alone names no path; `write_batch` adds it.
        let mut wrong = sink.open(&header("pair")).unwrap();
        let message = format!(
            "{:#}",
            wrong.write_batch(&Tuples::from(vec![vec![1]])).unwrap_err()
        );
        assert!(message.contains("pair.parquet"), "{message}");
    }

    #[test]
    fn a_relation_writer_debugs_its_relation() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let node = RelationHeader::new("node", vec!["id".to_string()]);
        let writer = sink.open(&node).unwrap();
        let shown = format!("{writer:?}");
        assert!(shown.contains("relation: \"node\""), "{shown}");
        assert!(shown.contains("ParquetWriter"), "{shown}");
    }

    /// Row `i` of the relation whose salt is `salt`; two columns, so it
    /// fits `header`.
    fn row(salt: usize, i: usize) -> Vec<usize> { vec![i, (i * 7 + salt) % 1000] }

    /// Rows `start..start + count` of the relation whose salt is `salt`.
    fn rows(salt: usize, start: usize, count: usize) -> Tuples {
        Tuples::from(
            (start..start + count)
                .map(|i| row(salt, i))
                .collect::<Vec<_>>(),
        )
    }

    /// `(name, salt, rows in each of three batches)`. The totals straddle
    /// `ParquetWriter`'s 2^16-row chunk, and `beta`'s middle batch is empty.
    const SHAPES: [(&str, usize, [usize; 3]); 3] = [
        ("alpha", 1, [30_000, 30_000, 10_000]),
        ("beta", 2, [2, 0, 3]),
        ("gamma", 3, [50_000, 50_000, 40_001]),
    ];

    /// The names of the files in `dir`, sorted.
    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn open_many_matches_open_one_relation_at_a_time() {
        let many_dir = tempfile::tempdir().unwrap();
        let mut many = RelationSink::new(many_dir.path());
        let headers: Vec<RelationHeader> = SHAPES.iter().map(|(name, ..)| header(name)).collect();
        let mut writers = many.open_many(&headers).unwrap();
        let mut start = [0usize; 3];
        for step in 0..3 {
            for (index, (_, salt, sizes)) in SHAPES.iter().enumerate() {
                let batch = rows(*salt, start[index], sizes[step]);
                start[index] += sizes[step];
                writers.write_batch(index, &batch).unwrap();
            }
        }
        writers.finish().unwrap();

        let one_dir = tempfile::tempdir().unwrap();
        let mut one = RelationSink::new(one_dir.path());
        for (name, salt, sizes) in SHAPES {
            let mut writer = one.open(&header(name)).unwrap();
            writer
                .write_batch(&rows(salt, 0, sizes.iter().sum()))
                .unwrap();
            writer.finish().unwrap();
        }

        for (name, ..) in SHAPES {
            let file = format!("{name}.parquet");
            assert_eq!(
                fs::read(many_dir.path().join(&file)).unwrap(),
                fs::read(one_dir.path().join(&file)).unwrap(),
                "{file} differs between open_many and open"
            );
        }
        assert_eq!(many.records(), one.records());
        assert_eq!(many.records().iter().map(|r| r.rows).collect::<Vec<_>>(), [
            70_000, 5, 140_001
        ]);
        assert_eq!(files(many_dir.path()).len(), 3, "a .part file was left");
    }

    #[test]
    fn open_many_records_in_header_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let headers = [header("gamma"), header("alpha"), header("beta")];
        let mut writers = sink.open_many(&headers).unwrap();
        for (index, salt) in [(0usize, 3usize), (1, 1), (2, 2)] {
            writers.write_batch(index, &rows(salt, 0, 4)).unwrap();
        }
        // Nothing is recorded until `finish`.
        assert_eq!(files(dir.path()), [
            "alpha.parquet.part",
            "beta.parquet.part",
            "gamma.parquet.part"
        ]);
        writers.finish().unwrap();

        let names: Vec<&str> = sink.records().iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["gamma", "alpha", "beta"]);
        for (record, (head, salt)) in
            sink.records()
                .iter()
                .zip([(&headers[0], 3usize), (&headers[1], 1), (&headers[2], 2)])
        {
            let file = dir.path().join(format!("{}.parquet", record.name));
            assert_eq!(record.rows, 4);
            assert_eq!(record.columns, head.attrs());
            assert_eq!(record.sha256, sha256_hex(&file).unwrap());
            assert_eq!(
                read_parquet(&file).unwrap(),
                (head.clone(), rows(salt, 0, 4))
            );
        }
        assert_eq!(files(dir.path()), [
            "alpha.parquet",
            "beta.parquet",
            "gamma.parquet"
        ]);
    }

    #[test]
    fn open_many_refuses_a_repeated_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let sentinel = dir.path().join("alpha.parquet.part");
        fs::write(&sentinel, b"sentinel").unwrap();
        let headers = [header("alpha"), header("beta"), header("alpha")];
        let Err(err) = sink.open_many(&headers) else {
            panic!("a repeated name was accepted");
        };
        assert_eq!(err.to_string(), "the relation \"alpha\" is named twice");
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet.part"],
            "a file was created or removed"
        );
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"sentinel",
            "alpha's .part was touched"
        );
        assert!(sink.records().is_empty());
    }

    #[test]
    fn open_many_refuses_a_written_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        sink.write(&header("alpha"), &pairs()).unwrap();
        let sentinel = dir.path().join("beta.parquet.part");
        fs::write(&sentinel, b"sentinel").unwrap();
        let Err(err) = sink.open_many(&[header("beta"), header("alpha")]) else {
            panic!("a name already written was accepted");
        };
        assert_eq!(
            err.to_string(),
            "the relation \"alpha\" was already written"
        );
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet", "beta.parquet.part"],
            "beta was created or removed before alpha was refused"
        );
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"sentinel",
            "beta's .part was touched"
        );
        assert_eq!(sink.records().len(), 1);
    }

    #[test]
    fn open_many_refuses_a_bad_name_before_any_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let sentinel = dir.path().join("alpha.parquet.part");
        fs::write(&sentinel, b"sentinel").unwrap();
        let Err(err) = sink.open_many(&[header("alpha"), header("Beta")]) else {
            panic!("an uppercase name was accepted");
        };
        assert!(err.to_string().contains("[a-z][a-z0-9_]*"), "{err}");
        assert_eq!(
            files(dir.path()),
            ["alpha.parquet.part"],
            "alpha was created or removed before Beta was refused"
        );
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"sentinel",
            "alpha's .part was touched"
        );
    }

    #[test]
    fn a_failed_create_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        // A positional header passes the name checks and fails in
        // `ParquetWriter::create`, after `alpha`'s writer was opened.
        let positional = RelationHeader::new_positional("beta", 2);
        let Err(err) = sink.open_many(&[header("alpha"), positional]) else {
            panic!("a positional header was accepted");
        };
        let message = format!("{err:#}");
        assert!(message.contains("beta.parquet"), "{message}");
        assert!(files(dir.path()).is_empty(), "alpha's .part was left");
        assert!(sink.records().is_empty());
        sink.open_many(&[header("alpha")]).unwrap();
    }

    #[test]
    fn write_batch_past_the_end_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writers = sink
            .open_many(&[header("alpha"), header("beta"), header("gamma")])
            .unwrap();
        let err = writers.write_batch(3, &pairs()).unwrap_err();
        assert_eq!(err.to_string(), "no open relation at index 3 (3 open)");
        // The error is not sticky: the writers still finish.
        writers.write_batch(2, &pairs()).unwrap();
        writers.finish().unwrap();
        assert_eq!(sink.records().len(), 3);
        assert_eq!(sink.records()[2].rows, 2);
    }

    #[test]
    fn dropped_relation_writers_record_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writers = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        writers.write_batch(0, &pairs()).unwrap();
        writers.write_batch(1, &pairs()).unwrap();
        assert_eq!(files(dir.path()), [
            "alpha.parquet.part",
            "beta.parquet.part"
        ]);
        drop(writers);
        assert!(files(dir.path()).is_empty(), "a dropped writer left a file");
        assert!(sink.records().is_empty());

        let mut again = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        again.write_batch(0, &pairs()).unwrap();
        again.write_batch(1, &pairs()).unwrap();
        again.finish().unwrap();
        assert_eq!(sink.records().len(), 2, "the names must be free again");
    }

    #[test]
    fn a_failed_finish_records_nothing_and_removes_the_later_parts() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let mut writers = sink
            .open_many(&[header("alpha"), header("beta"), header("gamma")])
            .unwrap();
        for index in 0..3 {
            writers.write_batch(index, &pairs()).unwrap();
        }
        // A directory where beta's file must go makes its rename fail.
        fs::create_dir(dir.path().join("beta.parquet")).unwrap();
        let message = format!("{:#}", writers.finish().unwrap_err());
        assert!(message.contains("beta.parquet"), "{message}");
        assert!(sink.records().is_empty());
        let left = files(dir.path());
        assert!(
            !left.contains(&"gamma.parquet.part".to_string()),
            "gamma's .part was left: {left:?}"
        );
        assert!(
            !left.contains(&"gamma.parquet".to_string()),
            "gamma was finished: {left:?}"
        );
        assert!(left.contains(&"alpha.parquet".to_string()), "{left:?}");
    }

    #[test]
    fn a_relation_writers_debugs_its_relations() {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = RelationSink::new(dir.path());
        let writers = sink.open_many(&[header("alpha"), header("beta")]).unwrap();
        let shown = format!("{writers:?}");
        assert!(shown.contains("RelationWriters"), "{shown}");
        assert!(shown.contains("\"alpha\", \"beta\""), "{shown}");
    }
}
