# JSON command reference

Run `backline rpc` using a trusted absolute path. Write one UTF-8 JSON object to stdin
(maximum 1 MiB), close stdin and read one response from stdout. Diagnostics go to stderr.

## First request

```json
{"v":1,"id":"check","request":{"op":"capabilities"}}
```

Check the response `v`, `id` and `status`. On `ok`, read `result`. Check the advertised features
before making changes. Ignore extra result fields and stop on unknown outcomes.

- Give each request a fresh `id` of 1–128 Unicode characters. Reusing an ID can repeat a change.
- Put the operation and its fields inside `request`. Use absolute host paths, exact release
  versions and the IDs returned by Backline. Games are `wuwa`, `zzz` and `example`.
- See the [request schema](request.schema.json) and runnable Python examples for
  [game-local](../examples/external.py) and [external](../examples/managed.py) placement.

## Register and inspect

```json
{
  "v": 1,
  "id": "register-1",
  "request": {
    "op": "register",
    "selection": {
      "game": "wuwa",
      "root": "/games/WuWa",
      "library": "/mods",
      "placement": "game_local",
      "environment": {"kind":"proton","prefix":"/home/alex/pfx","guest_user":"alex"}
    }
  }
}
```

On Windows use `{"kind":"windows"}` and Windows paths. `game_local` is the default.
See [external activation](ACTIVATION.md) for `managed_external`. Backline refuses `prefix_only`.

| Operation | Fields | Result |
| --- | --- | --- |
| `capabilities` | None | Version, games, placements and supported features |
| `lookup` | `game`, absolute `root` | Physical `directory_identity` and all matching `bindings`. No registration or prefix selection. |
| `registration` | `target` | Verified `id`, typed `target`, `directory_identity`, `view` and `bindings`. The read lease ends with the request. |
| `register` | `selection` | `target` ID. Identical registrations return the same ID. |
| `attach` | `target`, `selection` | New `target` for another prefix sharing this installation |
| `unregister` | `target` | Detaches one idle registration. Remove the deployment before detaching the last one. |
| `status` | `target` | Cached paths, ownership, version, generation, recovery state and current activity |
| `inspect` | `target` | File names, hashes, ownership, drift and conflicts. Requires idle. |

`status.view` contains runtime-visible paths and host identities. Verify them against the
selected profile. Missing identities in old registrations require [migration](COMPATIBILITY.md).
`status.requirements` lists supported graphics options, incompatible flags and recognized tiers.

## Ownership and recovery

Check `capabilities` for `custody: [1]`, `retirement: [1]` and `pending_deployment: true`.
Read the [review rules](CUSTODY.md) before applying a revision.

| Operation | Fields | Result |
| --- | --- | --- |
| `retirement` | `target` | Old and observed identities, bindings, backups, activity, recovery, eligibility and revision |
| `retire` | `target`, `revision` | Quarantines the old registration and retains all bindings |
| `reactivate` | `target`, `revision` | Reopens the original identity after a separate review |
| `review_registration` | `selection` | `directory_identity`, `prior_bindings`, `revision` |
| `register_reviewed` | `selection`, `revision` | New `target` ID |
| `pending_deployment` | `target` | `pending` is null or contains `directory_identity`, `target` and `revision`. Older journals lack the last two values. |
| `recover_revision` | `target`, `revision` | Undoes only that pending approval |

## Acquire and clean up files

| Operation | Fields | Result |
| --- | --- | --- |
| `resolve` | `game`, `release`, `directory` | Verified sequence, version and artifacts. Saves signed metadata. |
| `missing` | `game`, `release` | Absent or damaged `artifacts` |
| `stage` | `game`, `release`, `directory` | Verified release imported from the specified folder |
| `export` | `game`, `release` | Caller-owned `directory` with verified files and manifest |
| `eviction` | `game`, `release` | Removable staged `objects`, `bytes` and `revision` |
| `evict` | `game`, `release`, `revision` | Removes reviewed objects after checking references |
| `collection` | `game` | `removable` runtime IDs and filenames, `preserved` IDs and `revision` |
| `collect` | `game`, `revision` | Rechecks activity, references and contents before cleanup |

Check `capabilities.game_local_layouts` for supported layouts by game, default first.
`resolve`, `missing`, `stage`, `eviction` and `evict` accept an optional `layout` of `proxy` or
`standalone`. Omit it for the original game policy. Use the same selection throughout.
`status.layout` and `inspect.layout` report the current local layout or null.
`status.rollback_release` names the saved Proxy version when available.

## Review changes

| Operation | Fields | Result |
| --- | --- | --- |
| `settings` | `target`, `edit` | File, affected bindings, edit, `changed` and `revision` |
| `configure` | `target`, `edit`, `revision` | `changed` after applying the approved edit |
| `plan` | `target`, `intent` | `ready`, `changed` and `preview` |
| `apply` | `target`, `intent`, `revision` | Receipt generation and changed filenames |
| `recover` | `target` | Undoes an interrupted deployment. Safe to repeat. |

For `edit` use `"paths"`, `"console"`, `"remove_console"` or a verified build record such as
`{"build":{"content":[0,0,0,0,0,0,0,170],"link":[0,0,0,0,0,0,0,27]}}`.
Both IDs use eight big-endian bytes.

**Never apply a plan with `ready: false`.** Review `preview.steps` and `preview.bindings`.
Send the same intent and `preview.revision` to `apply`. A receipt change can advance the
generation without changing files.

| Intent | Where it applies |
| --- | --- |
| `{"action":"install","layout":"standalone","release":"VERSION"}` | Fresh local selection. WuWa also accepts `proxy`. |
| `{"action":"migrate_layout","layout":"standalone"}` | Change a complete WuWa Proxy receipt at the same release |
| `{"action":"rollback_layout"}` | Restore the saved Proxy version and file hashes |
| `{"action":"ensure","release":"VERSION"}` | Install the default, update the selected layout or enable an external runtime |
| `{"action":"repair"}` | Restore the current release |
| `{"action":"remove"}` | Restore game files or release the external selection |
| `{"action":"disable"}` | Suspend a managed external runtime |
| `{"action":"migrate","release":"VERSION","addons":[]}` | Adopt eligible game-local files |
| `{"action":"set_addon","proxy":"dxgi","enabled":false}` | Park a migrated WuWa tool. Use `true` to enable it. |
| `{"action":"delegate","owner":"my.launcher"}` | Transfer a clean game-local registration to another provider |
| `{"action":"reclaim","owner":"my.launcher"}` | Reclaim it after that provider restores the original files |

Ready game-local plans include `preview.local` when the current or next receipt
has an explicit layout. This covers [WuWa](ONE-WAY-IN.md) and ZZZ Standalone,
including an unchanged `ensure` and the last removal. Blocked plans and plans
using only inferred legacy defaults omit it.

Compare `preview.local.before` and `preview.local.after`. Each gives `release`,
`layout`, `files` (fixed basename to SHA-256), `borrowed` and `original_compiler`.
The inventory includes unowned occupants. After removal, `layout` and `release`
are null, `borrowed` is empty and `files` still includes retained support files
and any restored compiler. Check `preview.layout` for the resulting selection.

For a new WuWa [handoff](CUSTODY.md), send `addons: []`. Only existing tool receipts
support `set_addon`.
Check `preview.original_compiler` for the digest Backline would restore.

Steps include `name`, optional `reason` and `action`. Actions are `select`, `keep`, `borrow`,
`create`, `transfer`, `adopt`, `relocate`, `preserve`, `update`, `remove`, `restore` and `block`.

## Start and observe

| Operation | Fields | Result |
| --- | --- | --- |
| `conflicts` | `game`, `profile` | Renderer and resource conflicts involving the runtime and declared tools |
| `preflight` | `target`, `arguments` | Checks the final argument array, installed tier and profile |
| `prepare_start` | `target`, `release`, `revision` | Applies an approved game-local `ensure` plan and returns `token` and `report` |
| `prepare_current` | `target`, `release` | Same reservation for an unchanged game-local installation |
| `prepare_activation` | `target`, `release`, `profile` | External reservation with `token`, `report` and `activation` |
| `preview_activation` | `target`, `profile` | Verified activation without a hold or permission to start |
| `prepare_bound_activation` | `target`, `release`, `profile`, `presentation` | Runner reservation with `token`, `report` and `activation` |
| `begin_bound_activation` | `target`, `token`, `profile`, `presentation` | Rechecks the [runner inputs](ACTIVATION.md#start-once) and returns `dispatch_once` and `session` |
| `cancel` | `target`, `token` | Cancels an unused reservation |
| `begin_dispatch` | `target`, `token` | Game-local `dispatch_once` and `session` |
| `begin_activation` | `target`, `token`, `profile` | Rechecks the external profile and returns `dispatch_once` and `session` |
| `observe` | `target`, `session` | `activity`. Confirmed idle clears the hold. |
| `reconcile_cancelled` | `target`, `hold_revision`, `owner_stopped` | Releases an abandoned hold after [operator confirmation](PLACEMENT.md#recover-a-launch) and a fresh idle scan |

A [`profile`](ACTIVATION.md#check-graphics-conflicts) contains tokenized `arguments` and active
`tools`. Only a fresh `dispatch_once: true` permits one start. Your launcher starts the game.

## Handle failures

Exit 0 means `ok` or `refused`. Exit 1 indicates an I/O or state error. Exit 2 indicates invalid
input. Malformed requests may lack a response ID. Branch on `code`, never on `message`.

| Code | Next step |
| --- | --- |
| `invalid_request` | Correct the request. |
| `busy`, `active`, `activity_unknown` | Wait. Keep files unchanged. |
| `stale_plan`, `conflict` | Inspect again and request fresh approval. A consumed token is also stale. |
| `setup_required`, `layout_unverified`, `unsafe_path` | Correct the selection or report an unsupported layout. |
| `release_rejected` | Check signature, expiry, version, compatibility and staged files. |
| `cancelled` | Inspect the committed state. |
| `missing_original` | Keep the receipt and recover the original from a trusted backup. |
| `handoff_required` | Request a reviewed Overtone release. |
| `handoff_unfinished` | Complete Overtone recovery before planning. |
| `ownership_unknown` | Preserve both stores. Check the custody record, access and identity. |
| `owned_elsewhere` | Overtone took the directory back. |
| `files_changed` | Check the released inventory and compiler backup. |
| `shared_store_required` | Resolve the shared per-user store before retrying. |
| `replacement_review_required` | Review the obsolete registration and its replacement separately. |
| `quarantined` | Inspect retirement. Reactivation needs the original directory. |
| `registration_uncertain` | Check disk state and look up the registration under a guard before retrying. |
| `permission_refused`, `io` | Check access and disk state. Never elevate the CLI. |
| `record_invalid`, `recovery_required` | Preserve state and follow [deployment recovery](PLACEMENT.md#recover-a-deployment). |

**Lost reply or timeout?** Check `status.generation` and `last_revision`. A matching revision
confirms the last state-changing plan. No-ops leave it unchanged. Later changes can obscure
earlier results. Installation may have succeeded even if reservation failed.
Never repeat dispatch. Follow [launch recovery](PLACEMENT.md#recover-a-launch).
