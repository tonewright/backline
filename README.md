<h1 align="center">Backline</h1>

<p align="center">Install, update and remove Overtone from a game launcher.</p>

<p align="center">
  <a href="https://github.com/tonewright/backline/actions/workflows/check.yml"><img src="https://github.com/tonewright/backline/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Backline"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20Linux-x64-d9c08a?labelColor=161920" alt="Windows and Linux x64">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#try-it-without-a-game">Try it</a> ·
  <a href="#library">Library</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#guides">Guides</a> ·
  <a href="docs/ARCHITECTURE.md">Design</a>
</p>

Backline is a Rust library and JSON command-line tool for launchers that support
**Wuthering Waves** and **Zenless Zone Zero**. On Linux the launcher runs natively
and the game runs through Proton.

Your launcher downloads the runtime, asks the player for approval and starts the game.
Backline checks the signed catalog, verifies the runtime files and shows what would change.
If installation replaces the game's compiler, Backline saves the original and
restores it on removal. It leaves borrowed files in place.

## Try it without a game

With Rust 1.95 and a native linker, run the [launcher example](examples/launcher.rs).

```sh
git clone https://github.com/tonewright/backline.git
cd backline
cargo run --locked --example launcher
```

The example prints a plan, installs a text file in a temporary directory, cancels
a launch reservation and removes the file. It ends with `Restored the original installation.`
You need no game files or Overtone binaries.

## Library

Add `backline-deploy` to your launcher. Replace `COMMIT` with the full Git revision
you reviewed. Use `backline_deploy::prelude` for matching discovery and launch types.

```sh
cargo add backline-deploy --git https://github.com/tonewright/backline --rev COMMIT
```

For a game-local deployment, complete [registration](docs/INTEGRATION.md#register-an-installation) and
[staging](docs/INTEGRATION.md#stage-a-release). Then review the files and proposed
changes together. `Ensure` installs a missing runtime or updates an existing one.
Show the player the affected files and profiles before applying.

```rust
use backline_deploy::{DeploymentReview, Error, Installation, Intent, Report, Result};

fn ensure(install: &Installation, release: String, confirm: impl FnOnce(&DeploymentReview) -> bool)
    -> Result<Option<Report>>
{
    let review = install.review(Intent::Ensure { release })?;
    if !review.plan.ready() {
        return Err(Error::Blocked);
    }
    if !review.plan.changed() || !confirm(&review) {
        return Ok(None);
    }
    review.plan.apply(install).map(Some)
}
```

`apply` checks the approved revision again under a lock. If the files changed,
inspect them and request a new review. Keep [one deployment writer](docs/COMPATIBILITY.md)
and use `Deployment::open_user()` in every participating process.

## Command line

From the checkout, ask Backline which games and operations it supports.
This request reads no installation files.

```sh
echo '{"v":1,"id":"check","request":{"op":"capabilities"}}' | cargo run --locked -- rpc
```

Your launcher can run `backline rpc` once per [JSON request](docs/PROTOCOL.md).
Write the request to standard input, close it and read the reply from standard output.
The [Python example](examples/external.py) runs a complete session with a test client.

## Guides

| Task | Guide |
| --- | --- |
| Find a game and register a Windows or Proton installation | [Launcher integration](docs/INTEGRATION.md) |
| Install the D3D12 runtime beside the game | [Standalone deployment](docs/ONE-WAY-IN.md) |
| Load the runtime from a separate directory with a compatible runner | [External activation](docs/ACTIVATION.md) |
| Reserve a start and track the client | [Launch and observation](docs/INTEGRATION.md#start-a-game) · [Rust example](examples/play.rs) |
| Restore originals or recover an interrupted operation | [Placement and recovery](docs/PLACEMENT.md) |

## Project

[Documentation](DECISIONS.md) · [Tests and benchmarks](docs/VALIDATION.md) ·
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Notices](NOTICES.md)

Licensed under [GPL-3.0-or-later](LICENSE). Overtone runtime binaries ship separately.
