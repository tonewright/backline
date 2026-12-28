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
| Who authorizes a development build? | The native host supplies [current enrollment](HOST-BUILDS.md#verify-a-development-build). [Backline](../src/development.rs) verifies the signed evidence, identity and outputs. |
| Which owned and borrowed files would change? | [Inventory scan](../src/transaction/scan.rs), [layout rules](../src/layout.rs) and [plan](../src/plan.rs) |
| Which operation may commit or recover? | [Store](../src/store.rs) and [transaction](../src/transaction.rs) |
| How can the approved installation start? | [Route validation](../src/route.rs), [manual Play](../src/external.rs) and [handoff](../src/handoff.rs) |

## Keep policy in the catalog

The public `Game` selects a compiled description. Callers enumerate `Game::ALL`
and check `supports_standalone` for the selected placement. Stagehand
owns the process interface for other languages. The example is a disposable fixture. Exclude it from
a product picker. Settings coordination checks all descriptions sharing the
runtime profile.

Use [discovery hints](INTEGRATION.md#select-discovery-sources) to filter
candidate paths. Stagehand controls which sources it can read, ordering,
grouping and consent.

Both games use Standalone for game-local deployment, require the shared
store and support replacement review. Compiled descriptions specify schema
requirements, graphics conflicts, read-only tool slots, historical receipt
interpretation and launch policy. Direct starts require explicit graphics
options. Windows WuWa also supports [manual Play](INTEGRATION.md#review-routine-manual-play)
with fresh options, profile and content checks on the current deployment.
[Development Play](HOST-BUILDS.md#play-a-development-build) also requires
fresh producer authorization.

## Separate observations from permission

Inspecting a name never grants permission to replace it. A receipt can claim
only the supported runtime slots. Graphics tools and foreign proxies are
observed for conflicts. No file is relocated to clear a conflict. Recovery
checks every destination and both digests before touching the first file.

`Installation::review` builds the game-local inspection and plan from one
locked inventory. For example, inspection can report an unrelated tool that
removal will leave in place. The plan binds the registered target,
guest view and affected bindings. The writer verifies retained files and
changed destinations again before committing a changed local receipt.

The [store](../src/store.rs) owns registrations, backups and the journal.
A single writer still needs locks because several processes can use Backline.
The host releases read guards before user interaction or mutation. Every
commit recomputes the plan under the write lock. The launch reservation
remains independent of deployment approval. See [recovery](PLACEMENT.md).
