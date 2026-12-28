# Standalone deployment

Standalone installs Overtone beside the game executable. Both Wuthering
Waves (WuWa) and Zenless Zone Zero (ZZZ) use this layout. Choose
`Placement::GameLocal` when registering the installation.

| Import | Destination | Required by |
| --- | --- | --- |
| `dxcompiler.dll` | `dxcompiler.dll` | Both games, using Backline's pinned digest |
| `overtone.settings.json` | `overtone.settings.json` | WuWa and all development builds. Signed ZZZ releases install it when present. |
| `overtone-d3d12-runtime.dll` | `d3d12.dll` | Both games |

Backline ignores the separate D3D12 stub and installs no DXGI or startup
module. See [placement](PLACEMENT.md#what-changes) for directories and
the treatment of existing files.

## Acquire and preview

This example assumes a clean registration and a trusted import directory
containing `index.toml`, `index.toml.sig` and the required files above.
Pass the registered game. When coordinating two catalog stores, use
[bound acquisition](INTEGRATION.md#bind-acquisition-to-a-reviewed-catalog).

```rust
use std::path::Path;
use backline_deploy::{Deployment, DeploymentReview, Game, Installation, Intent, Result};

fn preview(store: &Deployment, game: Game, install: &Installation,
           version: &str, import: &Path) -> Result<DeploymentReview> {
    let source = store.source(game);
    source.resolve(version, import)?;
    source.stage(version, import)?;
    install.review(Intent::Install { release: version.to_owned() })
}
```

## Apply one reviewed change

1. Reopen the binding in `Deployment::open_user()`. Verify the directory,
   installed files, affected profiles and product references. Check for
   pending work and active launches.
2. Use `Install` for a fresh signed release or `Ensure` to install or update a
   signed release. Follow the [native host guide](HOST-BUILDS.md#review-and-checkpoint-a-switch)
   to switch to or from a development build. Use `Repair` to restore missing
   owned files and `Remove` for the last binding.
   Review the plan and both [inventories](INTEGRATION.md#review-changes).
   A matching DLL alone never establishes ownership.
3. Drop read guards. Explain borrowed files and original compiler restoration
   before asking for approval. Stop if the plan is blocked. A failed repair
   cannot authorize a fresh installation.
4. Save the binding ID, physical directory identity and approved revision.
   Apply once. Check [pending work](PLACEMENT.md#identify-pending-work) after
   a lost reply. Verify the committed generation, receipt and final bytes.
   Stop on drift. Removal leaves missing borrowed files absent.

## Unsupported state

Older WuWa game-local receipts without an explicit layout meant Proxy.
Backline refuses those records, explicit Proxy, saved layout rollback,
delegation, transferred receipts, relocated tools and transfer-bound
journals. An unsupported record yields `record_invalid`. Preserve the store,
originals and installation. Never edit out a field, erase a journal, clear
the cache or create a second store to bypass refusal.

An existing plain Standalone installation retains its receipt and originals.
An older ZZZ receipt without a layout still denotes Standalone. No action
transfers deployment authority. Backline cannot detect a pending operation
recorded solely in a retired application's private store. The host must stop
on known unresolved work and must never invoke that writer as a fallback.

## Manual Play

For a current Windows WuWa installation, follow the [manual Play sequence](INTEGRATION.md#review-routine-manual-play).
If the launcher leaves the renderer implicit, show that uncertainty when
requesting consent. Save the binding and session before inviting the player
to press Play.

### Observation and failure

Poll `install.observe_with_snapshot(&dispatch.session)` and reuse the snapshot
for status. A running image may be the wrapper. A distinct client sighting
followed by a successful empty scan clears the hold. A wrapper alone,
failed observation or missed start cannot. Process names alone cannot prove
which installation started.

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
occur, use [explicit reconciliation](PLACEMENT.md#recover-a-launch).
After confirmed idle recheck the physical identity, approved binding and
files. Stop on drift. Removal requires independent approval.
