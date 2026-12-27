# WuWa game-local layouts

WuWa defaults to Proxy. Standalone requires an explicit choice and still needs gameplay
qualification. Both use `Game::Wuwa`, `Placement::GameLocal` and `Client/Binaries/Win64`.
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

Follow [WuWa ownership](CUSTODY.md#stagehand-handoff) for release, claim, recovery and return.
For a manual Windows trial use the [Kuro review](INTEGRATION.md#review-a-manual-kuro-trial).
Keep ordinary preflight and `prepare_current` for direct starts. `prepare_start` accepts
only an `Ensure` approval. A running process cannot identify the active renderer.
