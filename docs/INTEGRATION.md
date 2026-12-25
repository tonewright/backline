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
container visibility separately. A moved or recreated prefix requires review. Call `install.attach(selection)` to bind a second
existing prefix to the same root. The two registrations share one receipt. Show all `plan.bindings`
before a change. Unregister the extra bindings before removal. Detaching a binding leaves files intact.

## Review preferences separately

`Edit::Paths` preserves unrelated settings. It writes the selected game's Install and Library fields,
clearing Organize consent when the library changes. Confirm this separately from file deployment.
The library accepts UTF-8 settings through format 3. It refuses ambiguous duplicate path keys.
A product can pass its verified build and executable link as big-endian bytes with `Edit::Build`.
Do this after configuring paths. Only the product knows its game-specific build rules.

```rust
use overtone_deploy::{Edit, Installation, Result, SettingsPlan};

fn profile(target: &Installation, confirm: impl FnOnce(&SettingsPlan) -> bool) -> Result<bool> {
    let plan = target.settings(Edit::Paths)?;
    if plan.changed && confirm(&plan) {
        target.configure(plan.edit, &plan.revision)?;
    }
    Ok(!target.settings(Edit::Paths)?.changed)
}
```

On Windows the runtime profile is in Roaming/Overtone/settings.ini, including the product's
`OVERTONE_HOME` replay override. On Proton it is under the selected account's roaming folder.
Keep the normal user environment consistent. Runtime edits exclude competing Backline operations
and check both titles for holds. Drain independent settings writers first. A settings edit replaces
one document atomically. After an interrupted edit, re-read it before asking for approval again.

For WuWa, `Edit::Console` adds the tagged morph setting to Client/Config/UserEngine.ini.
`Edit::RemoveConsole` removes only the unchanged tagged pair. Existing overrides are preserved.
The editor supports UTF-8 and BOM-marked little-endian UTF-16 game INI files. These explicit edits
have their own lifetime. Removing a runtime never silently resets preferences.

## Acquire one exact release

1. Obtain the publisher's `index.toml` and detached hex `index.toml.sig` in a trusted directory outside
   any installation. The application owns transport, authentication, user prompts and update preferences.
2. Call `store.resolve(game, version, directory)`. A verified newer index advances the stored sequence
   even when your requested release has been withdrawn. Inspect `release.artifacts()`. Download only
   from origins your application trusts, or use approved offline files. The compiler URL fragment identifies
   an archive member. Supply its extracted bytes. Backline never unpacks an archive.
3. Put the required basenames in a trusted import directory. Call `store.stage(game, version, directory)`.
   Use `store.missing(game, version)` for a verified download list. Existing verified objects are reused. The store imports only known names and ignores unrelated files.
4. Ask for `Intent::Ensure { release: version }`, then present the preview. Require affirmative approval
   for a new installation, version change or displaced original. A release must have a current index for
   installation, repair and export. An unchanged managed installation may start offline with the last
   accepted signed index, even after expiry. A known withdrawal still blocks the start.

`stage_with_progress` and `apply_with_progress` supply the basename, completed count and total before
each file. Return false to cancel. Completed imports can be reused. Deployment rolls back earlier writes
or reports recovery required. Callbacks run inside locks. Publish progress to the UI without waiting for
it or reentering the store. HTTP range requests, temporary downloads and retry policy belong to the caller.

See the [reviewed install example](../README.md) for the commit step.

## Own exactly one start

Validate graphics arguments, profile, library settings, entry point and any title-specific tier before
making changes. Inspect `status.requirements` or call `Game::requirements()`. These are lists of alternatives,
never a command line. The launcher must check the effective profile, including any options supplied by Steam.

| Game | Default start | Required arguments |
| --- | --- | --- |
| WuWa | `view.starter` from `view.root`. Use the direct client only on explicit request. | One of `-dx12` or `-d3d12` and exactly one installed current tier, `-krqlv=sd`, `-krqlv=hd` or `-krqlv=uhd`. Reject `-dx11` and `-d3d11`. |
| ZZZ | Starter and client coincide. | `-force-d3d12`. Reject `-force-d3d11`. |

Pass a tokenized argument vector to `install.preflight(&arguments)` after profile setup. SD is built in.
HD and UHD need their content directories. A known older bundle is refused. No API can inspect options
a runner hides. Check again if the effective launch selection changes.

Hold `install.read_guard()?` for each bounded read of the installation. Call `guard.check()?` between
batches to catch starts outside the store. A CLI status reply cannot hold an OS lock after it exits.
Drain application readers first. Use `prepare_current` for an unchanged release. For a
reviewed ensure use `prepare_start` with the revision instead of `apply`. Keep the reservation private.

### Start through Prelude

The [complete Play example](../examples/play.rs) runs this sequence with disposable files. Use the
Prelude types re-exported by `overtone_deploy::prelude` so the launch and deployment types agree.

1. With a read guard, build the selected `Launch`. Drop the guard before preparing a reservation.
   Call `prepare_start` for a reviewed installation or `prepare_current` for an unchanged one.
2. Call `install.begin_launch(&reservation.token, launch)`. Backline checks the title, canonical
   installation, prefix and command before consuming the token. If validation fails before consumption,
   cancel the prepared reservation with `install.cancel(&reservation.token)`. For an uncertain write,
   inspect status before proceeding.
3. Save `bound.binding()` privately for crash recovery. Call `bound.start()` immediately and only once.
   The application controls the actual dispatch. A consumed token cannot be cancelled. Losing the bound
   request or getting an uncertain launch error leaves the hold intact.
4. Poll `install.observe_session(&mut session)` on a worker. It returns Prelude activity and the fresh
   snapshot used to decide it. Reuse that snapshot for status. Let this call own observation throughout.
   Calling `session.observe` separately would maintain a different history and poll the dispatcher twice.
5. On `Idle` the durable hold has cleared. Keep watching through `Starting`, `Running` and `Unknown`.
   Retain the session to reap the dispatcher. A wrapper can exit before the game starts, and a persistent
   launcher can outlive it. Use [recovery](PLACEMENT.md) for a lost session.

### Start through another launcher

Use `begin_dispatch` for an independent owner. Store the returned session ID before dispatching once.
Poll `observe` or `observe_with_snapshot` with that ID. A launcher with a private command protocol owns
the mapping of its arguments to the selected game. The ID-only path has no direct client handle.
The JSON CLI supports this flow unchanged. It never accepts a caller's claim that the game exited.

| Owner | Dispatch choice |
| --- | --- |
| Rust application using Prelude | Use `Game::description` to obtain a Prelude game description. Select an installation before preparing. Start your validated route after authorization. Retain the Prelude session to reap the dispatcher and track its own evidence. |
| Steam | Launch the selected title through its recorded app ID. Have the user configure required Steam options. Do not rely on new environment variables reaching an already running Steam client. |
| Non-Steam Proton manager | Use the same existing prefix and chosen runner throughout. A Prelude adapter can dispatch through UMU. Keep game arguments separate. |
| Independent launcher | Use your own start routine. The example uses a stand-in. No Prelude API or second start is required in the external process. |

The [pinned Prelude guide](../vendor/prelude-launch/docs/INTEGRATIONS.md) explains the Rust routes.
Both Rust observation paths return a reusable snapshot. An independent launcher can also use the JSON protocol.

## Let Backline manage a runtime outside the game

Use [external activation v1](ACTIVATION.md) for a launcher that can consume a private directory.
`prepare_activation` and `begin_activation` replace the game-local reservation and dispatch calls.
Existing process observation and recovery still apply. The [launcher example](../examples/managed.py)
runs the exchange end to end.

## Own the files yourself

After staging, call `export`. The result is a separate directory under Backline state containing verified
copies under their runtime basenames and `manifest.json`. Keep it private. The caller owns that directory,
must remove it when finished, and handles activation, settings, updates, conflicts and restoration itself.
Never combine provider-owned placement and Backline-managed placement for the same target. Export conveys no right to
redistribute a runtime and no evidence that a particular runner can activate it outside the game.

If your launcher owns placement, review and apply `Intent::Delegate { owner }` on a single clean
registration before writing anything. This records fixed-slot fingerprints and blocks managed operations.
Use a stable launcher ID. It is a coordination label, never a credential. After restoring the initial
files, review and apply `Intent::Reclaim { owner }`. This checks the recorded slots even if the old
prefix or mod library was removed. The launcher owns the lifetime of copies made by `export`.
A launcher that only dispatches a Backline-managed installation should skip delegation.
