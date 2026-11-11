# LSQB example graph (vendored)

`social-network-sfexample-merged-fk.tar.zst` is the `example` scale factor of
`kind: lsqb` (`docs/specs/2026-11-11-lsqb-benchmark-design.md`). LDBC does not host
this scale factor, so kermit carries it, embedded in the binary with `include_bytes!`.

| Field | Value |
|---|---|
| Source | <https://github.com/ldbc/lsqb>, `data/social-network-sfexample-merged-fk/` |
| Commit | `3e455f6255cbbf017f0bcb0144b50d3f1b582f58` |
| Licence | Apache-2.0: `LICENSE.txt` and `NOTICE.txt`, copied from the same commit |
| SHA-256 | `33a580e99d74841f9d607f55668a743306daab66d6da8cfdb190f90c68dd90f9` |
| Published counts | q1 8, q2 3, q3 6, q4 8 (`expected-output/expected-output.csv`) |

It was built from the upstream checkout's `data/` directory, with GNU tar 1.35 and
zstd 1.5.7:

```bash
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -cf - \
    social-network-sfexample-merged-fk \
  | zstd -19 -o social-network-sfexample-merged-fk.tar.zst
```

Its layout is that of the hosted archives
(`https://datasets.ldbcouncil.org/lsqb/social-network-sf{SF}-merged-fk.tar.zst`): one
top directory `social-network-sfexample-merged-fk/` holding the 21 pipe-delimited CSV
files. The committed bytes are the pin, not the command: another tar or zstd may
produce different bytes from the same files, so rebuild only to change the data, and
update the digest in `kermit-generate/src/lsqb/pins.rs` with it.
