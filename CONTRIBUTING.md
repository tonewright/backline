# Contributing to Backline

Use Rust 1.95.0, a native linker and Python 3.10+ as a normal user.
Set `RUSTDOCFLAGS` to `-D warnings`. On Linux, use `python3`, omit `.exe` and choose a local
`TMPDIR` that supports executable files, symlinks and colons in filenames.

## Run the checks

Run the examples one at a time because they share a test client name. Cargo
fetches [Prelude](NOTICES.md) from Git on the first build. The standard
checks need no sibling checkout. The optional [catalog exchange](docs/VALIDATION.md#reconcile-a-catalog-with-stagehand)
uses Stagehand's index reader.

Keep the README examples runnable. `cargo test` compiles the Rust snippets
in the README and integration guides. `tools/checks.py` checks local links,
heading anchors, the Prelude pin and the library-only Cargo target. `tools/checks`
checks sources and the index with [Metronome](https://github.com/tonewright/metronome).

```sh
python tools/checks.py
cargo test --locked --manifest-path tools/checks/Cargo.toml
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example launcher
cargo run --locked --example play
cargo doc --locked --no-deps
cargo bench --locked --bench plan --no-run
```

Test file and process changes on both platforms. [Benchmark](docs/VALIDATION.md#measure-local-costs)
performance changes before and after. Keep private data, binaries and run output out of Git.

## Submit a change

Include tests, docs and a changelog entry. Add a regression test for each fix.
Explain compatibility and recovery for older installations.

Use a Conventional Commit subject of at most 72 characters. State the reason and checks in
the body. Include `Release-note:` and `Reviewed:` trailers. List only completed reviews.
Contributions follow the [project license](LICENSE) and
[Developer Certificate of Origin](https://developercertificate.org).
