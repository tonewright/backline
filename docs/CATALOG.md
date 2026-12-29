# Integrate Stagehand with Backline

Stagehand chooses compatible releases, checks which products use them and
collects approval. Backline verifies the signed runtime and owns the files
it installs. Keep the two catalog stores independent. Exchange the signed
bytes and their verified sequence and digest through the public API.

## Standalone API change

| Operation | Current API |
| --- | --- |
| Register and discover | Use `Deployment::open_user()` in every process. Check `target.supports_replacement_review()` before [reviewing a replacement](PLACEMENT.md#review-a-replaced-directory). |
| Choose placement | Use `game.supports_standalone(placement)`. Check the returned `RuntimeLayout::Standalone`. Omit `layout` from deployment requests. |
| Acquire and clean up | Use `store.source(game)` for `resolve`, `missing`, `stage`, `stage_with_progress`, `eviction` and `evict`. Call `accepted_catalog` and `export` on the store. |
| Deploy a signed release | Use `Intent::Install { release }` for a clean registration. Use `Ensure`, `Repair` and `Remove` for the [shared lifecycle](ONE-WAY-IN.md#apply-one-reviewed-change). `Disable` applies only to managed external activation. |
| Switch runtime origin | Only a trusted native host can [select a development build or return to a signed release](HOST-BUILDS.md#review-and-checkpoint-a-switch). Check `status.origin()` and both preview origins. |
| Start manually | Check `target.supports_external_play()` and follow the [manual Play sequence](INTEGRATION.md#review-routine-manual-play). Revalidate options and observe delayed starts. Stop on refusal. |

When upgrading, rebuild callers together, use Backline's Prelude re-export
and refresh outstanding approvals. Remove direct placement and transfer
paths from the host. Preserve [unsupported records](ONE-WAY-IN.md#unsupported-state),
private stores and pending work. Never use an older installer as a fallback.

## Picker and review capabilities

Use [discovery hints](INTEGRATION.md#select-discovery-sources) to choose
candidate sources. Stagehand controls search order and asks the player to
resolve ambiguous matches. Reopen the selected binding under a
[read guard](INTEGRATION.md#find-an-existing-registration) before review.

## Shared native deployment preview

Call `install.review(intent)?` for game-local operations. Its `inspection` and
`plan` share a single observation. Use `inspect()` for inventory alone and
`plan(intent)` for a plan alone. Managed external bundles use separate reads.

1. For a deployment, require `plan.ready()` and `plan.local.as_ref()`.
   The `DeploymentPreview` contains `before` and `after` inventories for
   installation, update, unchanged Ensure, repair and last removal. A bare
   registration without a deployment has no removal inventory.
2. Compare `before` with the registered release, layout and inspected hashes.
   Check the affected profiles, product references and recovery state.
   Derive expected ownership from the reviewed steps and existing ownership.
   An entry in `files` alone cannot establish ownership.
3. Save the binding ID, physical directory identity and revision. Drop read
   guards before asking for approval or writing. Revalidate the selection
   and apply the exact approved plan once.
4. Inspect the result independently. Compare `after` with the committed
   receipt and files. If the reply was lost, [check the journal and last
   revision](PLACEMENT.md#identify-pending-work) before proceeding.

Both games bind directory and guest mappings to approval and reject changed
signed file sets at the installed version. Supported v1 ZZZ receipts keep
their format. Parked WuWa tools appear in both inventories and stay unowned.

Removal clears the selection and borrowing record. Retained support files
and any restored compiler remain in `after.files`. A missing borrowed file
stays in `before.borrowed` and is absent from both file maps. Repair and
Ensure refuse to recreate it as owned.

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
reserialization or network access. The highest accepted sequence is the
catalog **floor**. Expired metadata still establishes that floor. Acquisition,
installation, repair and [manual Play](INTEGRATION.md#review-routine-manual-play)
require a current catalog. An unchanged installation can use ordinary offline
launch with a previously accepted expired catalog. Known withdrawals block it.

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
   Backline compares only the `settings` contract, and only to deploy. It can
   cache a runtime for a newer application that needs a different format.
3. Match the snapshot to the approved digest and sequence, then check
   `Release::sequence()`, version, game, layout, machine and the exact artifact
   mapping. Backline separately pins the extracted compiler. Bind the full
   selection to the reviewed operation. Use the same game and version
   with `source.at_catalog(&snapshot)` for `missing`, `stage` or
   `stage_with_progress`. Compare the returned release and every missing file
   with the selection. See the [Rust example](INTEGRATION.md#bind-acquisition-to-a-reviewed-catalog).
4. The bound source checks both fields under the operation lock before any
   import or progress callback. A newer valid floor invalidates approval even
   with identical payloads. A bound `resolve` can still advance the floor
   before returning `Error::Stale`. Unbound calls use the latest accepted catalog.
   The stores have separate locks. Refresh both before authorizing each
   subsequent transaction. Staging grants no deployment authority.

## Disposable check

Run `python tools/check_catalog.py ../stagehand` from Backline with cached
dependencies. [Validation](VALIDATION.md#reconcile-a-catalog-with-stagehand)
describes the verifier fixture and its limits.
