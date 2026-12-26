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
| Matching activation module without a receipt | Requires explicit migration so removal can retire it with its dependencies. |
| Original game compiler | Shows the planned backup, saves a verified copy and restores it on removal. |
| Changed managed file | Stops repair. A patched compiler requires review before migration. |
| Obsolete managed file | Removes it in reverse installation order if unchanged. |
| Foreign module, ambiguous case, hard link, symlink or active legacy chain | Blocks the change. |

## Migrate an existing copy

Inspect the idle installation and resolve the exact signed release. Review `migrate` before
upgrading. It can adopt matching activation modules and preserve a different game compiler.

**Compiler backups.** A matching compiler normally stays borrowed. If a signed proxy also
matches, check `overtone-chain/kept/game/dxcompiler.dll`. Backline includes its digest in the
plan and saves a separate copy before adoption. The old backup stays in place.
After a patch, `replace_restoration_baseline` means removal will restore the newly observed
compiler. Decline if you expected a different original.

**WuWa add-ons.** Confirm the tool with the owner. Supply its original proxy slot, tool name
and inspected SHA-256. Marker checks can reject mismatches but cannot authenticate code.

| Tool | Supported destination |
| --- | --- |
| ReShade | `dxgi.reshade.dll` or `d3d12.reshade.dll` |
| OptiScaler | An unused `winmm.dll` |

Migration also recognizes these files at their destination or with a `.disabled` suffix beside
an exact signed proxy. `set_addon` toggles a recorded tool. Removal restores enabled tools to
their original names and leaves disabled tools parked. Settings and shaders stay in place.

Changed files, duplicate copies, occupied destinations, unapproved ReShade proxies,
`d3d11.dll` and active `overtone-chain` layouts block migration. Inactive `off` and `kept`
folders stay intact. Use the original installer to remove unsupported chains.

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

Re-registering a directory after detaching it invalidates old approvals. Backline locks the
registry, destination, game and prefix as needed. Competing operations return `busy`.
Never wait for UI input or downloads while holding a lock.

## Recover a deployment

Backline saves originals and journals each attempted change. A successful commit replaces
the receipt and clears the journal together. On error, Backline tries to undo attempted steps
in reverse order.

1. Close the game and stop pending launches. Check `status.recovery_required`.
2. If set, call `recover` with the same registration. Backline checks the physical destination
   and recorded bytes. Recovery and removal can work without the mod library, profile or client.
3. If a file matches neither expected state, stop. Preserve the files and state directory.
   Never delete the journal or reinstall over a conflict.
4. Inspect the result. Repeating successful recovery is safe. Request fresh approval for changes.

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
Call `reconcile_cancelled` with that revision and `owner_stopped: true`. Backline requires a fresh
idle scan and refuses a stale revision.
