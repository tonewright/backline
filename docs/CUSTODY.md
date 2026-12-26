# WuWa ownership

Use one Backline store and one Overtone custody directory per user. Stagehand collects
consent and coordinates the two owners. Overtone releases or restores its deployment.
Backline verifies the release, manages its own receipt and performs file transactions.
Prelude handles discovery, process observation and startup.

## Select the store

Use `Deployment::open_user()`. WuWa registration, writes and start preparation require
this store so that Overtone can find the receipt. An unrelated private store fails with
`shared_store_required`. Preserve any existing private deployment and resolve it with the
owning installer first. Never copy a receipt between stores.

| Host | Backline | Overtone |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%\backline` | `%LOCALAPPDATA%\Overtone\handoffs` |
| Native Linux | `$XDG_STATE_HOME/backline` | `$XDG_DATA_HOME/overtone/handoffs` |

Linux defaults to `~/.local/state` and `~/.local/share`. Use absolute paths. Setting
`OVERTONE_HOME` alone leaves custody shared. A Windows helper running inside a Proton
prefix cannot be assumed to share the native store, physical identity or file locks.
Verify those properties before mixing writers.

## Lock order

Both writers key the physical `Client/Binaries/Win64` directory by the lowercase SHA-256
of the compact JSON array `[volume,file_index]`. Different paths to the same directory
compete for the same lock.

1. Acquire Overtone's exclusive `<key>.lock` before any Backline lock, including on the
   first registration. Overtone may already hold this lock when the store is created.
2. Lock the Backline registry. Registration takes it exclusively and repeats path and
   identity checks before publishing. Binding changes and quarantine also require exclusivity.
3. For an existing target, take the destination lock, then the game image lock and the
   applicable prefix lock. A deployment write takes the destination exclusively.
   Overtone takes shared registry and destination locks when the store exists.

Backline returns `busy` on contention. Overtone retries the complete lock sequence for
up to five seconds. Release read guards before calling another writer, awaiting consent
or downloading files. Inspection and cleanup of an existing launch hold grant no write
or start permission. Preflight, reservation and dispatch recheck custody.

## Transfer ownership

Require Overtone handoff v1. Only Overtone writes `<key>.json`. Backline reads a format 1
object for the exact identity, with `to: "backline"`, a recognized `state` and an `after`
map of unique supported paths to lowercase SHA-256 digests. It binds the whole document
to the approval. No path supplied by the record is used to open a file.

| Overtone record | Backline decision |
| --- | --- |
| Absent | Allow a clean install or existing Backline receipt. Refuse first adoption and reclamation from Overtone. |
| `releasing`, `returning` | Stop and recover through Overtone. |
| `released` | Verify the baseline before accepting a claim. |
| `returned` | Leave ownership with Overtone. Only empty obsolete metadata can be quarantined. |
| Invalid, unreadable or uncertain | Preserve both stores and stop. |

For a new claim, compare the released inventory with the actual files under the lock.
Resolve graphics conflicts with their owner first. ReShade, OptiScaler and foreign proxies
cannot be imported through this handoff.

- **Exact signed Proxy** — Review `Intent::Migrate` with no add-ons. All five files must
  match the eligible signed release. If Overtone retained the original compiler at
  `overtone-chain/kept/game/dxcompiler.dll`, verify and cache it before adoption.
- **Private or mismatched build** — Have Overtone save the build and restore the game.
  Only the released compiler and schema may remain in the managed slots. Review
  `Intent::Install` separately.
- **Delegated to Overtone** — Require restoration and a separate `Intent::Reclaim` for
  owner `overtone`. Check the original delegation baseline. Review installation next.

After the claim, Overtone derives `taken` from the receipt. Backline checks the custody
document and uses its own receipt for updates, repair, layout changes, rollback and
removal. The old inventory describes only the transfer. To return ownership, remove
through Backline, then review and apply Overtone's `take_back`. Confirm `returned` and
the restored files. See the [refusal codes](PROTOCOL.md#handle-failures).

## Recover an interrupted claim

Call `Installation::pending_deployment()`. A pending transaction reports the original
binding ID in `target`, the physical `directory_identity` and the approved Backline plan
`revision`. This query keeps the committed status digest stable. It exposes no journal
edits. Compare all three fields with the saved approval and use
`recover_revision(&revision)` on that binding. It checks again under the write lock.
A different or completed transaction returns `stale_plan`. Reconcile before retrying.

If there is no journal, compare the committed generation, `last_revision`, layout and
inspected inventory. Older journals report no target or revision. Preserve them for
separate review using the existing `recover()` path. Never infer consent from a missing
field. Upgrade all writers together. Older readers may refuse the new receipt fields.

## Review a replaced directory

1. Reopen the old ID and call `Installation::retirement()`. Show both identities,
   bindings, originals, borrowed files, tools, rollback objects, activity and recovery.
   A missing path, inaccessible entry or unavailable volume is insufficient evidence.
2. Only a different directory on the same volume can qualify. Require `ready`, review the
   affected bindings and pass the approved revision to `retire`. Pending work, uncertain
   activity, delegation or damaged backups block retirement.
3. Quarantine preserves the old key, receipt and cache references. It changes no game
   files. Other paths to the old identity remain blocked. After a lost reply check
   `retired_revision` or repeat the same approval.
4. For the new directory call `Deployment::review_registration(&target)`. Show its
   identity and `prior_bindings`. Obtain separate approval for
   `register_reviewed(target, &revision)`. Deployment still needs its own plan.
5. If the original returns at its registered path, review retirement again.
   `can_reactivate` permits a separate `reactivate(&revision)` after revalidation.
   Inspect the original files before deploying or starting.

This recovery path covers game-local WuWa only. See [CLI operations](PROTOCOL.md#ownership-and-recovery).
