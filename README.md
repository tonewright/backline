# Backline

Backline installs, repairs and removes Overtone for **Wuthering Waves** and **Zenless Zone Zero**.
It verifies signed releases, previews file changes and saves originals for removal.

Use the [Rust library](#use-rust) or [JSON CLI](#use-the-cli-from-another-launcher) on x64
Windows and Linux. On Linux, Backline runs natively while the game runs through Proton.
Your launcher downloads the selected release, asks for approval and starts the game.
Runtime DLLs ship separately.

**Use one installer per game directory.** To move an existing WuWa deployment from Overtone,
follow the [ownership handoff](docs/CUSTODY.md). Check [compatibility](docs/COMPATIBILITY.md)
before switching installers.

## Try it without a game

Use Rust 1.95 and a native linker. Run the examples one at a time.

```sh
git clone https://github.com/tonewright/backline.git
cd backline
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
| Test WuWa’s standalone D3D12 runtime | [Game-local layouts and rollback](docs/ONE-WAY-IN.md). Proxy remains the default. |
| Keep files outside the game and let Backline manage versions | [External activation](docs/ACTIVATION.md). Your launcher must support loading from that directory. |
| Manage files with your own installer | [Export and delegation](docs/INTEGRATION.md#own-the-files-yourself) |

Backline does not support prefix-only activation.

## Use Rust

Add `backline-deploy` from Git in your app's directory.
Replace `COMMIT` with the full hash of the [Backline revision](https://github.com/tonewright/backline/commits/main/)
you reviewed. The crate is not on crates.io.

```sh
cargo add backline-deploy --git https://github.com/tonewright/backline --rev COMMIT
```

For launch and observation, use `backline_deploy::prelude`. Backline pins
[Prelude](NOTICES.md) directly. Adding another checkout can give you incompatible Rust types.

After [registering the installation and staging a release](docs/INTEGRATION.md), preview the
change and show `plan.steps` and `plan.bindings` to the player.

```rust
use backline_deploy::{Error, Installation, Intent, Plan, Report, Result};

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

Run `backline rpc` once per [JSON request](docs/PROTOCOL.md). Write the request to
stdin, close stdin and read the reply from stdout. Your launcher needs no Rust dependencies.
The [Python example](examples/managed.py) shows an existing runner checking its installation,
binding one launch to a verified runtime and continuing with a test client. Use Python 3.10 or later.

```sh
cargo build --locked
# Linux
python3 examples/managed.py target/debug/backline
# Windows
python examples/managed.py target/debug/backline.exe
```

For game-local placement, run [`external.py`](examples/external.py) with the same executable.
See the [command reference](docs/PROTOCOL.md) and [Linux archive instructions](CONTRIBUTING.md#linux-cli-archive).

## Reference

[Recovery](docs/PLACEMENT.md#recover-a-deployment) · [Test results and benchmarks](docs/VALIDATION.md) ·
[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Prelude revision](NOTICES.md)

Backline is [GPL-3.0-or-later](LICENSE). Runtime binaries have separate distribution terms.
