# Placement and recovery

**Status:** partly built, 2026-12-25. Game-local files, receipts, journal and pending starts.

For a runtime in Backline's private store, use [managed external placement](ACTIVATION.md).
It switches the receipt after verifying the complete copy and never runs the game-local file journal.
Both placements use the same release catalog, registration locks and launch holds.

## What changes

| Layout | Location | Activation order |
| --- | --- | --- |
| WuWa | `Client/Binaries/Win64` under the selected root | Compiler, optional schema, D3D12 stub, DXGI runtime and optional startup library. |
| ZZZ | Selected root | Compiler, optional schema and the single D3D12 runtime. Existing DXGI blocks activation. |
| Example | Selected root | One text file containing `demo-1` or `demo-2`. A disposable starter named `Backline-Example.exe` is required. |

The WuWa starter is `Wuthering Waves.exe` and the client is `Client-Win64-Shipping.exe`. ZZZ uses
`ZenlessZoneZero.exe` for both. The compiler is pinned separately. A released startup module is optional
where another tool occupies `version.dll`. No helper, shader converter or software GPU is deployed.
The runtime catalog and contract pins are reviewed source data. The caller cannot supply a list of writes.

| Observation | Outcome |
| --- | --- |
| Matching unowned support file | Borrow. Even if its owner changes it, removal leaves it alone. |
| Matching unowned activation module | Block ordinary ensure. Explicit migration can adopt an exact signed module. A borrowed startup library or runtime can remain active after removal of its dependencies. |
| Absent file | Create or repair from the staged object. |
| Original game compiler | Preview preservation, save verified bytes and restore them on removal. |
| Changed owned file, including a game patch | Stop ordinary repair. Explicit compiler migration can preserve a newly patched original. |
| Obsolete owned slot | Retire unchanged managed content in reverse order. |
| Foreign module, ambiguous case, hard link, symlink or occupied legacy chain | Refuse the unsafe operation. No automatic migration or takeover. |

## Migrating an existing copy

Inspect the idle installation and resolve the exact signed release first. A `migrate` plan can adopt
matching activation modules and preserve a different game compiler. A matching unowned compiler stays
borrowed unless a signed proxy also matches and a legacy copy exists at `overtone-chain/kept/game/dxcompiler.dll`. Review that backup
before consenting. Its digest enters the plan and the bytes are saved independently before adoption.
The old backup is left intact. After a game patch, `replace_restoration_baseline` means removal will
restore the newly observed compiler. Decline the preview if that is unexpected.

For WuWa only, identify a proxy by its original slot, tool and inspected SHA-256. Confirm the tool with
the owner. Marker checks reject obvious mismatches and ambiguous products. They do not authenticate code.
A migration can move a confirmed ReShade proxy to `dxgi.reshade.dll` or `d3d12.reshade.dll`, or move
OptiScaler to a free `winmm.dll`. The plan can also import the same tool already at its loose name or
its `.disabled` counterpart beside an exact signed proxy. Use `set_addon` to toggle a recorded tool.
Removal returns enabled tools to their original names and leaves disabled tools parked. Changed files,
duplicate placements and occupied destinations block the operation. Settings and shader companions
stay where they are. Backline never merges companion folders.

Existing active `overtone-chain` layouts, unapproved loose ReShade files and `d3d11.dll` block activation.
Inactive `off` and `kept` folders remain intact. Remove unsupported chains with their original owner.
To upgrade from an accepted older release, migrate it first and then preview an ordinary update.

## What survives a restart

By default the state root is `%LOCALAPPDATA%/backline` on Windows and `$XDG_STATE_HOME/backline` or
`~/.local/state/backline` on Linux. Keep this directory private, writable and outside game roots, libraries
and prefixes. Choose it once. Each physical binary directory has a registration epoch and a receipt.
An ID from a previous registration cannot apply an approval to a new one.

- `accepted.json` records the accepted signed index digest and sequence.
- `objects/` stores verified bytes by SHA-256, including displaced originals. Do not clear it as a download
  cache. Use `eviction` and `evict` for explicit cleanup. Only verified release objects outside all current
  receipts and originals are eligible. Any pending journal prevents eviction. An export is an independent
  copy. Its owner decides when to remove it. There is no background deletion.
- The installation record contains the last committed ownership map, profile, identities, generation and
  any unfinished journal. A nonblocking shared registry lock protects per-destination, game and prefix
  locks. Registration, imports, runtime profile changes and eviction take exclusive registry access.
  Contention returns `busy`. The lock is never held while waiting for the UI, network or launcher.
- A per-game start record conservatively holds other installations with matching executable names.

## Recover a deployment

Backline verifies the reviewed revision again under lock. It saves the required originals and records each
attempted step before publishing changes. Replacements use temporary files in the destination directory.
The new receipt and removal of the journal are committed by replacing one state file. After a normal error
Backline attempts to undo only the started prefix, in reverse order.

1. Close the game and stop any pending launcher. Check `status` for `recovery_required`.
2. Run `recover` with the same registration. Recovery checks the physical destination and recorded bytes.
   Removal and recovery work even if the library, user profile or client has gone away.
3. If an occupant differs from both expected states, stop and preserve the current files and state directory.
   Obtain assistance before moving anything. Never erase the journal or reinstall to hide a conflict.
4. Inspect the result. Repeating successful recovery is safe. Request fresh approval for future changes.

If `missing_original` appears during preview, the saved original needs to be restored from a trusted backup.
There may be no transaction in progress. Keep the receipt and current placement until the original is available.

Restoration covers file content. Original filesystem timestamps, ACLs and alternate streams are outside its scope. Multiple
file replacements are observable independently. Linux flushes the containing directory after publication.
Process interruption and power loss have different failure modes. Sudden power-loss durability on a given
filesystem has not been qualified.

## Recover a launch

A prepared token can be cancelled before dispatch. Prelude interprets the live evidence. Backline persists
the client observation for one specific dispatch, checks its identity and clears the hold on confirmed idle.
An older hold with only a `seen` flag keeps its original meaning and revision.

- A bound Prelude session can prove a direct Windows client exited between polls. The session ID, game,
  installation and prefix must match. A failed scan or a visible matching process still prevents release.
- An external dispatch, or a restored session ID after loss of the handle, requires a distinct client
  sighting followed by a successful empty scan. A wrapper alone cannot prove that the client ran.
- After a restart, use the saved dispatch ID with `observe`. Persisted sightings count. A missing handle
  cannot be recreated from a PID, and external dispatch IDs cannot confer local handle authority.

If the owner crashes, loses its response or misses a short-lived client, first stop or cancel all outstanding
launch requests, including unused bound requests. If you cannot establish that they are gone, leave the hold in place. Only after explicit
operator confirmation, read `hold_revision` from `status` on the owning registration and send
`reconcile_cancelled` with that revision and `owner_stopped` set to true. A fresh idle observation is still
required. Another handoff changes the revision. No timeout clears a hold.
