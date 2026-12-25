# Command reference

**Status:** built, 2026-12-25. Version 1 of the local request and response interface.

Run `overtone-deploy rpc` by trusted absolute path. Send one UTF-8 object to stdin and close it. Read one
UTF-8 response from stdout. The input limit is 1 MiB. No prompts, network requests or background service.
Diagnostics go to stderr. Use `--help` or `--version` for a person.

```json
{"v":1,"id":"check","request":{"op":"capabilities"}}
```

```json
{"v":1,"id":"check","status":"ok","result":{"version":"0.1.0","games":["wuwa","zzz","example"],"placements":["game_local"],"external_dispatch":true,"network":false,"elevation":false,"export":true}}
```

`v` selects the protocol. `id` is a nonempty correlation string of at most 128 UTF-8 bytes. Generate a
fresh one per call. It does not deduplicate mutations. Match the response ID and version. Ignore added
result fields, refuse unknown outcomes and use only operations defined here. A malformed envelope may
lack a response ID. Clients should always negotiate before attempting a mutation.

## Requests

Put the fields below inside `request` with `op`. Paths are absolute host paths. Game IDs are `wuwa`, `zzz`
and the inert `example`. A `target` is the opaque ID returned by registration. Treat all identifiers and
revisions as opaque strings. A `release` is an exact version string.

| Operation | Fields | Successful result |
| --- | --- | --- |
| `capabilities` | none | Version, games and available placement strategies. |
| `register` | `selection` | `target`. An identical registration returns the same ID. |
| `unregister` | `target` | Empty result. Requires a clean, inactive binding. |
| `status` | `target` | Last release, generation, recovery flag, cached `view`, launch `requirements`, current activity and optional hold revision. |
| `inspect` | `target` | Slots with basename, optional SHA-256, ownership and drift, plus add-on conflicts. Reads the installation while idle. |
| `resolve` | `game`, `release`, `directory` | Verified sequence, version and required artifacts. Persists accepted signed metadata. |
| `stage` | `game`, `release`, `directory` | Verified staged release. Source names are fixed by the catalog. |
| `export` | `game`, `release` | New caller-owned `directory` and manifest on disk. |
| `plan` | `target`, `intent` | `ready`, `changed` and `preview` with revision, intent, generation and ordered steps. |
| `apply` | `target`, `intent`, `revision` | Receipt generation and changed basenames. Never launches. |
| `recover` | `target` | Empty result after undo or when nothing is pending. |
| `prepare_start` | `target`, `release`, `revision` | Commits a matching ensure and returns a single-use `token` and `report`. |
| `prepare_current` | `target`, `release` | Same reservation, only for unchanged managed content. |
| `cancel` | `target`, `token` | Empty result after invalidating an unused reservation. |
| `begin_dispatch` | `target`, `token` | `dispatch_once` and `session`. Only a fresh success permits one start. |
| `observe` | `target`, `session` | `activity`. After observing the client and confirming idle, clears the hold. |
| `reconcile_cancelled` | `target`, `hold_revision`, `owner_stopped` | Releases only that abandoned handoff. Requires explicit confirmation and independently observed idle. |

## Register and inspect

```json
{"v":1,"id":"1","request":{"op":"register","selection":{"game":"wuwa","root":"/games/WuWa","library":"/mods","placement":"game_local","environment":{"kind":"proton","prefix":"/home/alex/pfx","guest_user":"alex"}}}}
```

For Windows use `{"kind":"windows"}` and Windows paths. Verify the profile using `status`. Use the actual
returned ID in place of `TARGET`. `inspect` needs no release. It reads a fixed set of destinations, so a
missing library does not prevent reviewing or undoing an existing placement.

```json
{"v":1,"id":"2","request":{"op":"inspect","target":"TARGET"}}
```

The cached `view` contains runtime-visible `root`, `starter`, `client` and `library`, plus host paths and
directory identities. Older pre-release records can lack the new fields. Empty values require a fresh
registration. `requirements.graphics` lists supported alternatives, `incompatible` lists conflicting
options, and `tiers` lists alternatives when a texture tier is required. Validate these against the actual
launcher profile before preparing. `dispatch_once` authorizes one handoff. It cannot certify arguments,
tier freshness, settings or options owned by a different program.

## Submit a reviewed change

`intent` supports `{"action":"ensure","release":"VERSION"}`, `{"action":"repair"}` and `{"action":"remove"}`.
The first two need a selected signed release and any necessary files staged. A missing original blocks
restoration. A plan with `ready:false` is a successful inspection with blockers. Never apply it.

```json
{"v":1,"id":"3","request":{"op":"plan","target":"TARGET","intent":{"action":"remove"}}}
```

```json
{"v":1,"id":"4","request":{"op":"apply","target":"TARGET","intent":{"action":"remove"},"revision":"REVISION"}}
```

Preview rows identify `name`, `action` and optional `reason`. Actions are `keep`, `borrow`, `create`,
`preserve`, `update`, `remove`, `restore` and `block`. A no-op keeps the generation. A changed receipt
can advance the generation without changing a file, for example when recording a borrowed support file.

## Refusals and interrupted calls

Exit 0 means the request was answered. Check `status` for `ok` or `refused`. Exit 2 means invalid input or
unsupported syntax. Exit 1 means an I/O or persistent-state error. Failure replies use `code` and may include
a diagnostic `message`. Never branch on translated or OS error text.

| Codes | Caller action |
| --- | --- |
| `invalid_request` | Correct the version or request. |
| `busy`, `active`, `activity_unknown` | Wait for the operation or game. No writes or automatic retries of a start. |
| `stale_plan`, `conflict` | Reinspect and ask for fresh approval. A consumed token is stale too. |
| `setup_required`, `layout_unverified`, `unsafe_path` | Correct the profile or report an unsupported layout. Never switch placement automatically. |
| `release_rejected` | Check provenance, expiry, version, compatibility and staged content. |
| `permission_refused`, `io` | Check local access and disk state. Backline never elevates. |
| `record_invalid`, `recovery_required` | Preserve state, inspect the registration and follow [recovery](PLACEMENT.md). |

Lost response, timeout or malformed output leaves the result unknown. Query `status` and inspect the
generation. A deployment may already have committed before reservation failed. Do not retry dispatch. If the
session ID was lost, follow the explicit abandoned-owner procedure. Keep tokens out of logs. See the
[executable conversation](../examples/external.py) for all transitions including end-of-session cleanup.
