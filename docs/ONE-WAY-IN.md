# WuWa game-local layouts

WuWa defaults to Proxy. Standalone requires an explicit choice and still needs gameplay
qualification. Both use `Game::Wuwa`, `Placement::GameLocal` and `Client/Binaries/Win64`.
The starter, client, graphics flags, texture tier and prefix stay the same.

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

The integration baseline is Stagehand `7496752b1768f681b5028b3f0d738f0b23183acc`.
Its delegated pilot uses Backline `5b8a93d727bba6c8a706cc4ea0f8c238a91d6183`.
Use Backline `1a88cee3876ec0d41e91e0ffe5b3530df016f6c7` or a descendant for native
layouts. Test with a local path dependency until the revision is available upstream.
Prelude stays at `40008b6cf6c9e574d4b08a05b7db732ca1b9638c` via Backline.

1. Keep Kuro discovery and the physical lookup guard. Reopen the chosen binding.
   Compare `read_guard()?.registration()?` with the reviewed WuWa root, directory
   identity, prefix, guest paths and library. Keep the pilot’s single-binding rule.
   Drop guards before acquiring artifacts or writing.
2. Check `status` for pending recovery and `external_owner`. For a delegated fixture,
   the current owner must restore its baseline and stop writing before a separately
   approved `Reclaim`. For a fresh fixture, register directly and use `Install`.
   A live transfer from Overtone still needs an agreed handback and exclusion of
   every other writer. Do not copy its receipt or assume its files are Backline’s.
3. For Backline-owned targets, replace the delegated `wuwa::Transaction` path with
   the preview above. Check the version and binding list again in the returned plan.
   Stagehand owns review and consent. Backline owns the catalog checks, inventory,
   writes, backups, journal and recovery. Never dispatch both owners.
4. Save the approved revision and expected image before applying. Reconcile
   `status.last_revision`, generation, layout and `inspect()` against that image.
   On drift or uncertain activity, stop and refresh the review.
5. Exercise the cycle on disposable roots first. The inert signer is private to
   Backline unit tests. A separate consumer needs an eligible signed package for a
   successful deployment. Keep the delegated fixture as separate coverage.
6. For a launcher-owned start, keep the WuWa preflight and use `prepare_current`
   after deployment. `prepare_start` accepts only an `Ensure` approval. An independent
   Kuro start uses existing process observation. Seeing the client cannot prove which
   runtime loaded. The user’s manual Kuro check still needs to confirm initialization,
   rendering, HDR and gameplay before any default change.
