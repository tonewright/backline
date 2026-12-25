# Backline

**Status:** partly built, 2026-12-25. Unreleased Rust library and native CLI for Windows and Linux x64. Live game validation is pending.

Backline prepares a Windows game for Overtone and puts the original files back when the player removes it.
Use it behind **Install**, **Repair** and **Play** in your launcher. On Linux your launcher and Backline run
natively while the game runs through Proton.

- **Preview a change.** See which files would be created, preserved, replaced or restored. A conflict
  blocks the whole installation. If the files change after approval, Backline asks for a fresh plan.
- **Keep an existing setup intact.** Backline saves the game's original shader compiler, leaves borrowed
  support files alone and can undo interrupted work. Explicit migration previews cover matching releases,
  selected ReShade and OptiScaler placements and a compiler changed by a game patch.
- **Keep the runtime outside the game.** A compatible launcher can use a managed directory, review
  graphics conflicts and switch versions without editing game files.
- **Start from your own launcher.** Reserve a start, dispatch the game once and follow the client after
  the wrapper exits. A second cooperating launcher cannot deploy during the handoff.

Your application chooses the installation and release, downloads the required files, configures the
runtime and starts the game. Backline checks the signed release index and file contents. It runs no
service, requests no administrator rights and has no dependency on a specific Proton distribution.

## Try it without a game

From this checkout with Rust 1.95 and a native linker, run the [Rust example](examples/launcher.rs).

```sh
cargo run --locked --example launcher
```

You should see a `create` step for `backline-example.txt`, then `Installed generation 1` and
`Restored the original installation.` The example works in a temporary directory, cancels the proposed
start and cleans up. No runtime, game account or neighboring repository is needed.

## Run the full Play flow

```sh
cargo run --locked --example play
```

The [combined example](examples/play.rs) deploys a text fixture, authorizes a single start, launches
a copy of itself through Prelude and verifies that Backline refuses removal while the client runs.
When the client exits, Backline clears the hold and restores the original installation.

On Windows the example runs the copied program directly. On Linux it uses a disposable prefix and a
stand-in for `umu-run`. The client runs natively on each host. Use an executable local temporary
directory and run the examples one at a time. No game, Proton installation or runtime DLL is needed.

## Add deployment to a Rust application

Add `overtone-deploy = { path = "../backline" }` to your dependencies, adjusting the path to your checkout.
The package is unpublished. With a registered installation and a staged release, a reviewed change takes
one plan and one commit.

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

Show `plan.steps` to explain a refusal or ask for approval. `plan.apply` rechecks that exact selection and
revision under a lock. A repeat deployment of an unchanged release rewrites neither its files nor its receipt.
Before Play, check `target.settings(Edit::Paths)` and show any changes for separate approval. Validate
the effective game arguments with `target.preflight(&arguments)`. Keep a `target.read_guard()?` alive
while reading game files and drop it before a write or start. For a Prelude launch, pass the reviewed request to `install.begin_launch`, call `start` on the
returned request, then poll `install.observe_session`. The [integration guide](docs/INTEGRATION.md)
covers the full sequence, including multiple prefixes and file ownership.

## Connect another launcher

Any launcher can use `overtone-deploy rpc` through stdin and stdout. Choose who owns the files.

| Your launcher needs to… | Start here |
| --- | --- |
| Start an existing game-local deployment | [Dispatch a game and observe it](examples/external.py) |
| Keep a runtime outside the game, switch versions and check competing tools | [Consume a managed runtime](examples/managed.py) and [implement activation v1](docs/ACTIVATION.md) |
| Take full responsibility for placement and removal | [Export a verified copy and coordinate ownership](docs/INTEGRATION.md#own-the-files-yourself) |

Try the managed example with Python 3.10 or later. It shows a graphics conflict, stages an inert
runtime, verifies the activation manifest, starts a stand-in client and collects the unused copy.
Linux uses a disposable prefix with a real drive mapping. No game, Proton installation or network
connection is needed to run the example after building.

```sh
cargo build --locked
# Linux
python3 examples/managed.py target/debug/overtone-deploy
# Windows
python examples/managed.py target/debug/overtone-deploy.exe
```

Expect `Observed the client and collected the unpinned runtime.` See the [JSON reference](docs/PROTOCOL.md)
for all operations and [Linux packaging](CONTRIBUTING.md#linux-cli-archive) for the standalone CLI archive.

## What works today

| Target | Current behavior |
| --- | --- |
| Wuthering Waves | Inspect a nested client directory and manage the proxy, D3D12 stub, compiler and eligible startup library. |
| Zenless Zone Zero | Manage the single D3D12 runtime layout. A conflicting DXGI library blocks placement. |
| Linux with Proton | Share a deployment across existing prefixes and configure the guest paths separately. The caller chooses Steam, UMU or another launcher. |
| Manual installations and add-ons | Adopt exact signed proxies on approval. Move or park confirmed WuWa tools. Unknown active chains block installation. |
| Managed external activation | Backline prepares a verified directory and handoff. A compatible adapter must activate the runtime. Live game qualification is pending. |
| Prefix-only activation | Refused without a game-local fallback until verified in a real game. |

**Before using a real installation**, read the [compatibility review](docs/COMPATIBILITY.md). The examples
and tests use disposable files. Overtone and Timbre do not yet share Backline's lock. Never let independent
installers manage the same directory.

## Reference

- [Placement and recovery](docs/PLACEMENT.md) explains how to restore a file or release an abandoned start.
- [Performance and validation](docs/VALIDATION.md) separates process, file and hashing costs.
- [Security](SECURITY.md) defines the trust boundary. [Contributing](CONTRIBUTING.md) lists the checks.

Backline includes a [pinned Prelude revision](NOTICES.md). The tooling is licensed under
[GPL-3.0-or-later](LICENSE). Runtime binaries are distributed separately under their own terms.
