//! `kind: snap` and `bench gen snap`: a SNAP community-graph benchmark.

use {
    super::{BenchmarkKind, NoTools},
    kermit_bench::SnapSpec,
    kermit_generate::snap::{url_stem, SnapGenerator, SnapSource},
    kermit_rdf::generator::Target,
};

/// The SNAP kind: one symmetric `edge` relation from a SNAP community edge
/// list (`kermit_generate::snap::SnapGenerator`), and the four SNAP queries.
pub(crate) struct Snap;

impl BenchmarkKind for Snap {
    type Ready = SnapSource;
    type Spec = SnapSpec;
    type Tools = NoTools;

    const KIND: &'static str = "snap";

    /// `snap-<name>-<tag>`, where `<name>` is the graph's name or the URL's
    /// file name up to its first `.` (`.../com-orkut.ungraph.txt.gz` gives
    /// `com-orkut`).
    ///
    /// A URL with no such name (one ending in `/`, or in `/.gz`) is an error
    /// that names it. Whether the result is a portable filename is not
    /// checked here: `BenchmarkDefinition::validate` does that for the
    /// finished name.
    fn bench_name(spec: &SnapSpec, tag: &str) -> anyhow::Result<String> {
        let name = match (spec.graph, spec.url.as_deref()) {
            | (Some(graph), _) => graph.name(),
            | (None, Some(url)) => {
                let Some(stem) = url_stem(url) else {
                    anyhow::bail!("--url {url:?} has no file name to name the benchmark by");
                };
                stem
            },
            | (None, None) => anyhow::bail!("pass --graph, or --url together with --sha256"),
        };
        Ok(format!("snap-{name}-{tag}"))
    }

    /// A named graph fetches its pinned download; otherwise `url` and
    /// `sha256` name it. Validation guarantees one of the two, so the `bail!`
    /// is unreachable from a validated spec. Nothing is downloaded or
    /// written here: the generator downloads inside `generate`.
    fn preflight(spec: &SnapSpec, _tools: NoTools) -> anyhow::Result<SnapSource> {
        match (spec.graph, spec.url.as_deref(), spec.sha256.as_deref()) {
            | (Some(graph), ..) => Ok(SnapSource::named(graph)),
            | (None, Some(url), Some(sha256)) => Ok(SnapSource::Remote {
                url: url.to_string(),
                sha256: sha256.to_string(),
            }),
            | (None, ..) => anyhow::bail!("a snap spec needs a graph, or a url with a sha256"),
        }
    }

    fn generate(
        spec: &SnapSpec, source: &SnapSource, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let generator =
            SnapGenerator::new(target, spec.graph, source.clone(), spec.queries.as_deref());
        let meta = kermit_generate::run(&generator)?;
        Ok(format!(
            "relations={}, queries={}",
            meta.relation_count, meta.query_count
        ))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::Snap,
        crate::kinds::{BenchmarkKind, NoTools},
        kermit_bench::{SnapGraph, SnapSpec},
        kermit_generate::snap::SnapSource,
    };

    /// A spec with only the fields a test sets; the query subset is never
    /// read by naming or by preflight.
    fn spec(graph: Option<SnapGraph>, url: Option<&str>, sha256: Option<&str>) -> SnapSpec {
        SnapSpec {
            graph,
            url: url.map(str::to_string),
            sha256: sha256.map(str::to_string),
            queries: None,
        }
    }

    /// A graph names the benchmark by its name, a URL by its file name up to
    /// the first `.`, and a URL with no file name is refused naming the URL.
    #[test]
    fn bench_name_follows_the_graph_or_the_url_stem() {
        assert_eq!(
            Snap::bench_name(&spec(Some(SnapGraph::ComAmazon), None, None), "dev").unwrap(),
            "snap-com-amazon-dev"
        );
        assert_eq!(
            Snap::bench_name(
                &spec(
                    None,
                    Some("https://h.invalid/d/com-orkut.ungraph.txt.gz"),
                    None
                ),
                "dev"
            )
            .unwrap(),
            "snap-com-orkut-dev"
        );
        for url in ["https://h.invalid/d/", "https://h.invalid/d/.gz"] {
            let err = Snap::bench_name(&spec(None, Some(url), None), "dev")
                .unwrap_err()
                .to_string();
            assert!(err.contains(url), "{err}");
        }
        let err = Snap::bench_name(&spec(None, None, None), "dev")
            .unwrap_err()
            .to_string();
        assert!(err.contains("--graph"), "{err}");
    }

    /// A named graph resolves to its pinned download and a URL to itself with
    /// its digest.
    #[test]
    fn preflight_resolves_the_source() {
        assert_eq!(
            Snap::preflight(
                &spec(Some(SnapGraph::ComDblp), None, None),
                NoTools::default()
            )
            .unwrap(),
            SnapSource::named(SnapGraph::ComDblp)
        );
        let digest = "0".repeat(64);
        assert_eq!(
            Snap::preflight(
                &spec(None, Some("https://h.invalid/g.gz"), Some(digest.as_str())),
                NoTools::default()
            )
            .unwrap(),
            SnapSource::Remote {
                url: "https://h.invalid/g.gz".to_string(),
                sha256: digest,
            }
        );
    }

    /// Validation makes a spec with neither a graph nor a `url` + `sha256`
    /// pair unreachable here; preflight still fails loudly.
    #[test]
    fn preflight_without_a_source_is_an_error() {
        for (url, sha256) in [(None, None), (Some("https://h/x.gz"), None)] {
            let err = Snap::preflight(&spec(None, url, sha256), NoTools::default()).unwrap_err();
            assert!(err.to_string().contains("needs a graph"), "{err:#}");
        }
    }
}
