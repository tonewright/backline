# Placement and recovery

A **receipt** records which files Backline installed, which files it borrowed
and which originals it must restore. A **journal** records work in progress
so Backline can undo an interrupted write. Keep both in the shared user store.

This guide covers [Standalone](ONE-WAY-IN.md) beside the game. A runtime
outside the game uses [external activation](ACTIVATION.md). Both placements
use the same [launch recovery](#recover-a-launch).

## What changes

| Game | Destination | Installation order |
| --- | --- | --- |
| WuWa | `Client/Binaries/Win64` under the selected root | Compiler, required schema, D3D12 runtime |
| ZZZ | Game root | Compiler, optional schema, D3D12 runtime. Existing DXGI blocks activation. |
| Example | Game root | `backline-example.txt` containing `demo-1` or `demo-2` |

WuWa starts `Wuthering Waves.exe` and runs `Client-Win64-Shipping.exe`. ZZZ uses
`ZenlessZoneZero.exe` for both. The example requires `Backline-Example.exe`.

Both games use the pinned `dxcompiler.dll` and install the runtime last as
`d3d12.dll`. The schema is `overtone.settings.json`. On WuWa another tool's
`dxgi.dll` stays and loads beside the runtime. ZZZ's client ends itself with
one there, so it blocks activation but can remain when removing the runtime.

| What Backline finds | What it does |
| --- | --- |
| Missing required file with no borrowing record | Creates or repairs it from staged bytes. |
| Matching support file owned by someone else | Borrows it and leaves it alone on removal, even if changed. |
| Missing borrowed dependency required by the release | Blocks repair and updates. Removal leaves the path absent. |
| Matching activation module without a receipt | Blocks installation. Leave the file untouched. |
| Original game compiler | Shows the planned backup, saves a verified copy and restores it on removal. |
| Changed managed file | Stops repair. Preserve both the changed file and the saved original. |
| Obsolete managed file | Removes it in reverse installation order if unchanged. |
| Another tool in the runtime's place, a `d3d11.dll` or an unsafe destination | Refuses the affected operation. Resolve conflicts separately. |
| A tool the runtime chains to, or on WuWa a `dxgi.dll` | Leaves it alone, on removal too. |

## Follow a folder

A registration belongs to a physical folder, so it survives a rename.

| Call | Use it when |
| --- | --- |
| `store.bound(&target)?` | You need the binding ID of a folder, whatever its last change left. Reads only. |
| `store.rebind(&target)?` | The folder was renamed, or its library or prefix moved. A pending change stays recoverable. |
| `store.forget_gone(&id)?` | The folder was deleted, or another one stands in its place. Answers `false` while it stands or its disk is away. |
| `store.clear_abandoned()?` | A host starts alone and knows no launch of its own is outstanding. Holds of running games stay. |

## Recover a registration

Use this sequence for a new binding when the host must survive a lost reply.
Keep the shared host reference lock and verify provider evidence throughout.
Drop Backline discovery and read guards before reserving or committing.

1. Review `store.review_registration(&target)?` and obtain approval.
2. Call `store.reserve_registration(&target, &review.revision)?`. Save the
   returned ID, exact target, directory identity, revision and host evidence
   in a private durable checkpoint **before** committing.
3. Recheck host evidence. Call `store.register_reserved(target, &revision, &id)?`
   once. Only that ID can be created by this request.
4. After a lost reply use `store.target(&id)?` and `read_guard()?.registration()?`.
   Check the entire target, directory identity, view, binding set and expected
   empty status under the guard. Recheck idle and host evidence before accepting.
   A matching path or a different registration at that path proves nothing.

A reservation grants no ownership or exclusion. Reserving again supersedes
the pending ID. `store.cancel_registration(&id, &revision)?` invalidates an
unused reservation. Creation consumes the ID before publishing the receipt.
A crash in between can leave a vacant target with a stale approval. Stop on
uncertain state. Confirm vacancy and identity under `lookup_guarded` before
a fresh review. Never retry by adopting a discovered binding.

`register` and `register_reviewed` still work independently. New registrations
invalidate earlier vacancy approvals even after detachment. Use updated writers
throughout the shared store. Older binaries do not honor reservation state.

## What survives a restart

Keep state private, writable and outside every game, library and prefix. All cooperating
applications must use the same directory.

- Windows defaults to `%LOCALAPPDATA%/backline`.
- Linux uses `$XDG_STATE_HOME/backline` or `~/.local/state/backline`.

| Record | Purpose |
| --- | --- |
| `accepted.json` | Sequence, digest and detached signature of the last accepted index. Its bytes live in `objects/`. |
| Registration reservation | One pending ID commitment and the vacancy generation retained after detachment |
| `objects/` | Verified runtime files and original game files, keyed by SHA-256 |
| Installation record | Profile, directory identities, generation, ownership receipt and unfinished journal |
| Per-game start record | Blocks competing operations while a launch is pending or active |

**Never clear `objects/` manually.** Preview with `source.eviction`, then call `source.evict`. Backups and files
still in use stay protected. A pending journal blocks eviction. The caller removes
its own exports. Use [collection](ACTIVATION.md#switch-versions-or-remove-files) for managed runtimes.

Re-registering after detaching invalidates old approvals. Registration takes the
registry lock exclusively. Other operations take the registry lock, then
the destination, game image and applicable prefix locks. Competing operations return `busy`.
Never wait for UI input or downloads while holding a lock.

## Identify pending work

Call `Installation::pending_deployment()`. A pending transaction reports the original
binding ID in `target`, the physical `directory_identity` and the approved Backline plan
`revision`. For game-local changes `origins` also records `before` and `after`
from the reviewed preview. Either side can be `None` for a vacant selection.
An absent pair means origin evidence was unavailable on that journal.
Compare all recorded fields with the saved approval and use
`recover_revision(&revision)` on that binding. It checks again under the write lock.
A different or completed transaction returns `stale_plan`. Reconcile before retrying.

If there is no journal, compare the committed generation, `last_revision`, origin,
layout and inspected inventory. Some older journals lack a target or revision. Preserve them for
separate review using the existing `recover()` path. Never infer consent from a missing
field. Upgrade all participating callers together. Older readers may refuse the new receipt fields.

## Review a replaced directory

1. Reopen the old ID and call `Installation::retirement()`. Show both identities,
   bindings, originals, borrowed files, activity and recovery.
   A missing path, inaccessible entry or unavailable volume is insufficient evidence.
2. Only a different directory on the same volume can qualify. Require `ready`, review the
   affected bindings and pass the approved revision to `retire`. Pending work, uncertain
   activity or damaged backups block retirement.
3. Quarantine preserves the old key, receipt and cache references. It changes no game
   files. Other paths to the old identity remain blocked. After a lost reply check
   `retired_revision` or repeat the same approval.
4. For the new directory call `Deployment::review_registration(&target)`. Show its
   identity and `prior_bindings`. Obtain separate approval for
   `register_reviewed(target, &revision)`. Deployment still needs its own plan.
5. If the original returns at its registered path, review retirement again.
   `can_reactivate` permits a separate `reactivate(&revision)` after revalidation.
   Inspect the original files before deploying or starting.

This recovery path covers game-local WuWa and ZZZ.

## Recover a deployment

Backline saves originals and journals each attempted change. A successful commit replaces
the receipt and clears the journal together. On error, Backline tries to undo attempted steps
in reverse order.

Backline checks the entire journal's token, progress, destinations and digest
syntax before changing the first destination. It still checks actual file
contents at each step. Only runtime destinations can appear in the journal. For
example, Backline checks DXGI on ZZZ but cannot claim or restore it.
If a receipt claims an unsupported destination or a journal fails structural
validation, keep the state and originals intact for review. A `record_invalid`
error grants no permission to clear pending work.

1. Close the game and stop pending launches. Check `status.recovery_required`.
2. Compare [pending approval](#identify-pending-work) with your checkpoint.
   Use `recover_revision` for a match. For older journals, review `recover` separately.
   Recovery and removal can work without the mod library, profile or client.
3. If a file matches neither expected state, stop. Preserve the files and state directory.
   Never delete the journal or reinstall over a conflict.
4. Inspect the result. A completed undo clears the pending revision. Review the next change.

`missing_original` means the backup is missing or damaged. Keep the receipt and installation
intact until you recover the original from a trusted source.

Restoration covers contents only. Timestamps, ACLs and alternate streams can differ.
Other programs can see individual file replacements. Linux flushes the containing directory.
Sudden power loss remains untested.

## Recover a launch

A **hold** blocks competing starts and changes. Cancel an unused token with `cancel`.
Once dispatch is authorized, a timeout or wrapper exit cannot clear the hold.

- With a matching Prelude session, a direct Windows client handle can prove exit between polls.
  A failed scan or visible match still prevents release.
- After a restart or external launch, pass the saved session ID to `observe`. Backline needs a
  distinct client sighting followed by a successful empty scan. Saved sightings count.
  A process ID cannot restore the original handle.

If the owner crashed, lost the reply or missed a short-lived client, **stop all outstanding
launch requests first**, including unused bound requests. If you cannot confirm that, leave
the hold in place.

After explicit operator confirmation, read `hold_revision` from `status` on the owning registration.
Call `install.reconcile_cancelled(&hold_revision)`. Backline requires a fresh idle scan and refuses a stale revision.
