//! `kind: lsqb` and `bench gen lsqb`: LSQB's four queries (Q1 to Q4) over the
//! LDBC SNB social network, with LSQB's published counts as `expected`.

use {
    super::BenchmarkKind,
    kermit_bench::LsqbSpec,
    kermit_generate::lsqb::{LsqbGenerator, LsqbSource},
    kermit_rdf::generator::Target,
};

/// The LSQB kind: one pinned `merged-fk` archive streamed into binary and
/// unary relations (`kermit_generate::lsqb::LsqbGenerator`), and the queries
/// the spec selects.
pub(crate) struct Lsqb;

/// The one setting LSQB takes from outside the spec: where the archives
/// come from, as a flag with an environment fallback. The pinned digest is
/// checked whatever the host, so a mirror cannot change the data.
#[derive(clap::Args, Debug, Clone, Default)]
pub(crate) struct LsqbTools {
    /// Download LSQB archives from this base URL instead of LDBC's (the
    /// pinned digest is still checked)
    #[arg(long, value_name = "URL", env = "KERMIT_LSQB_MIRROR")]
    pub(crate) lsqb_mirror: Option<String>,
}

impl BenchmarkKind for Lsqb {
    type Ready = LsqbSource;
    type Spec = LsqbSpec;
    type Tools = LsqbTools;

    const KIND: &'static str = "lsqb";

    /// `lsqb-sf<scale>-<tag>`, the scale in its canonical text
    /// (`lsqb-sf0.1-dev`, `lsqb-sfexample-dev`).
    fn bench_name(spec: &LsqbSpec, tag: &str) -> anyhow::Result<String> {
        Ok(format!("lsqb-sf{}-{tag}", spec.scale))
    }

    /// Refuses a mirror that is not `http://` or `https://`, then resolves
    /// where the archive comes from. Nothing is downloaded or written here:
    /// the generator downloads inside `generate`.
    fn preflight(spec: &LsqbSpec, tools: LsqbTools) -> anyhow::Result<LsqbSource> {
        if let Some(mirror) = tools.lsqb_mirror.as_deref() {
            if !(mirror.starts_with("http://") || mirror.starts_with("https://")) {
                anyhow::bail!("--lsqb-mirror {mirror:?} must start with http:// or https://");
            }
        }
        Ok(LsqbSource::for_scale(
            spec.scale,
            tools.lsqb_mirror.as_deref(),
        ))
    }

    fn generate(
        spec: &LsqbSpec, source: &LsqbSource, target: Target<'_>,
    ) -> anyhow::Result<String> {
        let generator =
            LsqbGenerator::new(target, spec.scale, source.clone(), spec.queries.as_deref());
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
        super::{Lsqb, LsqbTools},
        crate::kinds::BenchmarkKind,
        kermit_bench::{LsqbScale, LsqbSpec},
        kermit_generate::lsqb::{archive_sha256, LsqbSource},
    };

    fn spec(scale: LsqbScale) -> LsqbSpec {
        LsqbSpec {
            scale,
            queries: None,
        }
    }

    fn tools(mirror: Option<&str>) -> LsqbTools {
        LsqbTools {
            lsqb_mirror: mirror.map(str::to_string),
        }
    }

    /// The scale's canonical text names the benchmark: `0.1` and `example`
    /// keep their spelling.
    #[test]
    fn bench_name_follows_the_scale_and_the_tag() {
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Sf0_1), "dev").unwrap(),
            "lsqb-sf0.1-dev"
        );
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Example), "dev").unwrap(),
            "lsqb-sfexample-dev"
        );
        assert_eq!(
            Lsqb::bench_name(&spec(LsqbScale::Sf100), "t").unwrap(),
            "lsqb-sf100-t"
        );
    }

    /// The vendored example needs no download, and a mirror does not change
    /// that.
    #[test]
    fn preflight_resolves_the_example_to_the_vendored_archive() {
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Example), tools(None)).unwrap(),
            LsqbSource::Vendored
        );
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Example), tools(Some("http://127.0.0.1:1"))).unwrap(),
            LsqbSource::Vendored
        );
    }

    /// A scale resolves to LDBC's URL and its pinned digest; a mirror replaces
    /// the host (a trailing `/` trimmed) and leaves the digest alone.
    #[test]
    fn preflight_resolves_a_scale_to_its_url_and_pinned_digest() {
        assert_eq!(
            Lsqb::preflight(&spec(LsqbScale::Sf1), tools(None)).unwrap(),
            LsqbSource::Remote {
                url: "https://datasets.ldbcouncil.org/lsqb/social-network-sf1-merged-fk.tar.zst"
                    .to_string(),
                sha256: archive_sha256(LsqbScale::Sf1).to_string(),
            }
        );
        for (mirror, url) in [
            (
                "http://127.0.0.1:8080/lsqb",
                "http://127.0.0.1:8080/lsqb/social-network-sf0.1-merged-fk.tar.zst",
            ),
            (
                "https://m.invalid/lsqb/",
                "https://m.invalid/lsqb/social-network-sf0.1-merged-fk.tar.zst",
            ),
        ] {
            assert_eq!(
                Lsqb::preflight(&spec(LsqbScale::Sf0_1), tools(Some(mirror))).unwrap(),
                LsqbSource::Remote {
                    url: url.to_string(),
                    sha256: archive_sha256(LsqbScale::Sf0_1).to_string(),
                },
                "mirror {mirror}"
            );
        }
    }

    /// A mirror that is not http(s) is refused, naming the flag and the value.
    #[test]
    fn preflight_refuses_a_mirror_that_is_not_http() {
        for mirror in ["ftp://x", "/srv/lsqb", "127.0.0.1:8080"] {
            let err = Lsqb::preflight(&spec(LsqbScale::Sf1), tools(Some(mirror)))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!("--lsqb-mirror {mirror:?} must start with http:// or https://")
            );
        }
    }
}
