# Stagehand catalog handoff

## Current local revision for Stagehand

Use Backline `2783c421070d27b2776d79aa84deed97d6f5f5c4` on
`feature/current-external-play` for the local manual Play integration.
Stagehand `664555935dc29b527ab2334df37155bc46d3d963` pins the earlier
`dc16156940d3c79e3b86157a67a44120a069a5a3`, which supports migration
trials only. The new revision passed [disposable consumer checks](VALIDATION.md#verify-routine-manual-play).
It includes the catalog API from `6575bd3` and pins Prelude
`d9ef14288bafd69f657bef7840d62d3bf32d5d23`. Consume it through
`stagehand::backline::prelude`. Use a local path dependency in a disposable
checkout. Keep the production dependency unchanged until the commits are available
upstream. Offline builds require both revisions locally.

On Linux, treat a matching thread label as busy. Keep the hold unresolved
when only the label disappears. Use Backline observation for completion and
supply only full basenames from complete surveys to `Snapshot::from_names`.

Earlier [consumer and product checks](VALIDATION.md#verify-catalog-policy-and-recovery)
passed with Stagehand `0ff1dd7e1b6bf9891f76ea5a227cc54f4efdf3fc` on Windows
and Linux. Existing callers can retain the same APIs. `Game::ALL` includes the
inert example. Preserve originals and pending work on `record_invalid`. Backline
now checks all journal destinations and both digests before undo. The nine
catalog checks still use the verifier from Stagehand
`e3e747c7169e6da0acf904a7b3c917168711ddc4` and passed on both hosts.

## Manual Play for Stagehand and Overtone

Choose the [current binding flow](INTEGRATION.md#review-routine-manual-play)
only for an explicit, unchanged Windows WuWa Standalone deployment with one
binding and no saved rollback. Check `target.supports_external_current()`.
Use `review_external_current`, `prepare_external_current` and
`begin_external_current` with fresh host evidence and one-use consent.
Implicit graphics require explicit disclosure of an unknown renderer.
Save and observe the session before one manual Play.

Keep the separate [migration trial](ONE-WAY-IN.md#stagehand-handoff) for
migrated receipts. Never fall back to another hold or generic dispatch on
refusal. No host adapter or production integration has been changed here.

## Picker and review capabilities

Use [`game.discovery_hints()`](INTEGRATION.md#select-discovery-sources) in
the shared picker. Check `kuro` for Kuro records and `hoyoplay_id` for
HoYoPlay paths. Use `steam_folder` for Steam discovery and the optional
folder fallback. Call `matches_folder_name(entry.file_name())` before probing
a named child. Keep explicit manual inputs, generic Epic records, source
priority and guarded revalidation in Stagehand.

Use `target.supports_replacement_review()` when a registration is stale.
Use `target.supports_external_trial()` to offer a trial review. A true
result still requires preflight and approval. Keep the specific WuWa writer
and transfer checks in the adapter that understands that protocol.

## Shared native deployment preview

Use `target.game.uses_overtone_custody()` for the [registration and plan
lock order](CUSTODY.md#lock-order). WuWa returns true, ZZZ and the example
return false. Drop the read guard before custody planning, then reacquire
it and compare registration and status. For ZZZ, [remove the legacy writer
from the supported build](INTEGRATION.md#zzz-writer-exclusion) and use only
the shared deployment path. Never fall back on refusal or a lost reply.

For WuWa and ZZZ, require `plan.ready()` and use `plan.local.as_ref()` for
the reviewed `LayoutPreview`. Explicit ZZZ Standalone now supplies both
images on install, ensure (including no change), repair and last removal.
Check `before` against the status and inspected hashes. Reconcile `after`
against the resulting receipt and files. Removal clears the selection and
borrowed list. Retained support files and any restored compiler remain
in `after.files`. Occupied slots alone establish no ownership.

If a borrowed file disappears, a removal preview still lists it in
`before.borrowed` and omits the path from both file maps. Repair and Ensure
block if they would recreate it as owned. Keep the product's drift checks.

Blocked plans, shared removal and layout-less v1 operations have no preview.
Keep the existing selection on Ensure. Never infer permission to migrate
or roll back from a preview. ZZZ retains its prior approval calculation,
optional schema and scan policy. The extra reversible checks still apply
to explicit WuWa layouts. Preserve Stagehand's consent, exclusive binding,
directory, graphics, custody and recovery checks. Rebuild any Stagehand
checkpoint that includes the serialized preview before seeking approval.

Run `cargo test --locked --offline --lib one_way` from Backline. These
[fixtures](VALIDATION.md#verify-catalog-policy-and-recovery) use test-signed
inert bytes. The shared Stagehand executor and live releases remain outside
this check.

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
   private import directory to `store.source(game, Some(layout))?.resolve(...)`.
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

## Deployment boundaries

Stagehand chooses Standalone for fresh game-local installations with
`Operation::install`. Backline's compiled game descriptions fix executable
paths, allowed destinations, layouts, add-on slots, settings and custody.
A signed catalog cannot define new paths or grant a capability. Prelude
remains generic. WuWa handoff v1 and its release inventory remain specific
to Overtone. Existing receipt and journal formats are unchanged.

Layout-less local v1 receipts retain WuWa Proxy and ZZZ Standalone. `Ensure`
preserves the receipt choice. Require explicit migration before replacing Proxy
and a verified saved layout for rollback. Fresh Standalone has no historical
Proxy. Preserve ownership, backups, borrowed files and independent approvals.
See [ONE-WAY-IN](ONE-WAY-IN.md) and [custody](CUSTODY.md).

## Disposable check

Run `python tools/check_catalog.py ../stagehand` from Backline with cached
dependencies. [Validation](VALIDATION.md#reconcile-a-catalog-with-stagehand)
describes the verifier fixture and its limits.
