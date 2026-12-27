# Integrate a launcher

Start with the [Rust or CLI setup](../README.md). This guide uses Rust method names.
Other languages can use the [JSON commands](PROTOCOL.md).

## API responsibilities

| Component | Responsibility |
| --- | --- |
| Host | Discover and select a launcher, read its preferences, verify its identity, obtain consent, refresh its evidence and coordinate Play. |
| Backline | Check the registered game's requirements, installed content, signed layout, custody, recovery and exclusive launch reservation. |
| Prelude | Describe installations and supported routes, prepare commands and observe process activity. |
| Overtone | Establish runtime initialization and rendering in the selected client. |

Backline accepts a Prelude `Launch` through the same methods for each route.
For a bound command it includes route identity in the approval, including Steam
library and app ID where applicable. Removing those checks would allow a different
command to consume an approval. The Rust re-export keeps Prelude types compatible.

Add-on identifiers such as ReShade and OptiScaler select known file handling
rules. The Overtone handoff identifies a deployment owner. These stay explicit
because file placement and restoration depend on them. The v1 CLI exposes
generic dispatch and managed activation. The reviewed trial is Rust-only.

## Select discovery sources

Keep explicit roots, manual paths and generic launcher records in the host.
Use `game.discovery_hints()` to add optional sources. A missing hint skips
that source. The inert example accepts explicit paths without any hints.

| Hint | Host action |
| --- | --- |
| `kuro` | On Windows, read caller-supplied Kuro records through Prelude. |
| `hoyoplay_id` | Pass the supplied product ID to the HoYoPlay reader. |
| `steam_folder` | Survey Steam manifests and check this fallback basename under each trusted library's `steamapps/common`. Only manifests identify routes. |
| `matches_folder_name` | Filter immediate entries of user-selected containers before guarded lookup. |

```rust
use backline_deploy::Game;
use std::ffi::OsStr;

fn candidate_name(game: Game, name: &OsStr) -> bool {
    game.discovery_hints().is_some_and(|hints| hints.matches_folder_name(name))
}
```

Preserve source priority and report ambiguity. Verify every candidate's
executables and physical directory before grouping or selecting it.

## Find an existing registration

For one root, use `store.lookup_guarded(game, absolute_root)`. For several candidates,
share a discovery guard to check activity once per pass.

```rust
use backline_deploy::{Deployment, Game, Result, prelude::{Candidate, Steam}};

fn survey(store: &Deployment, game: Game, steam: &Steam) -> Result<Vec<(Candidate, Vec<String>)>> {
    let pass = store.discovery_guard(game)?;
    let found = steam.discover_guarded(&game.description()?, |root| {
        pass.lookup(root).map_err(std::io::Error::other)
    });
    for problem in found.problems() {
        eprintln!("{}", problem.error);
    }
    let mut choices = Vec::new();
    for candidate in found.games() {
        let guard = pass.lookup(candidate.install().root())?;
        choices.push((candidate.clone(), guard.bindings().to_vec()));
    }
    pass.check()?;
    Ok(choices)
}
```

Keep each Steam candidate even when several share a directory. A guard refusal never
authorizes an unguarded retry.
Use the same callback for `Game::locate_guarded`. The pass protects registration and excludes
cooperating starts. The lookup guard protects the destination during each read. A missing nested
directory has no identity. An unregistered directory has no binding IDs. Neither grants write access.

Select an ID explicitly. Hold `store.target(id)?.read_guard()?` for prefix and product reads.
Use `guard.registration()?` to revalidate the original typed target, view, physical directory and
shared binding IDs. Compare these with the reviewed selection. Drop all guards before reserving
or changing anything. JSON callers receive snapshots only.

## ZZZ writer exclusion

**Block ZZZ cutover while a legacy writer can still act independently.**
Backline `2783c42` returns false for `Game::Zzz.uses_overtone_custody()`.
In Overtone `153bf84d1` the ZZZ install table omits `changes_hands`, so
`turn::writing_where` takes no custody lock. A receipt, Stagehand owner
selection or successful inventory check cannot exclude that writer.
Backline guards only coordinate cooperating operations in the same store.
Do not use the [WuWa transfer](CUSTODY.md) or its recovery records for ZZZ.

The smallest contract with the current API is a single deployment writer.

1. The host must prevent new legacy writes and drain outstanding work for
   the physical client directory across aliases, prefixes and users. Cover
   startup, repair, update, removal, recovery, helpers and older builds.
   Keep the exclusion effective across restart and downgrade.
2. Before registration, resolve any legacy deployment with its owner under
   exclusive control. Verify idle state, completed recovery, restored originals
   and the remaining inventory. Stop on unknown ownership or missing evidence.
3. Route deployment changes through one shared `Deployment::open_user()` store.
   Recheck exclusion, directory identity and all bindings after consent and
   before each operation. Keep normal hold, journal and approval checks.
   Removal never re-enables legacy writes. A return needs separate review
   after the last user leaves and restoration is verified.

If both writers must remain available, **shared exclusion is missing**.
Both hosts and all Backline mutation and launch reservation paths would
need to honor the same exclusive lock keyed by physical
directory identity. Acquire it before internal locks, recheck identity and
durable owner under it, and hold it through each operation including first
registration and recovery. Refuse missing, conflicting or transitional owner
state and unresolved starts. A host-only lock cannot cover old binaries that
ignore it. This would require a separate agreement before enabling cutover.

## Register an installation

Use `Deployment::open_user()` in every application managing the same installation.
When `target.game.uses_overtone_custody()` is true, follow the shared
[lock order](CUSTODY.md#lock-order). For a stale registration, check
`target.supports_replacement_review()` before asking the existing binding for
`retirement()`. A stale path alone never authorizes registration or retirement.
Ask the player for the game root and a separate mod library. Both must exist.

```rust
use backline_deploy::{Deployment, Environment, Game, Placement, Result, Target};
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

Save the returned ID in the launcher's profile. Reopen it with `store.target(id)`.
Check `status.view` against the paths the Windows runtime sees.

- **Windows** uses `Environment::Windows`.
- **Proton** needs the existing prefix containing `drive_c` and `dosdevices`. Pick the account
  under `drive_c/users`. Its roaming and local folders must exist. Verify the game and library
  paths inside the runner's sandbox. Review the selection if the prefix moves or changes.
- **Multiple prefixes** can share one installation. Call `install.attach(selection)` with the same
  game, root and placement. Each prefix gets an ID, but all share one record of installed files
  (the receipt). Show all affected IDs (`plan.bindings`) before approval. Detach extra IDs with
  `unregister` before removal. Detaching leaves the files in place.

For an explicit [WuWa layout](ONE-WAY-IN.md), stage through `store.source` and check
`status.layout` on upgrades. The registration, launch route and prefix stay the same.

## Configure the profile

Ask separately before editing settings. `Edit::Paths` updates `Install` and `Library` for the
selected game. Changing the library clears Organize consent. Other settings stay intact.

```rust
use backline_deploy::{Edit, Installation, Result, SettingsPlan};

fn profile(target: &Installation, confirm: impl FnOnce(&SettingsPlan) -> bool) -> Result<bool> {
    let plan = target.settings(Edit::Paths)?;
    if plan.changed && confirm(&plan) {
        target.configure(plan.edit, &plan.revision)?;
    }
    Ok(!target.settings(Edit::Paths)?.changed)
}
```

The runtime reads `Overtone/settings.ini` under the user's roaming folder. Proton uses the selected
guest account. On Windows, `OVERTONE_HOME` overrides the base with `OVERTONE_HOME/Roaming`.
Backline accepts UTF-8 through format 3 and rejects duplicate path keys.

Stop other settings writers first. Backline checks both games for pending starts and replaces one
document atomically. After an interruption, read it again before asking for approval.

- Use `Edit::Build` after setting paths. The product supplies verified build and executable link
  IDs as big-endian bytes.
- For game-local WuWa, `Edit::Console` adds a tagged morph setting to `Client/Config/UserEngine.ini`.
  `Edit::RemoveConsole` removes only the unchanged tagged pair. Existing overrides stay intact.
  The editor accepts UTF-8 and little-endian UTF-16 with a BOM. Runtime removal keeps preferences.

## Stage a release

For coordinated product updates use the [catalog handoff](CATALOG.md). The calls below
use legacy layout defaults and follow the current store catalog on each call.
Stagehand chooses Standalone explicitly for a fresh local install. Keep the receipt
layout for updates and use [reviewed transitions](ONE-WAY-IN.md) for changes.

1. Confirm the user's choice and distribution terms. Fetch `index.toml` and its detached hex
   signature `index.toml.sig` into a trusted folder outside the game.
2. Call `store.resolve(game, version, directory)`. A verified newer index advances the stored
   sequence even if the requested release was withdrawn.
3. Use `store.missing(game, version)` to find missing or damaged files. Obtain each artifact
   from a trusted source under its import `name`. The compiler URL fragment identifies an archive
   member. Extract that file yourself.
4. Call `store.stage(game, version, directory)`. Backline verifies the files and reuses intact
   copies. [Preview and apply](../README.md#use-rust) an `Intent::Ensure` for the exact version.

Installation, repair and export require a current signed index. An unchanged installation can
start offline using an expired, previously accepted index. A known withdrawal still blocks Play.

`stage_with_progress` and `apply_with_progress` report the filename, completed count and total.
Return `false` to cancel between files. Completed imports remain available. Game-local changes
roll back or require [recovery](PLACEMENT.md#recover-a-deployment). Callbacks run under lock.
Queue UI updates without waiting or calling Backline again.

## Bind acquisition to a reviewed catalog

Read the accepted catalog even if selection fails. Preserve both outcomes. The host
must reconcile the snapshot with every other trusted floor before continuing.

```rust
use std::path::Path;
use backline_deploy::{AcceptedCatalog, Deployment, Error, Game, Release, Result, RuntimeLayout};

fn select(store: &Deployment, game: Game, layout: RuntimeLayout, version: &str,
          input: &Path) -> Result<(Option<AcceptedCatalog>, Result<Release>)> {
    let source = store.source(game, Some(layout))?;
    let result = source.resolve(version, input);
    let accepted = store.accepted_catalog()?;
    Ok((accepted, result))
}

fn stage(store: &Deployment, game: Game, approved: &AcceptedCatalog,
         selected: &Release, input: &Path) -> Result<()> {
    if selected.sequence() != approved.sequence() {
        return Err(Error::Stale);
    }
    let source = store.source(game, selected.layout())?.at_catalog(approved);
    let missing = source.missing(selected.version())?;
    if !missing.iter().all(|file| selected.artifacts().contains(file)) {
        return Err(Error::Stale);
    }
    // The host supplies these exact files in a private import directory.
    let staged = source.stage(selected.version(), input)?;
    if &staged != selected {
        return Err(Error::Stale);
    }
    Ok(())
}
```

Record the game, layout, machine, artifact list and both catalog fields with approval.
Verify the exact signed bytes against the updater catalog. The sequence alone cannot
identify a conflicting copy. Refresh both stores again before authorizing deployment.

## Check game arguments

After profile setup, pass the final argument list to `install.preflight(&arguments)`.
Include options set in Steam or the runner. Backline cannot see hidden options.
Recheck whenever the selection changes. `Game::requirements()` lists the alternatives.

| Game | Required | Incompatible |
| --- | --- | --- |
| WuWa | One of `-dx12` or `-d3d12` and exactly one of `-krqlv=sd`, `-krqlv=hd` or `-krqlv=uhd` | `-dx11`, `-d3d11` |
| ZZZ | `-force-d3d12` | `-force-d3d11` |

WuWa normally runs `view.starter` from `view.root`. Use the direct client only on explicit request.
SD is built in. HD and UHD need installed content and must be current. ZZZ uses one executable.

For both games, `begin_launch` checks the actual argument tokens of a direct
GameLocal Windows or UMU command. Raw Windows tails cannot pass this check.
Steam and independent launchers can have hidden options and remain the host's
responsibility.

### Review routine manual Play

Choose the route from the approved deployment history **before** asking for
consent. For an explicit Windows WuWa Standalone install without a saved
Proxy rollback, use `target.supports_external_current()` to offer review.
A migrated binding with saved rollback uses the [migration trial](#review-an-external-trial)
even when the rollback cache needs repair. Stop on any refusal. Never retry
via another route or generic `prepare_current` and `begin_dispatch`.

1. Establish one product owner and binding. Refresh writer eligibility,
   launcher path, identity and hash, user, selected installation, graphics,
   tier, tools and pending updates. Release read guards. Call
   `install.review_external_current(&options)?` with the complete graphics
   and tier choices under the same [option rules](#review-an-external-trial).
2. Bind the entire `ExternalCurrentReview` and host evidence to fresh,
   one-use consent. Compare its `preflight` with the reviewed route and
   `deployment_revision` with a ready, unchanged Backline repair plan.
   Show `ImplicitUnconfirmed` explicitly when no graphics flag was supplied.
   No option proves the active renderer.
3. Recheck approval and call `install.prepare_external_current(&review)?`.
   Refresh the host evidence again while reserved. Avoid nested Backline
   reads during the hold. Call
   `install.begin_external_current(&hold.token, &fresh_options)?` once.
4. Save the binding ID and `dispatch.session` privately. Start polling
   `install.observe_with_snapshot(&dispatch.session)?` before inviting one
   manual Play. After restart reopen the same binding and resume that session.
   An initial empty scan or a gap after the wrapper yields `Unknown`.
   `Running` can mean the wrapper alone. Only a client sighting followed by
   a clean idle scan completes normal observation.
5. Follow the [trial recovery rules](ONE-WAY-IN.md#observation-and-failure).
   Cancel only a known unused token. Never retry a lost dispatch reply.
   Failed scans and timeouts leave the hold unresolved. Reconcile only the
   exact hold after stopping delayed starts and confirming idle.

Review, reservation and dispatch validate the active signed catalog, installed
hashes, restoration backup, binding, custody, profile, options and tier.
A missing file or pending journal stops Play. The API performs no deployment,
repair, launch or rollback. The caller owns consent and launcher evidence.

### Review an external trial

The host selects and verifies the launcher. Backline selects policy from the
registered target. Use `target.supports_external_trial()` to decide whether
to offer review for that game, environment and placement. Preflight still
checks the binding and current evidence.
External here describes who starts the game. The files remain game-local.
For runtime files outside the game use [managed activation](ACTIVATION.md).

| Registered target | External trial policy |
| --- | --- |
| WuWa, Windows, one GameLocal binding | Review before transfer or after migration. Reservation requires signed Standalone with a ready saved Proxy rollback. |
| WuWa under Proton, other placements, multiple bindings | Unavailable |
| ZZZ and the disposable Example | Unavailable |

The Rust host owns consent, the identity of the external launcher and the
source of each option. Bind those to the review and refresh them before
dispatch. The [Stagehand handoff](ONE-WAY-IN.md#stagehand-handoff) describes
one integration through Kuro.

Call `install.preflight_external(&options)` before release and again after migration.
Pass just the complete graphics and texture choices from the reviewed route. Omit
unrelated launcher data such as account tokens. Keep unknown graphics or tier
switches in the input so they fail closed. Never recover from a refusal by dropping
a switch. If the launcher leaves graphics implicit, pass only the current tier.
A previous run or the set of downloaded tiers cannot select it for the user.

| Input | Result |
| --- | --- |
| One tier plus exactly one `-dx12` or `-d3d12` | `GraphicsSelection::ExplicitDx12` verifies the supplied request only |
| One tier with no graphics option | `GraphicsSelection::ImplicitUnconfirmed` requires separate informed Play consent |
| DX11, contradictory, repeated, unknown or missing tier options | Refuse |

SD is built in. For HD or UHD this review requires the selected directory and
`launcherDownloadConfig.json` with its three-part numeric version. A malformed
HD or UHD entry or a selected version behind its peer blocks the trial. A review
binds the selected directory identity and exact metadata bytes. It cannot verify
every texture file or detect a pending update outside Backline.

Keep the full `ExternalPreflight` in the approval alongside the signed file inventory
and host evidence. The following example starts **after** approval of the current
migration, rollback preview and trial. The callback refreshes the host inventory
and options without opening another Backline review during the reservation.

```rust
use backline_deploy::{Dispatch, Error, ExternalPreflight, Installation, Result};

fn manual_play(
    install: &Installation, version: &str, approved: &ExternalPreflight,
    rollback_revision: &str, options: &[String],
    refresh: impl FnOnce() -> Result<Vec<String>>,
) -> Result<Dispatch> {
    if install.preflight_external(options)? != *approved {
        return Err(Error::Stale);
    }
    let hold = install.prepare_external_trial(version, approved, rollback_revision)?;
    let fresh = match refresh() {
        Ok(options) => options,
        Err(error) => {
            install.cancel(&hold.token)?;
            return Err(error);
        }
    };
    install.begin_external_trial(&hold.token, &fresh)
}
```

Use the reviewed Backline `Intent::RollbackLayout` plan's `revision`. Both calls
rebuild that plan under lock and recheck the route. An error after attempting
dispatch requires hold inspection. On success save the session privately and
poll `observe_with_snapshot` while the user presses Play once in the launcher. No code
here launches anything. Never follow this with a Prelude start.

## Start a game

Hold `install.read_guard()?` while reading game files. Call `guard.check()?` between batches.
Stop all readers and drop the guards before writing or preparing a start. A CLI status reply
cannot keep a lock after the process exits.

For `managed_external`, follow [external activation](ACTIVATION.md#start-once).
For `game_local`, choose **one** reservation method.

| Installation | Method |
| --- | --- |
| [Reviewed external trial](#review-an-external-trial) | `prepare_external_trial` then only `begin_external_trial` |
| Already current on other routes | `prepare_current(release)` |
| Approved change still pending | `prepare_start(release, revision)` applies the approved `ensure` plan and reserves the start. Skip `apply`. |

A reservation blocks competing starts and changes until cancelled or resolved.
Keep the token private. Cancel an unused reservation with `install.cancel(&token)`.
If a reply is lost, check [launch recovery](PLACEMENT.md#recover-a-launch) before doing anything else.

### Start through Prelude

Use `backline_deploy::prelude` so the types match. The [Play example](../examples/play.rs)
runs the whole sequence.

1. Under a read guard, call `game.description()?.at(&root)?` and build a `Launch`.
   Check the [route](https://github.com/tonewright/prelude/blob/d9ef14288bafd69f657bef7840d62d3bf32d5d23/docs/INTEGRATIONS.md)
   and drop the guard before reserving.
2. After reserving, call `install.begin_launch(&reservation.token, launch)`. Backline checks the
   title, installation, prefix and command before consuming the token.
3. Save `bound.binding()` privately, then call `bound.start()` immediately and only once.
4. Poll `install.observe_session(&mut session)` on a worker. Reuse its snapshot for status.
   Calling `session.observe` separately would track a second history.
5. Keep watching through `Starting`, `Running` and `Unknown`. `Idle` clears the hold.
   Keep the session until you collect the launcher's exit status. It may outlive the game.

### Start through another launcher

For an ordinary unbound reservation call `begin_dispatch`, save the session ID privately and start the game once.
Poll `observe` or `observe_with_snapshot` with that ID. See [the Python example](../examples/external.py).

On Linux a matching thread label can report `Running` and block writes. Only
a complete client basename from the executable arguments confirms an external
handoff. After a label alone disappears, keep observing the unresolved hold.
Use `Snapshot::from_names` only with a complete survey of full image basenames.
For incomplete or shortened names use `Snapshot::failed` or `Snapshot::capture`.

Steam uses the recorded app ID and the player's Steam options. An existing Steam process may
ignore new environment variables. For non-Steam Proton launches, keep the same prefix and runner
throughout. Your launcher must map its arguments to the selected game.

## Own the files yourself

Skip delegation if your application only starts the game.

1. Before writing files, review and apply `Intent::Delegate { owner }` on one clean game-local
   registration. Backline records the original file hashes and blocks managed changes.
   Use a stable launcher ID. It serves only as a label.
2. After staging, call `export` for a private copy and `manifest.json` under Backline state.
   Your application owns activation, settings, updates, conflict handling and cleanup.
   An export grants no redistribution rights.
3. Restore the initial files, then review and apply `Intent::Reclaim { owner }` with the same ID.
   On WuWa, owner `overtone` must also release through [handoff v1](CUSTODY.md).
   Backline checks the original files even if the prefix or library is gone.
