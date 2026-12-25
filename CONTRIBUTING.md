# Contributing to Backline

**Status:** built, 2026-12-25. Local checks and review.

Use Rust 1.95.0, a native linker and Python 3.10 or later. Work in a normal user account. Run from the
repository root. On Linux use `python3` and drop the executable's `.exe` suffix. Set `RUSTDOCFLAGS` to
`-D warnings`.

```sh
python tools/checks.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example launcher
cargo run --locked --example play
cargo build --locked
python examples/external.py target/debug/overtone-deploy.exe
python examples/managed.py target/debug/overtone-deploy.exe
cargo doc --locked --no-deps
cargo bench --locked --bench plan --no-run
```

Run the examples sequentially. They share a disposable client name. On Linux, set `TMPDIR` to
an executable local filesystem supporting symlinks and colon characters.

Use a clean independent checkout to verify the locked build. The source distribution is a Git archive
including Prelude. Registry packaging is disabled while that dependency is unpublished.

Keep the implementation, tests, relevant subject docs and changelog together. Include a regression for each
defect. Exercise both supported platforms for filesystem and process changes. For changes to hot paths,
measure [the benchmark](docs/VALIDATION.md) before and after. Keep private user data, real game binaries
and run output out of source control. Explain compatibility changes and how older installations recover.

Use a Conventional Commit subject up to 72 characters. State the reason and checks in the body and include
`Release-note:` and `Reviewed:` trailers. Record only completed reviews. Contributions are under the
[project license](LICENSE) and the [Developer Certificate of Origin](https://developercertificate.org).

## Linux CLI archive

Run `bash tools/package_linux.sh` on Linux x86_64 in a Git checkout. It builds the committed revision
with the lockfile, includes the matching source and notices, checks the SHA-256 file and exercises
the unpacked CLI with the managed launcher. CI builds on Ubuntu 24.04 and retains the archive as a
workflow artifact. No runtime payloads or game files are included. The binary uses the build host's
system ABI. Build from source for older distributions.

From `target/dist`, run `sha256sum --check backline-linux-x86_64.sha256` before extracting the
archive. A checksum can detect transfer errors. Verify the origin separately.
