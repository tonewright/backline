# External activation v1

**Status:** partly built, 2026-12-25. Placement, validation and the launcher contract work on Windows and Linux. Each runtime and runner combination needs live qualification.

Use `managed_external` when Backline should own a runtime outside the game and your launcher can activate
that layout. The [Python example](../examples/managed.py) runs the whole exchange with an inert text
runtime. It needs no Rust bindings, network access or game. The [request reference](PROTOCOL.md) lists
the wire fields. The Rust API uses the same operations.

| Who owns the runtime files? | Where are they? | What the launcher does |
| --- | --- | --- |
| Backline | Game directory | Select `game_local`. Use `prepare_current` or `prepare_start`, then `begin_dispatch`. |
| Backline | Private, immutable runtime directory | Select `managed_external`. Implement the contract below and use `prepare_activation`, then `begin_activation`. |
| Another provider | Provider chooses | Review delegation of a clean game-local registration. Use `export` for a verified copy and own its full lifecycle. |

The default remains `game_local`. Changing placement requires removing the old selection and detaching its
bindings first. There is no automatic fallback. `prefix_only` remains unavailable.

## Before installing

1. Require `managed_external` in `capabilities.placements` and `1` in `capabilities.activation`.
   Check independently that your adapter supports this game, runtime release, architecture and runner.
   If it cannot activate the supplied directory, stop. The CLI has no loader.
2. Gather the actual, tokenized game arguments and all enabled graphics tools. Include participants that
   write game configuration. Call `conflicts` before downloading. Present the returned owners and resource
   or required APIs. Let the player resolve the conflict, then recompute the profile.
3. Register a `selection` with `placement: "managed_external"`. On Linux, supply an existing Proton
   prefix and guest user. Its drive mappings must expose the game, library and Backline state. Test
   access inside the runner's sandbox separately. A drive mapping on the host cannot establish that.
4. Use [the normal signed release flow](INTEGRATION.md) for resolution, staging and any approved
   roaming profile edits. Call `preflight` with the effective arguments. Review and apply an `ensure`
   plan for the exact release. A separate install step makes it possible to install without launching.

For example, the following request diagnoses a tool requiring a different renderer, two competing
DXGI owners and two writers of the same settings file.

```json
{
  "v": 1,
  "id": "review",
  "request": {
    "op": "conflicts",
    "game": "wuwa",
    "profile": {
      "arguments": ["-dx12", "-krqlv=hd"],
      "tools": [
        {"id":"overlay", "api":"d3d11", "claims":["dxgi","user_engine_ini"]},
        {"id":"upscaler", "claims":["dxgi","user_engine_ini"]}
      ]
    }
  }
}
```

`conflicts` is a pure check of declarations. `preflight` validates arguments, texture tier and settings.
Tool IDs are unique, case-sensitive ASCII identifiers. `runtime` is reserved. `api` may be omitted.
An empty `tools` list asserts the launcher knows of no active tools. `graphics_api` reports two owners
and the corresponding requirements. `exclusive` names all claimants. The external route for both
supported games requires D3D12 and reserves a clean proxy path. A reservation of a name expresses
a compatibility policy, even for slots absent from the release. `user_engine_ini` is an exclusive
writer claim between tools. Backline refuses game-local console edits in this placement.

Backline also checks the game directory for DXGI, D3D11, D3D12, version, winmm, dbghelp, winhttp and
wininet DLL names, loose ReShade proxies and active legacy chains. Matching names block selection
and launch even with no declared tools. A name can belong to a legitimate game file. Show the
`graphics_occupant` step and leave it alone. Do not automatically rename, remove or adopt it.
This check cannot discover every tool inside a launcher or runner.

## One Play action

1. Call `prepare_activation` with the target, exact selected release and current profile. Expect a private
   single-use `token`, a receipt `report` and the following `activation` fields.
2. Check the contract against your adapter and prepare one launch request. Call `cancel` on an unused
   token if the user backs out or the adapter rejects the layout. Never modify a shared runtime.
3. Immediately before starting, submit `begin_activation` with the target, token and the same effective
   profile. Backline rechecks the directory, signed release, settings, drive mapping, game and tool
   constraints. Changing an argument, a tool or their order invalidates the approval. Only a fresh
   `dispatch_once: true` permits one start. Persist the session privately before invoking the runner.
4. Call `observe` with the session until idle. Follow [handoff recovery](PLACEMENT.md) on failure,
   lost reply or restart. A timeout, wrapper exit or empty first snapshot cannot justify a second start.

| Activation field | Meaning |
| --- | --- |
| `v`, `placement`, `target`, `game` | Require version 1, `managed_external` and the selected registration and game. |
| `client` | Runtime-visible client executable for this binding. |
| `directory`, `guest_directory` | Absolute host path and corresponding Windows-visible path. Use the appropriate side of the mapping. |
| `manifest`, `manifest_sha256` | Absolute host path of `manifest.json` and lowercase SHA-256 of its exact bytes. |
| `release` | Same object as the manifest. Includes index sequence, version and verified artifact records. Use `destination` inside the bundle. `name` identifies an import. |
| `requirements` | Accepted graphics flags, incompatible flags and texture tier options. Preserve the effective profile. |

Paths are valid only within the handoff. Treat the response as private data. Backline stores a fingerprint
of the profile with the reservation and does not persist the argument vector. The launcher owns the
actual command and must honor its declarations. A successful dispatch proves neither a loaded module
nor a particular game configuration.

Rust callers can use `begin_activation_launch(token, &profile, launch)` with a compatible Prelude adapter,
then `start` and `observe_session`. Use `begin_activation` and `observe` if another launcher owns
dispatch. Both use the same persistent hold and Prelude observer.

## Switching, recovery and cleanup

- `ensure` selects a verified version and enables it. To roll back, ensure a previous version still
  accepted by the signed catalog. Reuse an intact copy when available. `repair` preserves the enabled
  state and publishes a new copy for damaged bytes. A disabled selection still pins its files.
- All bindings for one installation share the selection. Show the affected IDs before approval.
  `disable` suspends activation. Detach extra bindings before `remove`, which drops the last selection.
  Both remain possible after uninstalling the game. Neither edits game files.
- Backline records the expected inventory before copying. Each file is verified and flushed before
  publication. Atomic replacement of the installation receipt switches the selection. On interruption,
  inspect `status.last_revision` and the generation. The old selection remains authoritative until the
  receipt changes. An interrupted or superseded directory can be collected separately.
- Call `collection` for the game, review `removable` and `preserved`, then submit `collect` with the
  returned revision. Collection checks every installation and refuses active or unresolved sessions.
  It only removes verified unreferenced files and recorded temporary copies. Modified or unexpected
  files are preserved. Unsafe links or invalid records can stop the operation. Refresh the preview
  after interruption. Staged-object eviction and caller-owned exports have separate lifetimes.
