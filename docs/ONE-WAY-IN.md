# WuWa game-local layouts

Stagehand selects Standalone explicitly for fresh game-local installs. Backline preserves
Proxy for legacy WuWa receipts and callers that omit a layout. Standalone still needs
gameplay qualification. Both use `Game::Wuwa`, `Placement::GameLocal` and `Client/Binaries/Win64`.
Layout choice leaves the starter, client, graphics requirements, texture tier and prefix
unchanged. A manual Windows Kuro trial has a separate launch review.

| Destination | Explicit Proxy | Standalone |
| --- | --- | --- |
| `dxcompiler.dll` | Pinned compiler | Same compiler |
| `overtone.settings.json` | Signed schema | Same schema |
| `d3d12.dll` | `overtone-d3d12.dll` | `overtone-d3d12-runtime.dll` |
| `dxgi.dll` | `overtone-dxgi.dll` | Absent |
| `version.dll` | `overtone-start.dll` | Absent |

## Acquire and preview

Use a private import folder with a signed index and signature. For a migration, stage both
layouts at the installed version. For rollback after an upgrade, stage Standalone at the
current version and Proxy at `status.rollback_release`. Acquisition never changes game files.

```rust
use std::path::Path;
use backline_deploy::{Deployment, Game, Installation, Intent, Placement, Plan, Result, RuntimeLayout};

fn preview(store: &Deployment, install: &Installation, version: &str, import: &Path) -> Result<Plan> {
    use RuntimeLayout::{Proxy, Standalone};
    let supported = Game::Wuwa.runtime_layouts(Placement::GameLocal);
    assert!(supported.contains(&Standalone));

    for layout in [Proxy, Standalone] {
        let source = store.source(Game::Wuwa, Some(layout))?;
        source.resolve(version, import)?;
        // The launcher supplies any missing artifacts in the import folder.
        source.stage(version, import)?;
    }
    install.plan(Intent::MigrateLayout { layout: Standalone })
}
```

Use `source.missing(version)?` to list outstanding downloads. Keep import names distinct.
The stub and standalone runtime share a destination and must have different digests.
Each transition checks the current signed catalog, every required cached object,
the deployed files and any original compiler backup.

## Apply one reviewed change

Choose the intent before requesting approval.

| Task | Rust intent |
| --- | --- |
| Fresh explicit deployment | `Intent::Install { release, layout }` |
| Proxy to Standalone | `Intent::MigrateLayout { layout: RuntimeLayout::Standalone }` |
| Restore the saved Proxy image | `Intent::RollbackLayout` |
| Update without switching | `Intent::Ensure { release }` |
| Restore missing managed files | `Intent::Repair` |
| Remove and restore originals | `Intent::Remove` |

Require `plan.ready()`. Show every binding, ordered step and the two inventories in
`plan.local`. Ask for approval, then call `plan.apply(install)?` once. Backline rechecks
under lock, retires startup before DXGI, replaces D3D12 and checks the resulting files
before committing. Rollback restores D3D12 before DXGI and startup.

A fresh Standalone install has no Proxy history. Migration saves the exact Proxy receipt
through Standalone upgrades. Rollback requires both versions to remain eligible and the
saved hashes to match. Removal needs no catalog. Borrowed files stay in place, and the
original compiler returns if displaced. Detach other bindings before last-user removal.

## Compatibility and recovery

- Original acquisition calls and fresh `Ensure` retain the legacy policy. A format 1 WuWa
  receipt reports Proxy even if the optional startup module or schema was absent. Only
  a complete, verified Proxy installation can migrate.
- Explicit selections use record format 2. Older Backline builds refuse these records.
  Upgrade all writers first. Removal clears the selection and returns the registration
  to format 1. Unknown formats fail closed.
- The [v1 CLI](PROTOCOL.md) advertises `game_local_layouts`. Older Rust consumers with
  exhaustive matches on `Intent` need arms for the new variants.
- A delegated registration remains with its owner. Never manufacture a receipt from files.
  Resolve ownership through the [migration checklist](COMPATIBILITY.md) first.
- Active chains, managed add-ons and foreign proxy occupants block switching. Leave
  ReShade, OptiScaler, their settings and shaders in place. Check launcher-declared tools
  separately. A file scan cannot identify every runner or overlay.
- After an interrupted operation, check `status.recovery_required`, call `install.recover()?`
  while idle and inspect again. Recovery undoes the incomplete transaction. A lost response
  after commit is reconciled with `status.last_revision`, generation and file hashes.
  Stop on conflicting bytes. Never clear the journal or cache by hand.

## Stagehand handoff

Original external trial implementation `1cd93c066f677431ac8d7cab1bda3439fba19c28`.
Use the [catalog handoff](CATALOG.md) for the subsequent acquisition API and revision.

Follow [WuWa ownership](CUSTODY.md#stagehand-handoff) for release, claim, recovery and return.
Keep ordinary preflight and `prepare_current` for direct starts. `prepare_start` accepts
only an `Ensure` approval. A running process cannot identify the active renderer.

Use the launcher-independent Rust API in the [integration example](INTEGRATION.md#review-an-external-trial).
The registered game selects the policy. Stagehand owns the Kuro-specific evidence.
Use a path dependency in a disposable consumer checkout until the local
Backline revision is available upstream. Stagehand `c0acedd35fc5fe39ecea3c3b8e13048baca8eafc` still refuses
implicit graphics. Keep its live hold until the adapter changes and the independent
writer, update, consent and recovery checks in its Kuro pilot are satisfied.

### What the review establishes

[Kuro's launcher notice](https://wutheringwaves.kurogames.com/zh-tw/main/news/detail/1319)
describes conditional defaults and a DX11 choice. We found no supported prelaunch
interface that attests to the next client's active renderer. In the supplied
crash record Unreal reported D3D12 with only `-krqlv=uhd` among the relevant
options. Overtone finding 514 records an explicit DX11 start. Finding 602
records a DX11 client despite a DX12 preference.

`GraphicsSelection::ExplicitDx12` verifies one recognized request in the supplied
options. `ImplicitUnconfirmed` leaves selection to Kuro and the game. **Both need
current-client evidence.** Never infer D3D12 from preferences, installed libraries,
old logs or absent DX11 flags. Reject a known DX11 selection, unknown override
or unresolved tier. The host can review the current tier in the launcher with
the operator and encode that choice for validation. Never infer it from downloaded
bundles. The tokens describe the review and never go to Kuro.

### Changes in Stagehand

1. In `wuwa/handoff.rs`, give `Proxy::stage_for_standalone` the selected binding
   and current graphics and tier options. Replace `Standalone::options` for Kuro
   with `store.target(binding)?.preflight_external(options)?` before acquisition.
   Store the full serializable `ExternalPreflight` in the Standalone proposal.
   Keep both signed variant checks, common hashes, version and exact file maps.
   Preserve Proxy-only serialization. Require fresh trial approval for old
   options-only reviews. Keep started operations readable for recovery.
2. Keep the existing guarded selection, physical ID, writer locks, nonce, custody,
   config, saved baseline and deployment approvals. Bind official launcher identity,
   user, route, tier source, tools and update state in the host review. Changing
   launchers requires fresh consent even if Backline sees identical options. Explain
   the unconfirmed renderer and obtain separate consent. Backline checks the
   binding, library, profile and selected content. It cannot inspect hidden
   options, prove consent or prevent a noncooperating update.
3. Before release and claim reconstruct the package with current options.
   In `Proxy::check` recompute and compare the entire review. Repeat before
   migration and on restart. A mismatch stops new work. Keep recovery independent
   of acquisition. The route fingerprint spans the ownership and layout changes.
   Separate deployment checkpoints bind each generation.
4. Keep `Executor::open_observed`, inventory refresh and the completed native
   checkpoint check in `Executor::begin_standalone_test`. Require taken,
   nonwritable Overtone status, no drift or graphics conflicts, the reviewed
   Standalone version and hashes, idle state and no pending update or recovery.
   In `Standalone::check_start` compare a fresh `preflight_external` with the release
   review. Require a separate route approval if the release ledger has none.
5. Keep `game::plan(..., Operation::RollbackLayout)` and `native::checkpoint`.
   Bind the ready Proxy rollback's **Backline** revision from
   `&undo.deployment.as_ref().ok_or(Error::Stale)?.revision`. Obtain Play
   approval for this route, committed deployment and rollback preview.
   Previewing rollback grants no permission to apply it.
6. Reuse the owner and file checks from `Transfer::prepare_current`. Call
   `binding.prepare_external_trial(release, &approved, rollback_revision)`. Refresh
   inventory, launcher evidence, options and update state immediately before
   `binding.begin_external_trial(&reservation.token, &fresh_options)`. Cancel
   only a known unused reservation on failure before dispatch. Both calls
   revalidate custody, identity, profile, tier and the exact rollback plan
   under lock. This checks current signed eligibility for both layouts,
   cached files, installed inventory and original compiler. A fresh Standalone
   install without a saved Proxy cannot qualify for this trial. For routine
   manual Play on that binding, select the [current binding review](INTEGRATION.md#review-routine-manual-play)
   from the outset. Never switch routes after a refusal.
7. Save the session privately. Start observing, then let the user press Play
   **once** in Kuro. Neither call spawns anything. Never dispatch again or
   start a second client through Prelude.

### Observation and failure

Use Backline’s Prelude re-export at `d9ef14288bafd69f657bef7840d62d3bf32d5d23`.
The session API is unchanged. Poll `binding.observe_with_snapshot(&dispatch.session)` and reuse that
snapshot for status. A running image may be the wrapper. The snapshot's
`activity_for_names(&["Client-Win64-Shipping.exe"])` distinguishes a visible
client name from the wrapper. Names alone cannot identify the correct process
or installation. A distinct client sighting followed by a successful empty scan
clears the hold. A wrapper alone, failed observation or missed start cannot.

For Overtone, correlate the fresh client PID, start time, executable and loaded
module paths with the reviewed build. Require an active D3D12 renderer and
device/queue evidence, a fresh matching Overtone initialization and library
load, then nonzero mod draws and a visible expected mod in a known scene.
Check HDR, faces and gameplay stability separately. A DLL load or a log from
a previous PID cannot establish these outcomes. If access or evidence is
missing, leave the result unverified. Keep instrumentation with Overtone.

On crash, wrong renderer, failed drawing or a lost dispatch answer, stop and
retain evidence. Never retry Play or automatically change files. If a session
is available keep observing. Otherwise inspect the owning hold. Only after the
operator has stopped outstanding launches and confirmed no delayed start can
occur, use [explicit reconciliation](PLACEMENT.md#recover-a-launch). After
confirmed idle recheck ownership, physical identity and bytes, then separately
review rollback. Stop on drift. Removal and saved return remain independent
approvals. Use the existing pending deployment revision for interrupted writes.

### Compatibility and tests

`Requirements::validate`, `Installation::preflight`, `prepare_current`,
`prepare_start`, `begin_dispatch`, activation APIs, observation, recovery and
the v1 CLI retain their contracts. The new route is Rust-only. No receipt or
hold format changed. Direct GameLocal `begin_launch` enforces each supported
game's tokenized requirements on Windows and UMU. An external trial token
cannot authorize a Prelude command, managed activation or generic dispatch.
Never fall back to another reservation type on a trial refusal.

The local launcher-specific prototype at `ce24053` has no aliases in this API.
Its review and dispatch fingerprints are intentionally distinct. Require a new
review before reserving. Cancel a known unused old token or reconcile its hold
if the result is uncertain. Already dispatched sessions remain observable.
Never convert a saved approval or discard a pending operation during upgrade.

[Validation and reproduction](VALIDATION.md#rehearse-manual-kuro-play) cover
the passed signed Windows cycle and cross-platform suites. The consumer fixture
used the lower-level transfer and native operations with simulated inventory.
It did not test a changed Stagehand executor or a live renderer.

Replace `kuro_uhd_needs_explicit_graphics_and_a_current_bundle` with separate
direct rejection and manual trial assertions. Check the implicit verdict with
HD and UHD at 4.0.0, both DX12 spellings, DX11, duplicates, unknowns, invalid
metadata and missing or stale content. Extend `proxy_alone_cannot_start_a_standalone_handoff`,
`pilot`, `cycle` and `failed_external_start` with implicit UHD through the
observed executor. Mutate the route, profile, bundle, launcher update state,
writer evidence and rollback availability across approval and dispatch.
Verify stale approvals, blocked concurrent starts, missed or delayed clients,
lost replies, explicit reconciliation, guarded rollback, removal and return.
