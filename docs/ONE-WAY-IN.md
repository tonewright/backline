# Standalone deployment

Backline places one signed D3D12 runtime for WuWa and ZZZ. The host chooses
the product and confirms user intent. Only Backline writes deployment files.
A signed catalog can list additional assets. Backline selects
`overtone-d3d12-runtime.dll` as `d3d12.dll`, the pinned compiler and the
settings schema. WuWa requires the schema. ZZZ permits it to be absent.
No DXGI or startup module is installed. See [placement](PLACEMENT.md).

## Acquire and preview

Explicit and default acquisition use the same release. The following example
assumes a trusted local import containing all artifacts. For two catalog stores
use [bound acquisition](INTEGRATION.md#bind-acquisition-to-a-reviewed-catalog).

```rust
use std::path::Path;
use backline_deploy::{Deployment, Game, Installation, Intent, Plan, Result, RuntimeLayout};

fn preview(store: &Deployment, game: Game, install: &Installation,
           version: &str, import: &Path) -> Result<Plan> {
    let layout = RuntimeLayout::Standalone;
    let source = store.source(game, Some(layout))?;
    source.resolve(version, import)?;
    source.stage(version, import)?;
    install.plan(Intent::Install { release: version.to_owned(), layout })
}
```

## Apply one reviewed change

1. Reopen the approved binding in `Deployment::open_user()`. Verify directory,
   installed files, affected profiles and product references. Check for pending
   work and active launches. Drop read guards before mutation.
2. Use `Install` for a fresh local selection, `Ensure` to install or update,
   `Repair` to restore missing owned files and `Remove` for the last binding.
   Review the entire ready plan and both [inventories](PROTOCOL.md#review-changes).
   Never use a matching DLL as permission to claim an installation.
3. Save the binding ID, physical identity and approved revision before applying
   once. After a lost reply check [pending work](PLACEMENT.md#identify-pending-work).
   Verify the committed generation, receipt and final bytes. Stop on any drift.
   A repair refusal cannot authorize a fresh install.
4. Inform the user of borrowed files, original compiler restoration and any
   blockers. Removal must leave borrowed files alone even when already missing.
   A changed owned file or a damaged backup needs separate resolution.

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

Use [current Play](INTEGRATION.md#review-routine-manual-play) only after
a successful binding review. Keep implicit graphics unconfirmed. Validate
fresh options under the reservation and authorize exactly one dispatch.
Retain the binding and session privately before inviting manual Play.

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
occur, use [explicit reconciliation](PLACEMENT.md#recover-a-launch).
After confirmed idle recheck the physical identity, approved binding and
files. Stop on drift. Removal requires independent approval.
