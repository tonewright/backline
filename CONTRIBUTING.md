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
heading anchors and the CLI reference against the request schema.

```sh
python tools/checks.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example launcher
cargo run --locked --example play
cargo build --locked
python examples/external.py target/debug/backline.exe
python examples/managed.py target/debug/backline.exe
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

## Linux CLI archive

Run `bash tools/package_linux.sh` on Linux x86_64. It builds the committed revision,
packages the CLI with source and notices, then tests the unpacked CLI. The archive includes
the locked dependencies. To rebuild without the network, run `cargo build --frozen --release`
from the extracted `source/` directory with the pinned toolchain installed.

CI builds on Ubuntu 24.04 and saves the archive as a workflow artifact. Build from source
for older system libraries. The archive excludes runtime and game files.

Verify the source of the archive separately. To check for transfer errors before extraction,
run `sha256sum --check backline-linux-x86_64.sha256` from `target/dist`.
