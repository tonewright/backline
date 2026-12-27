# Backline architecture

Backline owns the Overtone deployment, its receipts and the hold for one start.
Stagehand chooses compatible products, collects approvals and coordinates
product updates. Prelude handles discovery, prefix mapping and process observation.
The library accepts caller-supplied files and returns a reviewed command or
external session to the host. It never downloads, elevates or starts the game.

## Where decisions belong

| Question | Owner |
| --- | --- |
| Which game, executable, paths, launch rules and layouts are supported? | [Compiled game catalog](../src/catalog.rs) and [fixed destination names](../src/catalog/slots.rs) |
| Does this selection still refer to the same directory and guest paths? | [Target validation](../src/catalog/target.rs), [registration](../src/registration.rs) and [access locks](../src/access.rs) |
| Which bytes may be imported and reused? | [Signed release selection](../src/release.rs), [acquisition](../src/acquisition.rs) and [cache verification](../src/cache.rs) |
| Which owned and borrowed files would change? | [Inventory scan](../src/transaction/scan.rs), [layout rules](../src/layout.rs) and [plan](../src/plan.rs) |
| Which operation may commit or recover? | [Store](../src/store.rs) and [transaction](../src/transaction.rs) |
| How can the approved installation start? | [Route validation](../src/route.rs), [manual Play](../src/external.rs) and [handoff](../src/handoff.rs) |

## Keep policy in the catalog

The public `Game` selects a compiled description. The CLI serializes `Game::ALL`
and asks each entry for its local layouts. A schema test compares the list
with the JSON contract. The example is a disposable fixture. Exclude it from
a product picker. Settings coordination checks all descriptions sharing the
runtime profile.

Use [discovery hints](INTEGRATION.md#select-discovery-sources) to filter
candidate paths. Stagehand controls which sources it can read, ordering,
grouping and consent.

Both games deploy the same Standalone runtime, require the shared store
and support game-local replacement review. Compiled descriptions specify
schema requirements, graphics conflicts, read-only tool slots, historical
receipt interpretation and launch policy. Windows WuWa supports reviewed
manual Play.
Direct starts still require explicit graphics. [Current Play](INTEGRATION.md#review-routine-manual-play)
binds fresh options, profile and content evidence to a signed unchanged deployment.

## Separate observations from permission

Inspecting a name never grants permission to replace it. A receipt can claim
only the supported runtime slots. Graphics tools and foreign proxies are
observed for conflicts. No file is relocated to clear a conflict. Recovery
checks every destination and both digests before touching the first file.

`Installation::review` builds the game-local inspection and plan from one
locked inventory. A passive removal can leave unrelated activation tools in
place even when inspection reports them. The plan binds the registered target,
guest view and affected bindings. The writer verifies retained files and
changed destinations again before committing a changed local receipt.

The [store](../src/store.rs) owns registrations, backups and the journal.
A single writer still needs locks because several processes can use Backline.
The host releases read guards before user interaction or mutation. Every
commit recomputes the plan under the write lock. The launch reservation
remains independent of deployment approval. See [recovery](PLACEMENT.md).
