# External activation v1

Use `managed_external` when your runner can load Overtone from a directory
outside the game. Backline keeps a verified, versioned copy and supplies its
paths. **Your runner loads the runtime and starts the game.** Verify that
the runner can do both before offering this placement to players.

This guide covers where the runtime lives. For a player pressing Play in
the game launcher with a game-local runtime, see [manual Play](INTEGRATION.md#review-routine-manual-play).

## Before installing

1. Check that your adapter supports the game, release, architecture and runner.
2. Check [graphics conflicts](#check-graphics-conflicts) before downloading.
3. [Register](INTEGRATION.md#register-an-installation) with `Placement::ManagedExternal`.
   On Proton, the prefix must map the game, library and Backline state. Also check that the
   runner can see those paths inside its sandbox.
4. [Configure the profile](INTEGRATION.md#configure-the-profile), stage the selected release and
   call `preflight` with the effective game arguments. Review and apply an `ensure` plan.

To change placement, detach extra bindings, remove the old selection and
unregister the last binding before registering again.
Backline never switches automatically.

## Check graphics conflicts

Pass the effective game arguments and all enabled tools, including
configuration writers, to `LaunchProfile::conflicts`. This WuWa profile
reports competing renderers, DXGI proxies and writers of `UserEngine.ini`.

```rust
use backline_deploy::{Game, GraphicsApi, GraphicsTool, LaunchProfile, Resource};

let tool = |id: &str, api| GraphicsTool {
    id: id.into(), api, claims: vec![Resource::Dxgi, Resource::UserEngineIni],
};
let profile = LaunchProfile {
    arguments: vec!["-dx12".into(), "-krqlv=hd".into()],
    tools: vec![tool("overlay", Some(GraphicsApi::D3d11)), tool("upscaler", None)],
};
assert!(!profile.conflicts(Game::Wuwa).unwrap().is_empty());
```

Tool IDs are unique and case-sensitive. `runtime` is reserved. Omit `api` for a tool that accepts
either renderer. Use an empty `tools` list only when no tools are active.

| Result | Meaning |
| --- | --- |
| `graphics_api` | Two owners require different renderers. Both games require D3D12 for Overtone. |
| `exclusive` | Several owners claim one resource. The runtime reserves proxy names even if the release omits that DLL. |
| `graphics_occupant` in a deployment plan | Another tool is in a place the runtime needs. Leave the file and show the conflict. |

`conflicts` checks declarations only. Resolve conflicts with the player and submit the revised profile.
`preflight` checks settings, arguments and texture tiers.

Three things block a placement in the game directory: a `d3d12.dll` that Backline did not place, any
`d3d11.dll`, which selects the other renderer, and on ZZZ any `dxgi.dll`, which its client refuses. A tool the runtime loads itself,
such as ReShade in `overtone-chain`, a `*.reshade.dll` or OptiScaler under a name of its own, stays
and is left alone by removal too. This placement also refuses game-local console edits.

## Start once

A **presentation** is the launcher's digest of
the reviewed command, profile and runner information. Backline checks that
the caller supplies the same digest when consuming the reservation.

| Start owner | Reserve | Consume |
| --- | --- | --- |
| Runner already handling Play | `prepare_bound_activation` | `begin_bound_activation` |
| Rust caller starting Prelude | `prepare_bound_activation_launch` | `begin_bound_activation_launch` |

1. Use [guarded discovery](INTEGRATION.md#find-an-existing-registration) to select the binding.
   Call `guard.preview_activation(&profile)?` under the read guard. This checks the selected bundle without reserving it.
2. Build the actual command and profile together. Verify the runner, client and wrapper coverage,
   effective options, graphics provider and prefix session. Require evidence that the runner can
   see the bundle. If the client needs a challenge, generate it now, independently of the token.
3. Hash a versioned, deterministic description of those inputs, the full preview, binding and tool
   choices. Use `PresentationIdentity` with `v: 1` and a lowercase SHA-256 digest. Keep this review private.
4. Release read guards. Reserve with the release, profile and presentation. Compare the returned
   activation with the **entire** preview. A repair can move identical bytes to a new directory.
5. Recheck the runner and recompute the presentation from the retained selection and live runner
   evidence. While reserved, Backline blocks new read guards and rechecks its own files at dispatch.
   Cancel on any mismatch before beginning. Never retry through a different start method.
6. Consume once with the token, profile and fresh presentation. An existing runner continues its
   own client launch on a successful `Dispatch`. Save `session` privately and call `observe`
   until idle. Never invoke the runner again.

For a Prelude start, also pass `&launch` at reservation and move that same request into dispatch.
Save the returned binding, call `start` once and use `observe_session`. Backline compares the route,
program, entry, working directory, arguments, explicit environment changes and consent mode.
It checks direct Windows and UMU tokens against the profile and refuses raw Windows tails.
The adapter must verify inherited settings and effective Steam or wrapper options. The presentation
digest binds the caller's claim. Only the client can confirm that the runtime initialized.

If a begin reply is lost, follow [launch recovery](PLACEMENT.md#recover-a-launch).

## Compatibility with existing adapters

The profile-only Rust methods below bind the profile and bundle only. They cannot
consume reservations that include a presentation.

1. Call `prepare_activation(release, &profile)`. Keep the returned `token`, `report` and
   `activation` private. Check the fields below before building the launch command.
2. If the user backs out or the adapter rejects the layout, `cancel` the unused token.
3. Call `begin_activation(&token, &profile)` with the **same profile**, including argument
   and tool order. Backline rechecks the release, files, settings, mapping and tools.
4. Only a fresh `Dispatch` permits one start. Save `session` privately, start the game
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

For a legacy Rust adapter using Prelude, replace `begin_activation` with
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
