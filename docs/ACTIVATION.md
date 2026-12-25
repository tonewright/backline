# External activation v1

**Status:** partly built, 2026-12-25. The launcher contract is tested. Live games still need verification with each runner.

Choose `managed_external` if your launcher can load Overtone from a directory outside the game.
Backline owns the runtime files. **Your launcher loads the runtime and starts the game.**
The CLI has no loader.

The [Python example](../examples/managed.py) uses a text file as its runtime.
See the [request schema](request.schema.json) for accepted fields.

## Before installing

1. Call `capabilities`. Require `managed_external` in `placements` and `1` in `activation`.
   Check that your adapter supports the game, release, architecture and runner.
2. Check [graphics conflicts](#check-graphics-conflicts) before downloading.
3. [Register](INTEGRATION.md#register-an-installation) with `"placement": "managed_external"`.
   On Proton, the prefix must map the game, library and Backline state. Also check that the
   runner can see those paths inside its sandbox.
4. [Configure the profile](INTEGRATION.md#configure-the-profile), stage the selected release and
   call `preflight` with the effective game arguments. Review and apply an `ensure` plan.

Changing placement requires removing the old selection and detaching its registrations.
Backline never switches automatically.

## Check graphics conflicts

Send the actual game arguments and all enabled tools, including configuration writers.
This WuWa example reports a D3D11 requirement, competing DXGI proxies and two writers of
`UserEngine.ini`.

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

Tool IDs are unique and case-sensitive. `runtime` is reserved. Omit `api` for a tool that accepts
either renderer. Use `"tools": []` only when no tools are active.

| Result | Meaning |
| --- | --- |
| `graphics_api` | Two owners require different renderers. Both games require D3D12 for Overtone. |
| `exclusive` | Several owners claim one resource. The runtime reserves proxy names even if the release omits that DLL. |
| `graphics_occupant` in a deployment plan | Backline found an existing proxy or active chain in the game directory. Leave the file in place and show the conflict. |

`conflicts` checks declarations only. Resolve conflicts with the player and submit the revised profile.
`preflight` checks settings, arguments and texture tiers.

Backline also checks for `dxgi`, `d3d11`, `d3d12`, `version`, `winmm`, `dbghelp`, `winhttp` and
`wininet` DLLs, loose ReShade proxies and active legacy chains. Even a legitimate game file with
one of those names can block activation. This placement also refuses game-local console edits.

## Start once

1. Call `prepare_activation(target, release, profile)`. Keep the returned `token`, `report` and
   `activation` private. Check the fields below before building the launch command.
2. If the user backs out or the adapter rejects the layout, `cancel` the unused token.
3. Call `begin_activation(target, token, profile)` with the **same profile**, including argument
   and tool order. Backline rechecks the release, files, settings, mapping and tools.
4. Only a fresh `dispatch_once: true` permits one start. Save `session` privately, start the game
   and poll `observe` until idle. If the reply is lost, follow [launch recovery](PLACEMENT.md#recover-a-launch).

| `activation` field | What to check |
| --- | --- |
| `v`, `placement`, `target`, `game` | Version 1, `managed_external` and the expected registration and game |
| `client` | Executable path as seen by the game |
| `directory`, `guest_directory` | Absolute host path and corresponding Windows path |
| `manifest`, `manifest_sha256` | Host path to `manifest.json` and lowercase SHA-256 of its bytes |
| `release` | Same data as the manifest. Use `destination` inside the bundle and `name` for imports. |
| `requirements` | Graphics and texture tier options the launcher must honor |

Use the paths only for this launch. Backline stores a fingerprint of the profile and discards the
argument list. Dispatch approval cannot confirm that a runner loaded the runtime.

For a Rust adapter using Prelude, replace `begin_activation` with
`begin_activation_launch(token, &profile, launch)`, then use `start` and `observe_session`.

## Switch versions or remove files

All prefixes attached to one installation share its selection. Show the affected IDs before approval.

| Intent | Effect |
| --- | --- |
| `ensure` | Select and enable a verified version. To roll back, choose an older version still accepted by the signed catalog. |
| `repair` | Replace a damaged copy with a fresh one. Preserve the enabled state. |
| `disable` | Prevent activation and retain the files. |
| `remove` | Release the selection after detaching extra bindings. Like `disable`, this works even after the game is gone. |

Backline records the expected files before copying. It verifies and flushes each file, then
switches the selection by atomically replacing the receipt. After interruption, check
`status.last_revision` and `generation`. The previous selection applies until the receipt changes.

To reclaim space, call `collection`, review `removable` and `preserved`, then pass the returned
revision to `collect`. Backline checks all registrations and blocks cleanup during a pending
or active launch. It removes only unreferenced verified files and recorded temporary copies.
Changed or unknown files stay in place. Unsafe links or invalid records can stop cleanup.
After interruption, request a fresh preview. [Staged files and exports](PLACEMENT.md#what-survives-a-restart)
have separate cleanup rules.
