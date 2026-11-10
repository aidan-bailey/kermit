//! `kind: job` and `bench gen job`: one Join Order Benchmark template.

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::JobSpec,
    kermit_generate::job::{duckdb::Duckdb, raw, JobGenerator},
    kermit_rdf::generator::Target,
};

/// The JOB kind: every variant of one Join Order Benchmark template over
/// IMDb (`kermit_generate::job::JobGenerator`).
pub(crate) struct Job;

impl BenchmarkKind for Job {
    type Ready = Duckdb;
    type Spec = JobSpec;
    type Tools = NoTools;

    const KIND: &'static str = "job";

    /// `job-<template>-<tag>`.
    fn bench_name(spec: &JobSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("job-{}-{tag}", spec.template))
    }

    /// Locates DuckDB: `KERMIT_DUCKDB_BIN`, else `duckdb` on `PATH`. A host
    /// without one fails here, naming the variable, before the driver makes
    /// the output directory or clears a cache. The raw IMDb cache is built in
    /// `generate`, because building it writes files.
    fn preflight(_spec: &JobSpec, _tools: NoTools) -> anyhow::Result<Duckdb> { Duckdb::locate() }

    /// Builds or checks the shared raw cache (on first use `raw::ensure`
    /// downloads the ~1.26 GB IMDb dump and the pinned queries), then
    /// generates the template.
    fn generate(spec: &JobSpec, duckdb: &Duckdb, target: Target<'_>) -> anyhow::Result<String> {
        let cache = raw::ensure(duckdb, &raw::default_raw_dir()?)?;
        let generator = JobGenerator {
            template: spec.template,
            raw: &cache,
            duckdb,
            target,
        };
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {super::Job, crate::kinds::BenchmarkKind, kermit_bench::JobSpec};

    /// The template and the tag make the name; nothing else does.
    #[test]
    fn bench_name_is_template_and_tag() {
        assert_eq!(
            Job::bench_name(
                &JobSpec {
                    template: 6
                },
                "dev"
            )
            .unwrap(),
            "job-6-dev"
        );
        assert_eq!(
            Job::bench_name(
                &JobSpec {
                    template: 33
                },
                "a-b"
            )
            .unwrap(),
            "job-33-a-b"
        );
    }
}
