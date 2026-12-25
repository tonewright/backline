# Backline

**Status:** partly built, 2026-12-25. Unreleased. Tested on disposable installations. Live game validation is pending.

Backline installs, repairs and removes Overtone for **Wuthering Waves** and **Zenless Zone Zero**.
It verifies signed releases, previews file changes and saves originals for removal.

Use the Rust library or JSON CLI on Windows and Linux (x64). On Linux, Backline runs natively
while the game runs through Proton. Your launcher chooses the release, downloads the files,
asks the player for approval and starts the game.

## Try it without a game

From this checkout, use Rust 1.95 and a native linker. Run the examples one at a time.

```sh
cargo run --locked --example launcher
cargo run --locked --example play
```

- [`launcher`](examples/launcher.rs) installs a text file, cancels a start and restores the
  temporary folder. Look for `Installed generation 1` and `Restored the original installation.`
- [`play`](examples/play.rs) launches a copy of itself through Prelude. It checks that removal
  stays blocked until the client exits. Linux uses a temporary prefix and a stand-in for UMU.

## Choose where the runtime lives

| Goal | Guide |
| --- | --- |
| Install beside the game executable | [Game-local placement](docs/PLACEMENT.md) (default) |
| Keep files outside the game and let Backline manage versions | [External activation](docs/ACTIVATION.md). Your launcher must support loading from that directory. |
| Manage files with your own installer | [Export and delegation](docs/INTEGRATION.md#own-the-files-yourself) |

**Use one installer per game directory.** Overtone and Timbre do not yet share Backline's locks.
Read the [migration checklist](docs/COMPATIBILITY.md) before switching a real installation.
Prefix-only activation is unavailable.

## Use Rust

If the two projects share a parent folder, add this to your app's `Cargo.toml`.

```toml
[dependencies]
overtone-deploy = { path = "../backline" }
```

After [registering the installation and staging a release](docs/INTEGRATION.md), preview the
change and show `plan.steps` and `plan.bindings` to the player.

```rust
use overtone_deploy::{Error, Installation, Intent, Plan, Report, Result};

fn install(target: &Installation, version: String, confirm: impl FnOnce(&Plan) -> bool)
    -> Result<Option<Report>>
{
    let plan = target.plan(Intent::Ensure { release: version })?;
    if !plan.ready() {
        return Err(Error::Blocked);
    }
    if !confirm(&plan) {
        return Ok(None);
    }
    plan.apply(target).map(Some)
}
```

`apply` rechecks the approved revision under a lock. An unchanged installation needs no writes.
See [how to start a game](docs/INTEGRATION.md#start-a-game) for launch approval and tracking.

## Use the CLI from another launcher

Run `overtone-deploy rpc` for each JSON request. Write to stdin and read the reply from stdout.
The [Python example](examples/managed.py) checks for graphics conflicts, verifies the runtime
manifest, starts a test client and removes the unused runtime. Use Python 3.10 or later.

```sh
cargo build --locked
# Linux
python3 examples/managed.py target/debug/overtone-deploy
# Windows
python examples/managed.py target/debug/overtone-deploy.exe
```

For game-local placement, run [`external.py`](examples/external.py) with the same executable.
See the [command reference](docs/PROTOCOL.md) and [Linux archive instructions](CONTRIBUTING.md#linux-cli-archive).

## Reference

[Recovery](docs/PLACEMENT.md#recover-a-deployment) · [Test results and benchmarks](docs/VALIDATION.md) ·
[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Prelude revision](NOTICES.md)

Backline is [GPL-3.0-or-later](LICENSE). Runtime binaries ship separately under their own terms.
