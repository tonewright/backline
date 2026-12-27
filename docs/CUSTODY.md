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

Call `target.game.uses_overtone_custody()` to select the lock path. This
reads the same trusted description used by registration and plan review.
WuWa returns true. ZZZ and the example return false.
For ZZZ, [exclude legacy writers](INTEGRATION.md#zzz-writer-exclusion)
before cutover. The shared turn described below does not apply.
Use `target.supports_replacement_review()` to include the game-local
placement requirement before requesting retirement.

For custody games, drop any Backline read guard before calling
`Installation::plan`. Reacquire the guard and compare the registration
and status with the reviewed selection before using the plan.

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

## Stagehand handoff

| Component | Tested interface or source |
| --- | --- |
| Backline | `bb902ad8725bcef5ef036514ad948f6db210b84e` with CLI v1, custody v1, retirement v1 and pending deployment queries |
| Stagehand | `1f4c86851642e4187b0788b52d7980ce9b308670` |
| Overtone | Writer gates `7729a00fc67b49033b06fa13d604fa54b2c93273` and handoff v1 `22a3abe75dcc1cb79d57202651851e3500ce0b7e` |
| Prelude | Original custody fixture at `40008b6cf6c9e574d4b08a05b7db732ca1b9638c` |

### Consumer changes

1. Replace the old Backline `127bb34` pin in the test workspace. Use a path dependency
   until the new commit is available upstream. Use Backline’s [pinned Prelude](../NOTICES.md) re-export.
2. Share the effective local home with the helper. In the Windows fixture set
   `LOCALAPPDATA` to the lab root before opening Backline, including in the crash child.
   The helper must see that same root's `backline` directory. Keep Kuro discovery,
   guarded physical lookup, writer checks and the single-binding pilot policy.
3. Keep the release and claim approvals separate. Map [refusals](PROTOCOL.md#handle-failures)
   explicitly. Route a replaced target to the old binding's retirement review. Never
   register a replacement in response to a lookup failure alone.
4. In `Transfer::recover_claim`, keep the context, writer, prior status and Overtone
   revision checks. Match pending `target` to the selected ID, `directory_identity` to
   the helper identity and `revision` to `claim.deployment`. Call
   `install.recover_revision(&claim.deployment)` and reconcile as before. The outer
   Stagehand approval and the inner Backline plan have different revisions.
5. Apply the same rule in `native::recover` with the saved binding, directory and
   deployment revision. The tested Stagehand source still uses `recover()`. Exercise
   guarded recovery, including a different pending approval, before live use.

### Reproduce on Windows

Use the Stagehand checkout above with the existing disposable test inputs. Its
`target` must contain the trusted v1 test executable `overtone-handoff.exe`,
`copy-review/signed` with the signed index, detached signature and artifacts, and
`copy-review/baseline/wuwa` with the five previously detached files. Omit
`--detached` to run just the three synthetic cases. Use an eligible, unexpired index
and a populated Cargo cache. Never point the fixture at installed software.

```powershell
python tools/checks.py
cargo test --locked --offline --lib ownership
cargo test --locked --offline --lib registration::tests
cargo build --locked --offline
python tools/check_release.py target/debug/backline.exe ../stagehand/target/copy-review/signed 26.1224.0
python tools/check_handoff.py ../stagehand --detached
```

[The adapter](../tools/check_handoff.py) copies tracked Stagehand sources and the selected
inputs under Backline's ignored `target/ownership`. It changes only the scratch dependency
and test harness, verifies the local dependency with `cargo tree` and runs the existing
Stagehand implementation. Each case uses disposable homes and a separate store.
The helper used here had SHA-256
`65103feacb9f2638965ce364662dc1e34861479522cc74b79e33706d1675cd73`.
Its build provenance was not independently verified.

### Results and remaining checks

The Windows helper and Stagehand passed with signed version `26.1224.0`, catalog
sequence 68. Signature, expiry, compatibility and rollback checks remained enabled.

| Case | Verified transfer |
| --- | --- |
| Exact signed Proxy | Overtone released in place, Backline adopted all five files |
| Private build | Overtone saved and restored, Backline installed the signed Proxy |
| Delegated registration | Overtone restored, Backline reclaimed and installed in separate approvals |
| Authorized detached copy | Restoration preserved the compiler of uncertain origin, then Backline installed the signed Proxy |

In every case the helper reported `taken` and `writable: false`, and refused early
return. The fixture verified all five Proxy files, reserved and cancelled starts for
both layouts, checked the full Standalone D3D12 runtime with no DXGI or startup proxy,
ran same-version `Ensure`, repaired a missing runtime and checked exact Proxy rollback.
Removal and reviewed return restored the earlier inventory and preserved the fixture
settings, library and profile.

The private case exercised denied deletion, Overtone recovery, cancellation and a child
exit during Backline installation. The fixture checked the pending approval, refused a
different revision and recovered through Stagehand. It also checked lost Overtone replies
and reconciliation of an applied claim. Separate [Backline tests](VALIDATION.md) cover
process contention using the v1 lock protocol, simulated journal publication failure,
quarantine and a version upgrade with test-signed releases.

No game or runtime DLL ran. The fixture used a simulated writer inventory and checked
the helper's refusal state without invoking an installed legacy writer. Only one real
signed release was available. Native Linux tests used disposable Proton mappings.
The Windows helper round trip does not qualify mixed Windows and Linux writers.

Before live use, qualify all installed writers and the helper build, confirm the
physical selection and shared stores, rerun with the updated Stagehand recovery calls
and obtain explicit approval. Keep Proxy as the default. The separate manual Kuro test
must check loading, graphics tools, HDR, rendering and gameplay.
