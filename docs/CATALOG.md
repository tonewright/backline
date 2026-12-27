# Stagehand catalog handoff

## Standalone API change

This local API supersedes `936ccff` and the intermediate `9027df0`.
Keep Prelude `d9ef14288bafd69f657bef7840d62d3bf32d5d23` through the Backline
re-export. Rebuild both hosts and refresh approvals. Use disposable fixtures.

Stagehand `ca36b08` already uses `install.review(intent)?` in `src/game.rs`.
Keep that combined read and the independent post-apply check in `src/native.rs`.
Update acquisition, deployment and manual Play callers together.
The [catalog check](VALIDATION.md#reconcile-a-catalog-with-stagehand) builds
the index reader in isolation. It does not build the product host.

| Caller | Required change |
| --- | --- |
| Product host | Route every deployment operation through Stagehand and Backline. Delete direct placement, old updater and recovery fallbacks. Preserve product reference checks. |
| Registration | Use `Deployment::open_user()` and normal Backline locks. Remove `uses_overtone_custody` and transfer orchestration. Keep `supports_replacement_review` and reviewed replacement registration. |
| Selection | Use `game.supports_standalone(placement)`. Treat `RuntimeLayout::Standalone` as evidence. Drop Proxy, adoption, add-on relocation, delegation, migration and rollback intents, errors and UI. Remove reads of `external_owner`, `addons` and `rollback_release`. |
| Execution | Use `Intent::Install { release }`, `Ensure`, `Repair`, `Remove` and reviewed checkpoints. Refuse [unsupported state](ONE-WAY-IN.md#unsupported-state). Retain `Disable` only for managed external activation. |
| Manual Play | Drop migration trials. Check `supports_external_play()` and use the [current review, reservation and dispatch](INTEGRATION.md#review-routine-manual-play). Revalidate options. Keep observing delayed starts. No fallback on refusal. |

Use `store.source(game)` directly. Call `resolve`, `missing`, `stage`,
`stage_with_progress`, `eviction` and `evict` on that source. Continue
to read `accepted_catalog` and `export` on the store. Remove `layout`
from acquisition and install requests, including JSON. Verify the returned
layout. Leave private receipts in place if a shared-store check fails.

## Picker and review capabilities

Use [`game.discovery_hints()`](INTEGRATION.md#select-discovery-sources) in
the shared picker. Check `kuro` for Kuro records and `hoyoplay_id` for
HoYoPlay paths. Use `steam_folder` for Steam discovery and the optional
folder fallback. Call `matches_folder_name(entry.file_name())` before probing
a named child. Keep explicit manual inputs, generic Epic records, source
priority and guarded revalidation in Stagehand.

## Shared native deployment preview

Call `install.review(intent)?` for game-local operations. Its `inspection` and
`plan` share a single observation. Keep `inspect()` for inventory alone and
`plan(intent)` for a plan alone. Managed external bundles use separate reads.
Refresh outstanding approvals. Both games bind directory and guest mappings,
and reject changed runtime files or digests at the same installed version.

For WuWa and ZZZ, require `plan.ready()` and use `plan.local.as_ref()` for
the reviewed `DeploymentPreview`. Both `before` and `after` are `FileInventory` values on
install, ensure (including no change), repair and last removal. Supported
v1 ZZZ receipts keep their format. Parked WuWa tools remain unowned and
appear in both file maps while present. Backline checks the expected
inventory again before committing either game's changed receipt.
Check `before` against the status and inspected hashes. Reconcile `after`
against the resulting receipt and files. Removal clears the selection and
borrowed list. Retained support files and any restored compiler remain
in `after.files`. Occupied slots alone establish no ownership.

If a borrowed file disappears, a removal preview still lists it in
`before.borrowed` and omits the path from both file maps. Repair and Ensure
block if they would recreate it as owned. Keep the product's drift checks.

Stop on a missing preview or blocked plan. Recheck all affected product
users, file hashes, originals, directory identity, launch holds and pending
work. The [Backline fixtures](VALIDATION.md) exercise the library. Rebuild
the host against the new API and test its callers separately.

## Read the accepted catalog

`Deployment::accepted_catalog(&self) -> Result<Option<AcceptedCatalog>>` reads
the store shared by all games. The snapshot owns its data and holds no lock
after return. No game selection, registration or idle check is needed.

| Result | Meaning |
| --- | --- |
| `Ok(None)` | No acceptance record. Other trusted stores can still impose a floor. |
| `Ok(Some(c))` | Backline verified the original bytes with its trusted keys, checked the signed sequence and recomputed the digest under the shared store lock. |
| `Err(e)` | Stop. Retry contention later. Preserve damaged state for recovery. Never convert an error to an empty floor. |

An absent record cannot distinguish a new store from deletion of its history.
Keep each store private and retain independent observations across retries.

Use `c.sequence() -> u64`, `c.digest() -> &str` (lowercase SHA-256 of exact
index bytes) and `c.signed() -> (&[u8], &str)` (index and original detached
hex signature text). Preserve whitespace and line endings. There is no
reserialization, write, network access or CLI change. An expired catalog
remains evidence of the floor. Freshness is still required for selection,
staging and changes. Only an unchanged previously accepted launch can use
expired metadata. Known withdrawals still block launch.

## Integrate acquisition

1. Under Stagehand's coordination, read every trusted store. Build a Stagehand
   `Stamp` from each verified sequence and digest. Use `Stamp::reconcile`.
   Stop on any same-sequence disagreement. Reverify the highest exact bytes
   and detached signature against all floors in each consumer. Check freshness
   before acquisition. A disagreement between parsers or policies blocks work.
2. Select the compatible product set. Supply the same signed files through a
   private import directory to `store.source(game).resolve(...)`.
   Read `accepted_catalog()` again **even on error**. A valid newer catalog
   advances the floor before a missing, incompatible or withdrawn runtime
   is refused. Reconcile that evidence before returning the refusal. Never
   retry against an older catalog. A damaged prior record blocks resolution.
3. Match the snapshot to the approved digest and sequence, then check
   `Release::sequence()`, version, game, layout, machine and the exact artifact
   mapping. Backline separately pins the extracted compiler. Bind the full
   selection to the reviewed operation. Use the same game, layout and version
   with `source.at_catalog(&snapshot)` for `missing`, `stage` or
   `stage_with_progress`. Compare the returned release and every missing file
   with the selection. See the [Rust example](INTEGRATION.md#bind-acquisition-to-a-reviewed-catalog).
4. The bound source checks both fields under the operation lock before any
   import or progress callback. A newer valid floor invalidates approval even
   with identical payloads. A bound `resolve` can still advance the floor
   before returning `Error::Stale`. Unbound calls retain their current-catalog
   semantics. The stores have separate locks. Refresh both before authorizing
   each subsequent transaction. Staging grants no deployment authority.

## Disposable check

Run `python tools/check_catalog.py ../stagehand` from Backline with cached
dependencies. [Validation](VALIDATION.md#reconcile-a-catalog-with-stagehand)
describes the verifier fixture and its limits.
