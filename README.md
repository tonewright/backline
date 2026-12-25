# Backline

**Status:** partly built, 2026-12-25. Native Windows and Linux deployment library and command line. Tested with disposable files and controlled processes.

Backline manages the files a Windows game needs to run Overtone. A launcher can preview a change, install
an exact signed release, repair a missing file and restore a displaced compiler. The launcher keeps control
of Play. Backline never starts a game, downloads a release or requests administrator rights.

Use the Rust crate `overtone-deploy` in a native application or run `overtone-deploy rpc` from any language.
Both use the same planner, receipt and recovery logic. The repository builds on its own with Rust 1.95 and
a native linker. It includes a pinned copy of [Prelude](NOTICES.md) for process observation and Proton paths.
No game, proprietary runtime, account or sibling checkout is required.

## Try it in a temporary directory

```sh
cargo run --locked --example launcher
```

The [Rust example](examples/launcher.rs) prints a preview, commits a harmless text file, reserves a start,
cancels it and removes the installation. The temporary directory goes away when the example exits.

For a real process handoff, build the CLI and run the [Python launcher](examples/external.py) with Python 3.10
or newer. It uses a fresh process for every request and a local stand-in for the client.

```sh
cargo build --locked
# Linux
python3 examples/external.py target/debug/overtone-deploy
# Windows
python examples/external.py target/debug/overtone-deploy.exe
```

Expect `Observed the client, released the hold and restored the installation.` The example terminates only
its own stand-in. It uses a temporary state directory and never starts a game.

## Choose an integration

| Goal | Use |
| --- | --- |
| Display many installed games | Capture one `Snapshot` per refresh and call `Installation::status` for each. |
| Examine existing files offline | `inspect` checks the known slots and reports ownership and drift. No release required. |
| Install or update | `resolve` verifies a signed index. Supply files to `stage`. Review `plan` and pass its revision to `apply`. |
| Start from an existing launcher | Use `prepare_current` or `prepare_start`, then `begin_dispatch` once. Dispatch yourself and call `observe` until idle. |
| Use your own storage and activation | `export` returns a separate verified bundle and manifest. You own its complete lifecycle. |
| Restore an installation | Preview `remove` and apply the revision. Use `recover` after an interrupted transaction. |

The default workflow gives the operator a chance to see every affected slot. A blocked plan writes nothing
to the game. A changed file invalidates an approval. Repeated deployment of a current release rewrites
neither its files nor its receipt.

## Compatibility

| Environment | Scope in this checkout |
| --- | --- |
| Windows x64 | Game-local placement for the WuWa proxy and ZZZ single-module layouts. Writable local installations only. |
| Native Linux x64 | Same Windows layouts in an existing Proton prefix. Explicit user and verified drive mappings. The owner selects the runner. |
| Other launchers | The JSON interface requires no Rust bindings, service or launcher-specific package. |
| Existing add-ons | Occupied runtime slots and legacy chains are preserved. Unsupported combinations block placement. |
| Prefix-only activation | Explicitly refused. No fallback to game-local writes. |

This is a pre-integration release. Test a disposable copy before considering a real installation. Live game
compatibility, automatic add-on migration, elevated placement, editing runtime settings and product-wide
read guards remain outside this build. Existing Overtone and Timbre installations do not yet share Backline's
lock. Never run two deployment owners against one installation.

## Guides

- [Integrate a launcher](docs/INTEGRATION.md) covers Rust, Steam, UMU and independent launchers.
- [JSON reference](docs/PROTOCOL.md) describes every request and the rules for retries.
- [Placement and recovery](docs/PLACEMENT.md) covers ownership, refusals and interrupted operations.
- [Validation and cost](docs/VALIDATION.md) lists measured costs and outstanding platform checks.
- [Contributing](CONTRIBUTING.md) explains the checks. [Security](SECURITY.md) defines the trust boundary.

The tooling is licensed under [GPL-3.0-or-later](LICENSE). Runtime binaries are distributed separately
under their own terms. This repository includes no game files or proprietary runtime.
