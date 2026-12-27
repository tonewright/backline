# Placement and recovery

Game-local placement and recovery have been tested on disposable installations.

This guide covers files beside the game. For a runtime outside the game, see
[external activation](ACTIVATION.md). Both use the same [launch recovery](#recover-a-launch).

## What changes

| Game | Destination | Installation order |
| --- | --- | --- |
| WuWa default | `Client/Binaries/Win64` under the selected root | Compiler, optional schema, D3D12 stub, DXGI runtime, optional startup library |
| ZZZ | Game root | Compiler, optional schema, D3D12 runtime. Existing DXGI blocks activation. |
| Example | Game root | `backline-example.txt` containing `demo-1` or `demo-2` |

WuWa starts `Wuthering Waves.exe` and runs `Client-Win64-Shipping.exe`. ZZZ uses
`ZenlessZoneZero.exe` for both. The example requires `Backline-Example.exe`.

The default WuWa policy can skip startup when another tool occupies `version.dll`.
[Explicit WuWa layouts](ONE-WAY-IN.md) require a complete image and reject foreign proxies.
All policies use the same pinned compiler.

| What Backline finds | What it does |
| --- | --- |
| Missing file | Creates or repairs it from staged bytes. |
| Matching support file owned by someone else | Borrows it and leaves it alone on removal, even if changed. |
| Missing borrowed dependency required by the release | Blocks repair and updates. Removal leaves the path absent. |
| Matching activation module without a receipt | Requires explicit migration so removal can retire it with its dependencies. |
| Original game compiler | Shows the planned backup, saves a verified copy and restores it on removal. |
| Changed managed file | Stops repair. A patched compiler requires review before migration. |
| Obsolete managed file | Removes it in reverse installation order if unchanged. |
| Foreign module, ambiguous case, hard link, symlink or active legacy chain | Blocks the change. |

## Migrate an existing copy

**WuWa requires a [reviewed release](CUSTODY.md).** Adopt only the complete signed Proxy
with an empty add-on list. For a different build, have Overtone restore the game first.
A fresh, clean installation needs no transfer.

Inspect the idle installation and resolve the exact signed release. Review `migrate` before
upgrading. It can adopt matching activation modules and preserve a different game compiler.

**Compiler backups.** A matching compiler normally stays borrowed. If a signed proxy also
matches, check `overtone-chain/kept/game/dxcompiler.dll`. Backline includes its digest in the
plan and saves a separate copy before adoption. The old backup stays in place.
After a patch, `replace_restoration_baseline` means removal will restore the newly observed
compiler. Decline if you expected a different original.

**Previously recorded WuWa add-ons.** Existing receipts can track these destinations.

| Tool | Supported destination |
| --- | --- |
| ReShade | `dxgi.reshade.dll` or `d3d12.reshade.dll` |
| OptiScaler | An unused `winmm.dll` |

Use `set_addon` to toggle a recorded tool. Removal restores enabled tools to their original
names and leaves disabled tools parked. Settings and shaders stay in place. Resolve foreign
proxies and active chains with the original installer before a handoff.

## What survives a restart

Keep state private, writable and outside every game, library and prefix. All cooperating
applications must use the same directory.

- Windows defaults to `%LOCALAPPDATA%/backline`.
- Linux uses `$XDG_STATE_HOME/backline` or `~/.local/state/backline`.

| Record | Purpose |
| --- | --- |
| `accepted.json` | Last accepted signed index digest and sequence |
| `objects/` | Verified release files and original game files, keyed by SHA-256 |
| Installation record | Profile, directory identities, generation, ownership receipt and unfinished journal |
| Per-game start record | Blocks competing operations while a launch is pending or active |

**Never clear `objects/` manually.** Preview with `eviction`, then call `evict`. Backups and files
still in use stay protected. A pending journal blocks eviction. The caller removes
its own exports. Use [collection](ACTIVATION.md#switch-versions-or-remove-files) for managed runtimes.

Re-registering after detaching invalidates old approvals. See the [WuWa lock order](CUSTODY.md)
and replacement review. Competing operations return `busy`.
Never wait for UI input or downloads while holding a lock.

## Recover a deployment

Backline saves originals and journals each attempted change. A successful commit replaces
the receipt and clears the journal together. On error, Backline tries to undo attempted steps
in reverse order.

Backline checks the entire journal's token, progress, destinations and digest
syntax before changing the first destination. It still checks actual file
contents at each step. A game can inspect more names than it can own. For
example, ZZZ inspects DXGI for conflicts and cannot claim or restore it.
If a receipt claims an unsupported destination or a journal fails structural
validation, keep the state and originals intact for review. A `record_invalid`
error grants no permission to clear pending work.

1. Close the game and stop pending launches. Check `status.recovery_required`.
2. Compare [pending approval](CUSTODY.md#recover-an-interrupted-claim) with your checkpoint.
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
In Rust call `install.reconcile_cancelled(&hold_revision)`. The CLI also requires
`owner_stopped: true`. Backline requires a fresh idle scan and refuses a stale revision.
