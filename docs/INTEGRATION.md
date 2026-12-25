# Integrate a launcher

**Status:** built, 2026-12-25. Public Rust and JSON integration for caller-owned launches.

Start with a checkout of this repository. Add `overtone-deploy = { path = "../backline" }` to a Rust
consumer's dependencies, adjusting the path to your checkout. The package is unpublished. For a tool
in another language, build `cargo build --release --locked` and use the native executable for the host OS.
See the [Python example](../examples/external.py) and [wire reference](PROTOCOL.md).

## Select a profile

Ask the user for an existing game root and a separate mod library. Use `Deployment::open_user()` in all
clients that manage the same target. Keep the opaque ID returned by `register` in the launcher's profile.
Reopen with `store.target(id)`. Status reports the expected root, starter, client and library paths. Verify those values
against the profile the Windows runtime actually reads. The owner must configure Overtone, select the correct
game and handle any runtime terms before acquisition. Backline never copies a complete settings file.

```rust
use overtone_deploy::{Deployment, Environment, Game, Placement, Result, Target};
use std::path::PathBuf;

fn register(root: PathBuf, library: PathBuf, prefix: PathBuf, user: String) -> Result<String> {
    let store = Deployment::open_user()?;
    let install = store.register(Target {
        game: Game::Wuwa, root, library,
        environment: Environment::Proton { prefix, guest_user: user },
        placement: Placement::GameLocal,
    })?;
    Ok(install.id().to_owned())
}
```

Choose `Environment::Windows` for a native Windows game. For Proton supply the prefix containing `drive_c`
and `dosdevices`, plus the user under `drive_c/users`. The prefix must already have its C drive, roaming
and local directories. The root, starter, client and library must resolve back to their selected host paths. Verify
container visibility separately. A moved or recreated prefix requires review. One physical binaries
directory has one active registration. Remove and unregister it before changing owners.

## Acquire one exact release

1. Obtain the publisher's `index.toml` and detached hex `index.toml.sig` in a trusted directory outside
   any installation. The application owns transport, authentication, user prompts and update preferences.
2. Call `store.resolve(game, version, directory)`. A verified newer index advances the stored sequence
   even when your requested release has been withdrawn. Inspect `release.artifacts()`. Download only
   from origins your application trusts, or use approved offline files. The compiler URL fragment identifies
   an archive member. Supply its extracted bytes. Backline never unpacks an archive.
3. Put the required basenames in a trusted import directory. Call `store.stage(game, version, directory)`.
   Existing verified objects are reused. The store imports only known names and ignores unrelated files.
4. Ask for `Intent::Ensure { release: version }`, then present the preview. Require affirmative approval
   for a new installation, version change or displaced original. A release must have a current index for
   installation, repair and export. An unchanged managed installation may start offline with the last
   accepted signed index, even after expiry. A known withdrawal still blocks the start.

See the [reviewed install example](../README.md) for the commit step.

## Own exactly one start

Validate graphics arguments, profile, library settings, entry point and any title-specific tier before
making changes. Inspect `status.requirements` or call `Game::requirements()`. These are lists of alternatives,
never a command line. The launcher must check the effective profile, including any options supplied by Steam.

| Game | Default start | Required arguments |
| --- | --- | --- |
| WuWa | `view.starter` from `view.root`. Use the direct client only on explicit request. | One of `-dx12` or `-d3d12` and exactly one installed current tier, `-krqlv=sd`, `-krqlv=hd` or `-krqlv=uhd`. Reject `-dx11` and `-d3d11`. |
| ZZZ | Starter and client coincide. | `-force-d3d12`. Reject `-force-d3d11`. |

Drain application readers first. Use `prepare_current` for an unchanged release. For a
reviewed ensure use `prepare_start` with the revision instead of `apply`. Keep the reservation private.

Call `cancel` if the user backs out before dispatch. Otherwise consume the token with `begin_dispatch` and
start exactly once. Keep the returned session ID and poll `observe` from a worker. Respect pending and active
holds across the whole application. If a wrapper exits before a client appears, keep observing. A timeout
cannot establish that another tool will never submit the launch.

| Owner | Dispatch choice |
| --- | --- |
| Rust application using Prelude | Use `Game::description` to obtain a Prelude game description. Select an installation before preparing. Start your validated route after authorization. Retain the Prelude session to reap the dispatcher and track its own evidence. |
| Steam | Launch the selected title through its recorded app ID. Have the user configure required Steam options. Do not rely on new environment variables reaching an already running Steam client. |
| Non-Steam Proton manager | Use the same existing prefix and chosen runner throughout. A Prelude adapter can dispatch through UMU. Keep game arguments separate. |
| Independent launcher | Use your own start routine. The example uses a stand-in. No Prelude API or second start is required in the external process. |

The [pinned Prelude guide](../vendor/prelude-launch/docs/INTEGRATIONS.md) explains the Rust routes.
Rust callers can use `overtone_deploy::prelude` to share the exact same types. Use
`observe_with_snapshot` to reuse the poll for Prelude and all status displays in one refresh. An equally valid split is to use the JSON protocol and keep your own launcher library.

## Own the files yourself

After staging, call `export`. The result is a separate directory under Backline state containing verified
copies under their runtime basenames and `manifest.json`. Keep it private. The caller owns that directory,
must remove it when finished, and handles activation, settings, updates, conflicts and restoration itself.
Never combine managed placement and external activation for the same target. Export conveys no right to
redistribute a runtime and no evidence that a particular runner can activate it outside the game.
