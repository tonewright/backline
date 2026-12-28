# Integrate a launcher

Use this guide to add game-local deployment and launch tracking to a Rust
launcher. For other languages, use Stagehand's integration interface.
For a runtime outside the game, see [external activation](ACTIVATION.md).

1. [Find the game](#select-discovery-sources) and [register the chosen installation](#register-an-installation).
2. [Configure the profile](#configure-the-profile), [stage the release](#stage-a-release) and [review the changes](ONE-WAY-IN.md#apply-one-reviewed-change).
3. [Check arguments](#check-game-arguments) and [reserve one start](#start-a-game).

## API responsibilities

| Component | Responsibility |
| --- | --- |
| Host | Discover and select a launcher, read its preferences, verify its identity, obtain consent, refresh its evidence and coordinate Play. |
| Backline | Check the registered game's requirements, installed content, signed layout, recovery and exclusive launch reservation. |
| Prelude | Describe installations and supported routes, prepare commands and observe process activity. |
| Overtone | Establish runtime initialization and rendering in the selected client. |

Use `backline_deploy::prelude` so the launch and observation types match.
Prelude's `GameFiles` describes the checked game folder. A `prelude::LaunchTarget`
pairs those files with Windows or a Proton prefix. Backline's `Target` adds the
deployment policy and mod library. An `Installation` refers to a stored registration.
A bound command includes the route, Steam library and app ID where applicable.
Reviewed manual Play requires the Rust API.

## Select discovery sources

Keep explicit roots, manual paths and generic launcher records in the host.
Use `game.discovery_hints()` to add optional sources. A missing hint skips
that source. The inert example accepts explicit paths without any hints.

| Hint | Host action |
| --- | --- |
| `kuro` | On Windows, read caller-supplied Kuro records through Prelude. |
| `hoyoplay_id` | Pass the supplied product ID to the HoYoPlay reader. |
| `steam_folder` | Survey Steam manifests and check this fallback basename under each trusted library's `steamapps/common`. Only direct manifest matches identify launch routes. |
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

When using `prelude::Search::OneLevel`, check `candidate.is_nested()`. Nested
matches can identify files for inspection. Steam cannot launch a specific child directory.

Use `Deployment::open_user()` for guarded discovery of both games. Keep each Steam
candidate even when several share a directory. A guard refusal never authorizes
an unguarded retry.
Use the same callback with `description.at_guarded(root, acquire)` for a known
root or `description.locate_guarded(folder, acquire)` for a possible parent.
The pass protects registration and excludes
cooperating starts. The lookup guard protects the destination during each read. A missing nested
directory has no identity. An unregistered directory has no binding IDs. Neither grants write access.

Select an ID explicitly. Hold `store.target(id)?.read_guard()?` for prefix and product reads.
Use `guard.registration()?` to revalidate the original typed target, view, physical directory and
shared binding IDs. Compare these with the reviewed selection. Drop all guards before reserving
or changing anything.

## Read registration status during Play

Reopen the saved ID and call `install.registration_status(&snapshot)?`.
The returned `(Registration, Status)` comes from one record under shared locks.
Compare `registration.target` with the entire expected `Target`, then check
the ID, directory identity, view, peer bindings and host provider evidence.
The call verifies the starter and client paths, physical directory, library
and guest mapping. It skips deployed modules, cache objects and backups.

The sample works while prepared, dispatched or running. Activity uses the
supplied process snapshot and the game-wide hold. A hold can belong to
another binding. Sampling cannot record a client sighting, clear a hold,
authorize a launch or establish that files are safe to read. The result
carries no lease. Keep `read_guard()` and `lookup_guarded` for idle reads.

On a busy store, changed mapping, missing client, pending transaction or
quarantined binding, report that verified status is unavailable. Use the
saved dispatch ID for [observation and recovery](PLACEMENT.md#recover-a-launch)
even if the registration can no longer be sampled.

## Register an installation

Make Backline the [only deployment writer](COMPATIBILITY.md), including during
startup and uninstall. Use `Deployment::open_user()` in every process.
For a stale registration, check
`target.supports_replacement_review()` before asking the existing binding for
`retirement()`. A stale path alone never authorizes registration or retirement.
Ask the player for the game root and a separate mod library. Both must exist.

If your launcher must recover a lost registration reply, [reserve and save
the ID](PLACEMENT.md#recover-a-registration) before committing. The simpler
example below receives the ID only after registration succeeds.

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

Game-local installations use [Standalone](ONE-WAY-IN.md). On upgrade, check
`status.layout` and keep the registered placement, launch route and prefix.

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

For coordinated product updates use the [catalog handoff](CATALOG.md).
Use `let source = store.source(game)` for acquisition. By default each
operation follows the current store catalog.

1. Confirm the user's choice and distribution terms. Fetch `index.toml` and its detached hex
   signature `index.toml.sig` into a trusted folder outside the game.
2. Call `source.resolve(version, directory)`. A verified newer index advances the stored
   sequence even if the requested release was withdrawn.
3. Use `source.missing(version)` to find missing or damaged files. Obtain each artifact
   from a trusted source under its import `name`. The compiler URL fragment identifies an archive
   member. Extract that file yourself.
4. Call `source.stage(version, directory)`. Backline verifies the files and reuses intact
   copies. [Preview and apply](../README.md#library) an `Intent::Ensure` for the exact version.
   If a development build is active, review [`ReturnToSigned`](HOST-BUILDS.md#review-and-checkpoint-a-switch) instead.

For a catalog runtime, installation, repair, export and reviewed manual Play
require a current signed index. [Local development builds](HOST-BUILDS.md)
have a separate producer check and explicit selection.
For an unchanged installation, `prepare_current` permits an expired, previously
accepted index. A known withdrawal still blocks launch.

`stage_with_progress` and `apply_with_progress` report the filename, completed count and total.
Return `false` to cancel between files. Completed imports remain available. Game-local changes
roll back or require [recovery](PLACEMENT.md#recover-a-deployment). Callbacks run under lock.
Queue UI updates without waiting or calling Backline again.

## Bind acquisition to a reviewed catalog

Read the accepted catalog even if selection fails. Preserve both outcomes. The host
must reconcile the snapshot with every other trusted floor before continuing.

```rust
use std::path::Path;
use backline_deploy::{AcceptedCatalog, Deployment, Error, Game, Release, Result};

fn select(store: &Deployment, game: Game, version: &str,
          input: &Path) -> Result<(Option<AcceptedCatalog>, Result<Release>)> {
    let source = store.source(game);
    let result = source.resolve(version, input);
    let accepted = store.accepted_catalog()?;
    Ok((accepted, result))
}

fn stage(store: &Deployment, game: Game, approved: &AcceptedCatalog,
         selected: &Release, input: &Path) -> Result<()> {
    if selected.sequence() != approved.sequence() {
        return Err(Error::Stale);
    }
    let source = store.source(game).at_catalog(approved);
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

## Review changes

Use `install.review(intent)?` for game-local changes. Inspect the returned
`inspection` and `plan` together. Check `plan.ready()`, the affected
`bindings` and every step before approval. A receipt change can advance
the generation without changing files.

Ready WuWa and ZZZ plans include `plan.local` for installation, updates,
repair and removal. This includes unchanged Ensure and supported v1 ZZZ
receipts. Blocked plans omit it.

Compare `local.before` and `local.after`. Check `origin()` on each inventory
to distinguish a signed release, a development build and an empty registration.
Each inventory also includes the layout, file hashes by basename, borrowed
names and original compiler.
Inventories also contain unowned files. After removal, the release and layout
are absent. The file list still includes retained support and restored originals.
Use the reviewed steps and previous ownership to determine which files belong
to the deployment.

Call `plan.apply(&install)?` after approval. Keep the revision and binding
for [recovery](PLACEMENT.md#recover-a-deployment).

## Check game arguments

After profile setup, pass the final argument list to `install.preflight(&arguments)`.
Include options set in Steam or the runner. Backline cannot see hidden options.
Recheck whenever the selection changes. `Game::requirements()` lists the alternatives.

| Game | Required | Incompatible |
| --- | --- | --- |
| WuWa | One of `-dx12` or `-d3d12` and exactly one of `-krqlv=sd`, `-krqlv=hd` or `-krqlv=uhd` | `-dx11`, `-d3d11` |
| ZZZ | `-force-d3d12` | `-force-d3d11` |

WuWa normally runs `view.starter` from `view.root`. Use the direct client only on explicit request.
ZZZ uses one executable. WuWa includes SD. For HD or UHD, direct preflight
requires the selected content folder. If both tier versions are available,
it rejects a selected tier older than its peer. [Manual Play](#manual-play-options)
also requires version metadata.

For both games, `begin_launch` checks the actual argument tokens of a direct
GameLocal Windows or UMU command. Raw Windows tails cannot pass this check.
Steam and independent launchers can have hidden options and remain the host's
responsibility.

### Review routine manual Play

Use `target.supports_external_play()` to offer manual Play through a launcher
such as Kuro. Review requires a single Windows WuWa game-local binding with
a current signed Standalone deployment. Stop on refusal. Never retry through
generic dispatch.

1. Confirm a single deployment writer and the selected binding. Verify the
   launcher path, identity and hash, user, installation, graphics options,
   tier, tools and pending updates. Release read guards. Call
   `install.review_external_play(&options)?` with the complete graphics
   and tier choices under the same [option rules](#manual-play-options).
2. Bind the entire `ExternalPlayReview` and host evidence to fresh,
   one-use consent. Compare its `preflight` with the reviewed route and
   `deployment_revision` with a ready, unchanged Backline repair plan.
   Show `ImplicitUnconfirmed` explicitly when no graphics flag was supplied.
   No option proves the active renderer.
3. Recheck approval and call `install.prepare_external_play(&review)?`.
   Refresh the host evidence again while reserved. Avoid nested Backline
   reads during the hold. Call
   `install.begin_external_play(&hold.token, &fresh_options)?` once.
4. Save the binding ID and `dispatch.session` privately. Start polling
   `install.observe_with_snapshot(&dispatch.session)?` before inviting one
   manual Play. After restart reopen the same binding and resume that session.
   An initial empty scan or a gap after the wrapper yields `Unknown`.
   `Running` can mean the wrapper alone. Only a client sighting followed by
   a clean idle scan completes normal observation.
5. Follow the [observation and recovery rules](ONE-WAY-IN.md#observation-and-failure).
   Cancel only a known unused token. Never retry a lost dispatch reply.
   Failed scans and timeouts leave the hold unresolved. Reconcile only the
   exact hold after stopping delayed starts and confirming idle.

Review, reservation and dispatch validate the active signed catalog, installed
hashes, restoration backup, binding, profile, options and tier.
A missing file or pending journal stops Play. The API performs no deployment,
repair, launch or rollback. The caller owns consent and launcher evidence.

### Manual Play options

Use `install.preflight_external(&options)` for route review alone.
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
HD or UHD entry or a selected version behind its peer blocks Play. A review
binds the selected directory identity and exact metadata bytes. It cannot verify
every texture file or detect a pending update outside Backline.

## Start a game

Hold `install.read_guard()?` while reading game files. Call `guard.check()?` between batches.
Stop all readers and drop the guards before writing or preparing a start. A saved status snapshot
holds no lock.

For `managed_external`, follow [external activation](ACTIVATION.md#start-once).
For `game_local`, choose **one** reservation method.

| Installation | Method |
| --- | --- |
| [Manual Play](#review-routine-manual-play) | `prepare_external_play` then only `begin_external_play` |
| Already running adapter with explicit game options | `prepare_runner` then only `begin_runner` |
| Already current on other routes | `prepare_current(release)` |
| Approved change still pending | `prepare_start(release, revision)` applies the approved `ensure` plan and reserves the start. Skip `apply`. |

A reservation blocks competing starts and changes until cancelled or resolved.
Keep the token private. Cancel an unused reservation with `install.cancel(&token)`.
If a reply is lost, check [launch recovery](PLACEMENT.md#recover-a-launch) before doing anything else.

### Start through Prelude

Use `backline_deploy::prelude` so the types match. The [Play example](../examples/play.rs)
runs the whole sequence.

1. Under a read guard, call `game.description()?.at(&root)?` and build a `Launch`.
   Check the [route](https://github.com/tonewright/prelude/blob/418ceeac7d545e23ff9c85df0093d6e5827342af/docs/INTEGRATIONS.md)
   and drop the guard before reserving.
2. After reserving, call `install.begin_launch(&reservation.token, launch)`. Backline checks the
   title, installation, prefix and command before consuming the token.
3. Save `bound.binding()` privately, then call `bound.start()` immediately and only once.
4. Poll `install.observe_session(&mut session)` on a worker. Reuse its snapshot for status.
   Calling `session.observe` separately would track a second history.
5. Keep watching through `Starting`, `Running` and `Unknown`. `Idle` clears the hold.
   Keep the session until you collect the launcher's exit status. It may outlive the game.

### Start through another launcher

For an existing runner, build a `LaunchProfile` from the effective arguments
and tools. Bind the reviewed runner, prefix session, target and final command
in a [presentation](ACTIVATION.md). Call `prepare_runner(release, &profile, &identity)`
for the current game-local deployment. Recompute both inputs immediately before
`begin_runner(&token, &profile, &identity)`. Backline checks the explicit
graphics and texture options at both calls. Save the returned session privately
before continuing once. Do not start a second runner or fall back on refusal.

Use `begin_dispatch` only for an ordinary `prepare_current` or `prepare_start`
reservation. Save the session ID privately and start the game once.
Poll `observe` or `observe_with_snapshot` with that ID.

On Linux a matching thread label can report `Running` and block writes. Only
a complete client basename from the executable arguments confirms an external
handoff. After a label alone disappears, keep observing the unresolved hold.
Use `Snapshot::from_names` only with a complete survey of full image basenames.
For incomplete or shortened names use `Snapshot::failed` or `Snapshot::capture`.

Steam uses the recorded app ID and the player's Steam options. An existing Steam process may
ignore new environment variables. For non-Steam Proton launches, keep the same prefix and runner
throughout. Your launcher must map its arguments to the selected game.

## Handle failures

Use `Error::code()` for program decisions. Display text can change.

| Code | Next step |
| --- | --- |
| `busy`, `active`, `activity_unknown` | Wait. Keep files unchanged. |
| `stale_plan`, `conflict` | Inspect again and request fresh approval. A consumed token is also stale. |
| `setup_required`, `layout_unverified`, `unsafe_path` | Correct the selection or report an unsupported layout. |
| `release_rejected` | Check signature, expiry, version, compatibility and staged files. |
| `cancelled` | Inspect the committed state. |
| `missing_original` | Keep the receipt and recover the original from a trusted backup. |
| `shared_store_required` | Resolve the shared per-user store before retrying. |
| `replacement_review_required` | Review the obsolete registration and its replacement separately. |
| `quarantined` | Inspect retirement. Reactivation needs the original directory. |
| `registration_uncertain` | Check disk state and look up the registration under a guard before retrying. |
| `permission_refused`, `io` | Check access and disk state. Never elevate the launcher. |
| `record_invalid`, `recovery_required` | Preserve state and follow [deployment recovery](PLACEMENT.md#recover-a-deployment). |

**Lost reply or timeout?** Check `status.generation` and `last_revision`. A matching revision
confirms the last state-changing plan. No-ops leave it unchanged. Later changes can obscure
earlier results. Installation may have succeeded even if reservation failed.
Never repeat dispatch. Follow [launch recovery](PLACEMENT.md#recover-a-launch).
